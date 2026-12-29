use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};

use crate::types::{FileEntry, FileListResponse};

const MAX_READ_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB text preview limit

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
        sfs.delete_entry("hello.txt").unwrap();
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
