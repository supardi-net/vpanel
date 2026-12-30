use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Command as StdCommand;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::types::{FileEntry, FileListResponse};

const MAX_READ_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB text preview limit
const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024; // 25 MiB binary upload limit
const MAX_DOWNLOAD_BYTES: u64 = 50 * 1024 * 1024; // 50 MiB direct download limit

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageItem {
    pub name: String,
    pub path: String,
    pub entry_type: String,
    pub size_bytes: u64,
    pub size_mb: f64,
    pub percent: f64,
    pub items_count: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageResponse {
    pub ok: bool,
    pub path: String,
    pub total_bytes: u64,
    pub total_mb: f64,
    pub entries: Vec<DiskUsageItem>,
}

#[derive(Debug, Clone)]
pub struct SafeFs {
    root: PathBuf,
}

impl SafeFs {
    pub fn new(root: PathBuf) -> Self {
        let canonical = fs::canonicalize(&root).unwrap_or(root);
        Self { root: canonical }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolves a requested path safely inside `self.root`, rejecting path traversal (`..` escaping root)
    /// and null bytes.
    pub fn resolve_existing(&self, requested: &str) -> Result<PathBuf, String> {
        let candidate = self.normalize_within_root(requested)?;
        let canonical = fs::canonicalize(&candidate)
            .map_err(|e| format!("Path not accessible: {e}"))?;
        if !canonical.starts_with(&self.root) {
            return Err("Access denied: path escapes configured filesystem root".to_string());
        }
        Ok(canonical)
    }

    /// Resolves a path for creation (file or directory) where the leaf may not exist yet,
    /// ensuring the parent exists and stays inside `self.root`.
    pub fn resolve_for_write(&self, requested: &str) -> Result<PathBuf, String> {
        let candidate = self.normalize_within_root(requested)?;
        let parent = candidate
            .parent()
            .ok_or_else(|| "Invalid target path".to_string())?;
        let canonical_parent = fs::canonicalize(parent)
            .map_err(|e| format!("Parent directory not accessible: {e}"))?;
        if !canonical_parent.starts_with(&self.root) {
            return Err("Access denied: parent escapes configured filesystem root".to_string());
        }
        let file_name = candidate
            .file_name()
            .ok_or_else(|| "Target filename is required".to_string())?;
        Ok(canonical_parent.join(file_name))
    }

    fn normalize_within_root(&self, requested: &str) -> Result<PathBuf, String> {
        if requested.contains('\0') {
            return Err("Path contains invalid null byte".to_string());
        }
        let trimmed = requested.trim();
        let raw = if trimmed.is_empty() || trimmed == "." {
            self.root.clone()
        } else {
            let p = Path::new(trimmed);
            if p.is_absolute() {
                // If root is "/", accept directly; otherwise treat either as already prefixed by root
                // or relative to root if user passed "/subpath"
                if p.starts_with(&self.root) {
                    p.to_path_buf()
                } else {
                    self.root.join(trimmed.trim_start_matches('/'))
                }
            } else {
                self.root.join(p)
            }
        };

        // Lexically resolve components so `..` cannot escape `self.root`
        let mut normalized = PathBuf::new();
        for comp in raw.components() {
            match comp {
                Component::RootDir => normalized.push(Component::RootDir.as_os_str()),
                Component::CurDir => {}
                Component::ParentDir => {
                    if !normalized.pop() {
                        return Err("Path traversal rejected".to_string());
                    }
                }
                Component::Normal(part) => normalized.push(part),
                Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            }
        }

        if !normalized.starts_with(&self.root) {
            return Err("Access denied: path traversal outside sandbox root".to_string());
        }
        Ok(normalized)
    }

    pub fn list_dir(&self, requested: &str) -> Result<FileListResponse, String> {
        let dir = self.resolve_existing(requested)?;
        if !dir.is_dir() {
            return Err("Target path is not a directory".to_string());
        }

        let mut entries = Vec::new();
        let read_dir = fs::read_dir(&dir).map_err(|e| format!("Failed to read directory: {e}"))?;
        for item in read_dir.flatten() {
            let path = item.path();
            let Ok(meta) = item.metadata() else {
                continue;
            };
            entries.push(metadata_to_entry(&path, &meta));
        }

        entries.sort_by(|a, b| {
            let type_ord = (a.entry_type != "dir").cmp(&(b.entry_type != "dir"));
            type_ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        Ok(FileListResponse {
            root: self.root.display().to_string(),
            path: dir.display().to_string(),
            entries,
        })
    }

    pub fn read_file(&self, requested: &str) -> Result<FileEntry, String> {
        let path = self.resolve_existing(requested)?;
        let meta = fs::metadata(&path).map_err(|e| format!("Cannot stat file: {e}"))?;
        if !meta.is_file() {
            return Err("Target path is not a regular file".to_string());
        }
        if meta.len() > MAX_READ_BYTES {
            return Err(format!(
                "File exceeds maximum preview limit ({} bytes)",
                MAX_READ_BYTES
            ));
        }
        let bytes = fs::read(&path).map_err(|e| format!("Failed to read file: {e}"))?;
        let content = String::from_utf8(bytes)
            .map_err(|_| "Binary file cannot be edited as UTF-8 text".to_string())?;

        let mut entry = metadata_to_entry(&path, &meta);
        entry.content = Some(content);
        Ok(entry)
    }

    pub fn write_file(&self, requested: &str, content: &str) -> Result<FileEntry, String> {
        let path = self.resolve_for_write(requested)?;
        fs::write(&path, content.as_bytes()).map_err(|e| format!("Failed to write file: {e}"))?;
        let meta = fs::metadata(&path).map_err(|e| format!("Failed to stat written file: {e}"))?;
        Ok(metadata_to_entry(&path, &meta))
    }

    pub fn mkdir(&self, requested: &str) -> Result<FileEntry, String> {
        let path = self.resolve_for_write(requested)?;
        fs::create_dir(&path).map_err(|e| format!("Failed to create directory: {e}"))?;
        let meta = fs::metadata(&path).map_err(|e| format!("Failed to stat directory: {e}"))?;
        Ok(metadata_to_entry(&path, &meta))
    }

    pub fn delete_entry(&self, requested: &str) -> Result<(), String> {
        let path = self.resolve_existing(requested)?;
        if path == self.root {
            return Err("Cannot delete filesystem sandbox root".to_string());
        }
        let meta = fs::metadata(&path).map_err(|e| format!("Cannot stat entry: {e}"))?;
        if meta.is_dir() {
            fs::remove_dir(&path)
                .map_err(|e| format!("Failed to remove directory (must be empty): {e}"))
        } else {
            fs::remove_file(&path).map_err(|e| format!("Failed to delete file: {e}"))
        }
    }

    pub fn chmod(&self, requested: &str, mode_octal: &str) -> Result<FileEntry, String> {
        let clean = mode_octal.trim().trim_start_matches("0o");
        if clean.len() < 3 || clean.len() > 4 || !clean.chars().all(|c| ('0'..='7').contains(&c)) {
            return Err("Invalid octal permission mode (expected e.g. 0644 or 0755)".to_string());
        }
        let mode = u32::from_str_radix(clean, 8).map_err(|_| "Invalid octal mode".to_string())?;
        let path = self.resolve_existing(requested)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(mode))
            .map_err(|e| format!("Failed to chmod: {e}"))?;
        let meta = fs::metadata(&path).map_err(|e| format!("Failed to stat file: {e}"))?;
        Ok(metadata_to_entry(&path, &meta))
    }

    /// Uploads raw binary bytes (base64-encoded, up to 25 MiB) safely inside `self.root`.
    pub fn upload_base64(&self, requested: &str, content_base64: &str) -> Result<FileEntry, String> {
        let bytes = BASE64
            .decode(content_base64.trim().as_bytes())
            .map_err(|e| format!("Invalid base64 payload: {e}"))?;
        if bytes.len() > MAX_UPLOAD_BYTES {
            return Err(format!(
                "Upload exceeds {} MiB limit",
                MAX_UPLOAD_BYTES / (1024 * 1024)
            ));
        }
        let path = self.resolve_for_write(requested)?;
        fs::write(&path, &bytes).map_err(|e| format!("Failed writing uploaded file: {e}"))?;
        let meta = fs::metadata(&path).map_err(|e| format!("Failed to stat uploaded file: {e}"))?;
        Ok(metadata_to_entry(&path, &meta))
    }

    /// Reads raw binary bytes for direct file download (up to 50 MiB).
    pub fn read_bytes_for_download(&self, requested: &str) -> Result<(String, Vec<u8>), String> {
        let path = self.resolve_existing(requested)?;
        let meta = fs::metadata(&path).map_err(|e| format!("Cannot stat file: {e}"))?;
        if !meta.is_file() {
            return Err("Only regular files can be downloaded directly".to_string());
        }
        if meta.len() > MAX_DOWNLOAD_BYTES {
            return Err(format!(
                "File exceeds {} MiB direct download limit",
                MAX_DOWNLOAD_BYTES / (1024 * 1024)
            ));
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "download.bin".to_string());
        let bytes = fs::read(&path).map_err(|e| format!("Failed reading file: {e}"))?;
        Ok((name, bytes))
    }

    /// Compresses a file or directory inside `self.root` into `<name>.tar.gz`.
    pub fn compress_tar_gz(&self, requested: &str) -> Result<FileEntry, String> {
        let target = self.resolve_existing(requested)?;
        if target == self.root {
            return Err("Cannot compress sandbox root directly".to_string());
        }
        let parent = target
            .parent()
            .ok_or_else(|| "Invalid parent directory".to_string())?;
        let name = target
            .file_name()
            .ok_or_else(|| "Invalid file name".to_string())?
            .to_string_lossy()
            .to_string();
        let archive_path = parent.join(format!("{name}.tar.gz"));
        let out = StdCommand::new("tar")
            .args(["-czf"])
            .arg(&archive_path)
            .args(["-C"])
            .arg(parent)
            .arg(&name)
            .output()
            .map_err(|e| format!("Failed running tar: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        let meta = fs::metadata(&archive_path).map_err(|e| format!("Failed to stat archive: {e}"))?;
        Ok(metadata_to_entry(&archive_path, &meta))
    }

    /// Safely extracts `.tar.gz`, `.tgz`, or `.zip` inside `self.root` AFTER inspecting all entries
    /// to strictly block Zip-Slip / Tar-Slip (`..` or absolute paths).
    pub fn extract_archive(&self, requested: &str) -> Result<String, String> {
        let archive = self.resolve_existing(requested)?;
        if !archive.is_file() {
            return Err("Archive path must be a regular file".to_string());
        }
        let dest = archive
            .parent()
            .ok_or_else(|| "Invalid archive parent directory".to_string())?;
        if !dest.starts_with(&self.root) {
            return Err("Destination escapes sandbox root".to_string());
        }
        let lower = archive
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            let list_out = StdCommand::new("tar")
                .args(["-tzf"])
                .arg(&archive)
                .output()
                .map_err(|e| format!("Failed listing tar archive: {e}"))?;
            if !list_out.status.success() {
                return Err(String::from_utf8_lossy(&list_out.stderr).trim().to_string());
            }
            for entry in String::from_utf8_lossy(&list_out.stdout).lines() {
                validate_archive_member_path(entry)?;
            }
            let ex = StdCommand::new("tar")
                .args(["-xzf"])
                .arg(&archive)
                .args(["-C"])
                .arg(dest)
                .output()
                .map_err(|e| format!("Failed extracting tar archive: {e}"))?;
            if !ex.status.success() {
                return Err(String::from_utf8_lossy(&ex.stderr).trim().to_string());
            }
            return Ok(format!("Extracted archive to {}", dest.display()));
        }

        if lower.ends_with(".zip") {
            let list_out = StdCommand::new("unzip")
                .args(["-Z1"])
                .arg(&archive)
                .output()
                .map_err(|e| format!("unzip command failed (ensure unzip is installed): {e}"))?;
            if !list_out.status.success() {
                return Err(String::from_utf8_lossy(&list_out.stderr).trim().to_string());
            }
            for entry in String::from_utf8_lossy(&list_out.stdout).lines() {
                validate_archive_member_path(entry)?;
            }
            let ex = StdCommand::new("unzip")
                .args(["-o", "-q"])
                .arg(&archive)
                .args(["-d"])
                .arg(dest)
                .output()
                .map_err(|e| format!("Failed extracting zip archive: {e}"))?;
            if !ex.status.success() {
                return Err(String::from_utf8_lossy(&ex.stderr).trim().to_string());
            }
            return Ok(format!("Extracted zip archive to {}", dest.display()));
        }

        Err("Supported archive formats: .tar.gz, .tgz, .zip".to_string())
    }

    /// Recursively searches filenames inside a directory within `self.root` (max depth 6, cap 100).
    pub fn search_recursive(&self, requested: &str, query: &str) -> Result<Vec<FileEntry>, String> {
        let dir = self.resolve_existing(requested)?;
        if !dir.is_dir() {
            return Err("Search path must be a directory".to_string());
        }
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let mut results = Vec::new();
        search_walk(&dir, &needle, 0, &mut results);
        Ok(results)
    }

    /// Renames or moves a file/directory safely within `self.root`.
    pub fn rename_or_move(&self, from: &str, to: &str) -> Result<FileEntry, String> {
        let src = self.resolve_existing(from)?;
        if src == self.root {
            return Err("Cannot rename or move sandbox root".to_string());
        }
        let dst = self.resolve_for_write(to)?;
        if src == dst {
            let meta = fs::metadata(&src).map_err(|e| format!("Failed to stat: {e}"))?;
            return Ok(metadata_to_entry(&src, &meta));
        }
        if src.is_dir() && dst.starts_with(&src) {
            return Err("Cannot move a directory inside itself".to_string());
        }
        if dst.exists() {
            return Err("Destination path already exists".to_string());
        }
        if fs::rename(&src, &dst).is_err() {
            // Cross-device fallback: copy then remove
            copy_path_recursive(&src, &dst, 0)?;
            if src.is_dir() {
                fs::remove_dir_all(&src).map_err(|e| format!("Failed removing source dir: {e}"))?;
            } else {
                fs::remove_file(&src).map_err(|e| format!("Failed removing source file: {e}"))?;
            }
        }
        let meta = fs::metadata(&dst).map_err(|e| format!("Failed to stat destination: {e}"))?;
        Ok(metadata_to_entry(&dst, &meta))
    }

    /// Copies a file or directory safely within `self.root`.
    pub fn copy_entry(&self, from: &str, to: &str) -> Result<FileEntry, String> {
        let src = self.resolve_existing(from)?;
        if src == self.root {
            return Err("Cannot copy sandbox root".to_string());
        }
        let dst = self.resolve_for_write(to)?;
        if src.is_dir() && (dst == src || dst.starts_with(&src)) {
            return Err("Cannot copy a directory into itself".to_string());
        }
        if dst.exists() {
            return Err("Destination path already exists".to_string());
        }
        copy_path_recursive(&src, &dst, 0)?;
        let meta = fs::metadata(&dst).map_err(|e| format!("Failed to stat copied entry: {e}"))?;
        Ok(metadata_to_entry(&dst, &meta))
    }

    /// Deletes multiple selected paths safely inside `self.root`.
    pub fn bulk_delete(&self, paths: &[String]) -> Result<usize, String> {
        if paths.is_empty() || paths.len() > 200 {
            return Err("Provide between 1 and 200 paths for bulk delete".to_string());
        }
        let mut deleted = 0usize;
        for p in paths {
            self.delete_entry(p)?;
            deleted += 1;
        }
        Ok(deleted)
    }

    /// Compresses multiple selected files/directories from the same parent into a `.tar.gz`.
    pub fn bulk_compress_tar_gz(
        &self,
        paths: &[String],
        archive_name: &str,
    ) -> Result<FileEntry, String> {
        if paths.is_empty() || paths.len() > 200 {
            return Err("Select between 1 and 200 items to compress".to_string());
        }
        let clean_name = archive_name
            .trim()
            .trim_end_matches(".tar.gz")
            .trim_end_matches(".tgz");
        if clean_name.is_empty()
            || clean_name.len() > 100
            || clean_name.contains('/')
            || clean_name.contains('\\')
            || clean_name.contains("..")
        {
            return Err("Invalid archive name".to_string());
        }

        let mut parent_dir: Option<PathBuf> = None;
        let mut item_names: Vec<String> = Vec::with_capacity(paths.len());
        for raw in paths {
            let resolved = self.resolve_existing(raw)?;
            if resolved == self.root {
                return Err("Cannot compress sandbox root".to_string());
            }
            let parent = resolved
                .parent()
                .ok_or_else(|| "Invalid parent directory".to_string())?
                .to_path_buf();
            if let Some(ref expected) = parent_dir {
                if expected != &parent {
                    return Err("All bulk-compressed items must be in the same folder".to_string());
                }
            } else {
                parent_dir = Some(parent);
            }
            let fname = resolved
                .file_name()
                .ok_or_else(|| "Invalid filename".to_string())?
                .to_string_lossy()
                .to_string();
            item_names.push(fname);
        }

        let parent = parent_dir.ok_or_else(|| "No valid items selected".to_string())?;
        let archive_path = parent.join(format!("{clean_name}.tar.gz"));
        let mut cmd = StdCommand::new("tar");
        cmd.args(["-czf"]).arg(&archive_path).args(["-C"]).arg(&parent);
        for name in &item_names {
            cmd.arg(name);
        }
        let out = cmd
            .output()
            .map_err(|e| format!("Failed running tar: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        let meta = fs::metadata(&archive_path).map_err(|e| format!("Failed to stat archive: {e}"))?;
        Ok(metadata_to_entry(&archive_path, &meta))
    }

    /// Computes directory disk usage breakdown (`ncdu`-style) sorted largest-first.
    pub fn disk_usage(&self, requested: &str) -> Result<DiskUsageResponse, String> {
        let dir = self.resolve_existing(requested)?;
        if !dir.is_dir() {
            return Err("Target path must be a directory".to_string());
        }
        let read_dir = fs::read_dir(&dir).map_err(|e| format!("Failed reading directory: {e}"))?;
        let mut raw_items = Vec::new();
        let mut grand_total: u64 = 0;

        for entry in read_dir.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let (bytes, count, etype) = if meta.is_dir() {
                let (b, c) = recursive_size(&p, 0);
                (b, c, "dir")
            } else {
                (meta.len(), 1, "file")
            };
            grand_total = grand_total.saturating_add(bytes);
            raw_items.push((
                entry.file_name().to_string_lossy().to_string(),
                p.display().to_string(),
                etype.to_string(),
                bytes,
                count,
            ));
        }

        raw_items.sort_by(|a, b| b.3.cmp(&a.3));
        let entries = raw_items
            .into_iter()
            .take(50)
            .map(|(name, path, entry_type, size_bytes, items_count)| {
                let size_mb = ((size_bytes as f64) / (1024.0 * 1024.0) * 100.0).round() / 100.0;
                let percent = if grand_total > 0 {
                    ((size_bytes as f64 / grand_total as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                DiskUsageItem {
                    name,
                    path,
                    entry_type,
                    size_bytes,
                    size_mb,
                    percent,
                    items_count,
                }
            })
            .collect();

        Ok(DiskUsageResponse {
            ok: true,
            path: dir.display().to_string(),
            total_bytes: grand_total,
            total_mb: ((grand_total as f64) / (1024.0 * 1024.0) * 100.0).round() / 100.0,
            entries,
        })
    }
}

pub fn validate_archive_member_path(entry: &str) -> Result<(), String> {
    let clean = entry.trim();
    if clean.is_empty() {
        return Ok(());
    }
    if clean.starts_with('/') || clean.starts_with('\\') {
        return Err(format!("Blocked unsafe absolute archive path: {clean}"));
    }
    for seg in clean.split(['/', '\\']) {
        if seg == ".." {
            return Err(format!("Blocked Zip-Slip / path traversal entry: {clean}"));
        }
    }
    Ok(())
}

fn copy_path_recursive(src: &Path, dst: &Path, depth: usize) -> Result<(), String> {
    if depth > 16 {
        return Err("Directory nesting exceeds safe copy limit".to_string());
    }
    let meta = fs::symlink_metadata(src).map_err(|e| format!("Failed stat source: {e}"))?;
    if meta.file_type().is_symlink() {
        return Err("Copying symlinks is blocked for sandbox safety".to_string());
    }
    if meta.is_file() {
        fs::copy(src, dst).map_err(|e| format!("Failed copying file: {e}"))?;
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(dst).map_err(|e| format!("Failed creating dir: {e}"))?;
        let entries = fs::read_dir(src).map_err(|e| format!("Failed reading dir: {e}"))?;
        for item in entries.flatten() {
            let child_src = item.path();
            let child_dst = dst.join(item.file_name());
            copy_path_recursive(&child_src, &child_dst, depth + 1)?;
        }
        return Ok(());
    }
    Err("Unsupported filesystem entry type".to_string())
}

fn search_walk(dir: &Path, needle: &str, depth: usize, out: &mut Vec<FileEntry>) {
    if depth > 6 || out.len() >= 100 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for item in entries.flatten() {
        if out.len() >= 100 {
            break;
        }
        let p = item.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        if name.to_ascii_lowercase().contains(needle) {
            out.push(metadata_to_entry(&p, &meta));
        }
        if meta.is_dir() {
            search_walk(&p, needle, depth + 1, out);
        }
    }
}

fn recursive_size(dir: &Path, depth: usize) -> (u64, u64) {
    if depth > 8 {
        return (0, 0);
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut count = 0u64;
    for item in entries.flatten() {
        let p = item.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        count += 1;
        if meta.is_dir() {
            let (b, c) = recursive_size(&p, depth + 1);
            bytes = bytes.saturating_add(b);
            count = count.saturating_add(c);
        } else {
            bytes = bytes.saturating_add(meta.len());
        }
    }
    (bytes, count)
}

fn metadata_to_entry(path: &Path, meta: &fs::Metadata) -> FileEntry {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let parent = path
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "/".to_string());
    let mode = meta.permissions().mode() & 0o7777;
    let modified_at = meta
        .modified()
        .ok()
        .map(|t| {
            let dt: DateTime<Utc> = t.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_else(|| "-".to_string());

    FileEntry {
        name,
        path: path.display().to_string(),
        parent,
        entry_type: if meta.is_dir() {
            "dir".to_string()
        } else {
            "file".to_string()
        },
        size_bytes: if meta.is_dir() { 0 } else { meta.len() },
        permissions: format!("{mode:04o}"),
        owner: format!("{}:{}", meta.uid(), meta.gid()),
        modified_at,
        content: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn safe_fs_supports_crud_chmod_and_blocks_traversal() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("vpanel-safefs-test-{nanos}"));
        fs::create_dir_all(&temp_dir).unwrap();

        let sfs = SafeFs::new(temp_dir.clone());

        // Traversal outside sandbox must be blocked
        assert!(sfs.resolve_existing("../../etc/passwd").is_err());

        // Write, read, chmod, list, delete
        let created = sfs.write_file("hello.txt", "vPanel Rust Core!").unwrap();
        assert_eq!(created.name, "hello.txt");

        let read_back = sfs.read_file("hello.txt").unwrap();
        assert_eq!(read_back.content.as_deref(), Some("vPanel Rust Core!"));

        let chmodded = sfs.chmod("hello.txt", "0600").unwrap();
        assert_eq!(chmodded.permissions, "0600");

        let listing = sfs.list_dir("").unwrap();
        assert_eq!(listing.entries.len(), 1);

        sfs.mkdir("subdir").unwrap();
        sfs.delete_entry("subdir").unwrap();

        // Binary upload, download, compress tar.gz, extract, recursive search & disk usage
        let up = sfs
            .upload_base64("bin.dat", &BASE64.encode(b"\x00\x01\x02vPanel"))
            .unwrap();
        assert_eq!(up.size_bytes, 9);
        let (dl_name, dl_bytes) = sfs.read_bytes_for_download("bin.dat").unwrap();
        assert_eq!(dl_name, "bin.dat");
        assert_eq!(dl_bytes, b"\x00\x01\x02vPanel");

        let arc = sfs.compress_tar_gz("hello.txt").unwrap();
        assert_eq!(arc.name, "hello.txt.tar.gz");
        sfs.delete_entry("hello.txt").unwrap();
        sfs.extract_archive("hello.txt.tar.gz").unwrap();
        assert_eq!(
            sfs.read_file("hello.txt").unwrap().content.as_deref(),
            Some("vPanel Rust Core!")
        );
        assert!(validate_archive_member_path("../etc/shadow").is_err());
        assert!(validate_archive_member_path("/etc/passwd").is_err());

        let found = sfs.search_recursive("", "hello").unwrap();
        assert!(!found.is_empty());
        let du = sfs.disk_usage("").unwrap();
        assert!(du.total_bytes > 0);

        // Rename, Move, Copy, Bulk Compress & Bulk Delete
        let copied = sfs.copy_entry("hello.txt", "hello-copy.txt").unwrap();
        assert_eq!(copied.name, "hello-copy.txt");
        let moved = sfs.rename_or_move("hello-copy.txt", "hello-renamed.txt").unwrap();
        assert_eq!(moved.name, "hello-renamed.txt");
        let bulk_arc = sfs
            .bulk_compress_tar_gz(&["hello.txt".into(), "hello-renamed.txt".into()], "bundle")
            .unwrap();
        assert_eq!(bulk_arc.name, "bundle.tar.gz");
        let removed = sfs
            .bulk_delete(&[
                "hello.txt".into(),
                "hello-renamed.txt".into(),
                "bundle.tar.gz".into(),
            ])
            .unwrap();
        assert_eq!(removed, 3);
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
