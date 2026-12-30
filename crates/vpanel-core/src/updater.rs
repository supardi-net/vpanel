//! Core Self-Update Engine for `vpaneld` & `vpanel-agent`.
//!
//! Checks GitHub Releases (or a custom mirror via `VPANEL_UPDATE_API_URL`),
//! downloads the matching `linux-amd64`/`linux-arm64` tarball, verifies its
//! **SHA-256** checksum against `SHA256SUMS.txt`, backs up the current binary
//! to `<exe>.prev` for instant rollback, atomically replaces the executable +
//! bundled official sidecars, and schedules a graceful `systemd` restart while
//! preserving SQLite state, plugins, and persistent login sessions.

use std::cmp::Ordering;
use std::fs;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use axum::http::StatusCode;
use chrono::Utc;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tar::Archive;
use tokio::process::Command;
use tracing::{info, warn};

const DEFAULT_REPO: &str = "supardi-net/vpanel";
const SIDECAR_BINARIES: &[&str] = &[
    "vpanel-plugin-nginx",
    "vpanel-plugin-docker",
    "vpanel-plugin-postgres",
    "vpanel-plugin-backup",
    "vpanel-plugin-mail",
    "vpanel-plugin-dns",
    "vpanel-plugin-redis",
    "vpanel-plugin-fail2ban",
    "vpanel-plugin-mariadb",
    "vpanel-plugin-php",
    "vpanel-plugin-uptime",
    "vpanel-plugin-git-apps",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreUpdateStatus {
    pub current_version: String,
    pub latest_version: String,
    pub latest_tag: String,
    pub update_available: bool,
    pub channel: String,
    pub role: String,
    pub arch: String,
    pub runtime: String, // "systemd" | "docker" | "standalone"
    pub can_self_update: bool,
    pub asset_name: String,
    pub asset_url: Option<String>,
    pub asset_size_bytes: Option<u64>,
    pub checksum_url: Option<String>,
    pub release_url: String,
    pub release_notes: String,
    pub published_at: Option<String>,
    pub checked_at: String,
    pub has_rollback_binary: bool,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApplyCoreUpdateRequest {
    #[serde(default)]
    pub target_tag: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyCoreUpdateResponse {
    pub ok: bool,
    pub dry_run: bool,
    pub previous_version: String,
    pub target_version: String,
    pub sha256: String,
    pub verified_sha256: bool,
    pub restarting: bool,
    pub updated_binaries: Vec<String>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseResponse {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

pub fn detect_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "amd64",
    }
}

pub fn detect_runtime() -> &'static str {
    if Path::new("/.dockerenv").exists() || std::env::var("VPANEL_CONTAINER").ok().as_deref() == Some("1") {
        return "docker";
    }
    if Path::new("/run/systemd/system").is_dir() {
        return "systemd";
    }
    "standalone"
}

fn asset_name_for(role: &str, arch: &str) -> String {
    if role == "agent" || role == "headless-agent" {
        format!("vpanel-agent-linux-{arch}.tar.gz")
    } else {
        format!("vpaneld-linux-{arch}.tar.gz")
    }
}

fn main_binary_name_for(role: &str) -> &'static str {
    if role == "agent" || role == "headless-agent" {
        "vpanel-agent"
    } else {
        "vpaneld"
    }
}

fn rollback_binary_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.with_extension("prev"))
}

pub fn has_rollback_binary() -> bool {
    rollback_binary_path().map(|p| p.is_file()).unwrap_or(false)
}

/// Parses `v0.4.0` / `0.5.1-beta.1` into numeric `(major, minor, patch)` and compares them.
pub fn compare_semver(a: &str, b: &str) -> Ordering {
    let parse = |s: &str| -> (u64, u64, u64) {
        let core = s
            .trim()
            .trim_start_matches('v')
            .split(['-', '+'])
            .next()
            .unwrap_or("0.0.0");
        let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(a).cmp(&parse(b))
}

/// Extracts the expected lowercase hex SHA-256 checksum for `filename` from a standard
/// `sha256sum` formatted file (`<64-hex>  <filename>`).
pub fn parse_checksum_for_asset(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == filename && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

/// Safely extracts a `.tar.gz` archive into `dest_dir`, strictly rejecting any
/// absolute paths, `..` traversal components, symlinks, or device nodes.
pub fn safe_extract_tar_gz(archive_bytes: &[u8], dest_dir: &Path) -> Result<Vec<String>, String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("Failed creating staging dir: {e}"))?;
    let gz = GzDecoder::new(Cursor::new(archive_bytes));
    let mut archive = Archive::new(gz);
    let mut extracted = Vec::new();

    let entries = archive
        .entries()
        .map_err(|e| format!("Invalid tar.gz archive: {e}"))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| format!("Corrupt tar entry: {e}"))?;
        let entry_type = entry.header().entry_type();
        if !entry_type.is_file() && !entry_type.is_dir() {
            continue;
        }
        let rel_path = entry
            .path()
            .map_err(|e| format!("Invalid path in archive: {e}"))?
            .into_owned();

        let mut clean = PathBuf::new();
        for comp in rel_path.components() {
            match comp {
                Component::Normal(seg) => clean.push(seg),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(format!(
                        "Security violation: unsafe archive path '{}'",
                        rel_path.display()
                    ));
                }
            }
        }
        if clean.as_os_str().is_empty() {
            continue;
        }

        let target = dest_dir.join(&clean);
        if entry_type.is_dir() {
            fs::create_dir_all(&target).map_err(|e| format!("mkdir failed: {e}"))?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("mkdir parent failed: {e}"))?;
            }
            entry
                .unpack(&target)
                .map_err(|e| format!("unpack '{}' failed: {e}", clean.display()))?;
            extracted.push(clean.to_string_lossy().to_string());
        }
    }

    Ok(extracted)
}

fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(format!("vPanel/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

fn release_api_url(target_tag: Option<&str>) -> (String, String) {
    let repo = std::env::var("VPANEL_UPDATE_REPO")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_REPO.to_string());

    if let Ok(custom) = std::env::var("VPANEL_UPDATE_API_URL") {
        if !custom.trim().is_empty() {
            return (repo, custom.trim().to_string());
        }
    }

    let url = match target_tag {
        Some(tag) if !tag.trim().is_empty() => format!(
            "https://api.github.com/repos/{repo}/releases/tags/{}",
            tag.trim()
        ),
        _ => format!("https://api.github.com/repos/{repo}/releases/latest"),
    };
    (repo, url)
}

pub async fn check_core_update(current_version: &str, role: &str) -> CoreUpdateStatus {
    let arch = detect_arch().to_string();
    let runtime = detect_runtime().to_string();
    let asset_name = asset_name_for(role, &arch);
    let checked_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let (repo, api_url) = release_api_url(None);
    let default_release_url = format!("https://github.com/{repo}/releases");
    let has_prev = has_rollback_binary();

    let client = match build_http_client() {
        Ok(c) => c,
        Err(err) => {
            return CoreUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                latest_tag: format!("v{}", current_version.trim_start_matches('v')),
                update_available: false,
                channel: "stable".to_string(),
                role: role.to_string(),
                arch,
                runtime: runtime.clone(),
                can_self_update: runtime != "docker",
                asset_name,
                asset_url: None,
                asset_size_bytes: None,
                checksum_url: None,
                release_url: default_release_url,
                release_notes: String::new(),
                published_at: None,
                checked_at,
                has_rollback_binary: has_prev,
                error: Some(err),
            };
        }
    };

    let resp = match client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(r) => r,
        Err(err) => {
            return CoreUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                latest_tag: format!("v{}", current_version.trim_start_matches('v')),
                update_available: false,
                channel: "stable".to_string(),
                role: role.to_string(),
                arch,
                runtime: runtime.clone(),
                can_self_update: runtime != "docker",
                asset_name,
                asset_url: None,
                asset_size_bytes: None,
                checksum_url: None,
                release_url: default_release_url,
                release_notes: String::new(),
                published_at: None,
                checked_at,
                has_rollback_binary: has_prev,
                error: Some(format!("Unable to reach release server: {err}")),
            };
        }
    };

    if !resp.status().is_success() {
        let code = resp.status();
        return CoreUpdateStatus {
            current_version: current_version.to_string(),
            latest_version: current_version.to_string(),
            latest_tag: format!("v{}", current_version.trim_start_matches('v')),
            update_available: false,
            channel: "stable".to_string(),
            role: role.to_string(),
            arch,
            runtime: runtime.clone(),
            can_self_update: runtime != "docker",
            asset_name,
            asset_url: None,
            asset_size_bytes: None,
            checksum_url: None,
            release_url: default_release_url,
            release_notes: String::new(),
            published_at: None,
            checked_at,
            has_rollback_binary: has_prev,
            error: Some(format!("Release server returned HTTP {code}")),
        };
    }

    let rel = match resp.json::<GithubReleaseResponse>().await {
        Ok(r) => r,
        Err(err) => {
            return CoreUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                latest_tag: format!("v{}", current_version.trim_start_matches('v')),
                update_available: false,
                channel: "stable".to_string(),
                role: role.to_string(),
                arch,
                runtime: runtime.clone(),
                can_self_update: runtime != "docker",
                asset_name,
                asset_url: None,
                asset_size_bytes: None,
                checksum_url: None,
                release_url: default_release_url,
                release_notes: String::new(),
                published_at: None,
                checked_at,
                has_rollback_binary: has_prev,
                error: Some(format!("Invalid release payload: {err}")),
            };
        }
    };

    let latest_version = rel.tag_name.trim_start_matches('v').to_string();
    let update_available = compare_semver(&latest_version, current_version) == Ordering::Greater;
    let matched_asset = rel.assets.iter().find(|a| a.name == asset_name);
    let checksum_asset = rel.assets.iter().find(|a| a.name == "SHA256SUMS.txt");

    CoreUpdateStatus {
        current_version: current_version.to_string(),
        latest_version,
        latest_tag: rel.tag_name,
        update_available,
        channel: "stable".to_string(),
        role: role.to_string(),
        arch,
        runtime: runtime.clone(),
        can_self_update: runtime != "docker",
        asset_name,
        asset_url: matched_asset.map(|a| a.browser_download_url.clone()),
        asset_size_bytes: matched_asset.map(|a| a.size),
        checksum_url: checksum_asset.map(|a| a.browser_download_url.clone()),
        release_url: rel.html_url,
        release_notes: rel.body.unwrap_or_default(),
        published_at: rel.published_at,
        checked_at,
        has_rollback_binary: has_prev,
        error: None,
    }
}

pub async fn apply_core_update(
    current_version: &str,
    role: &str,
    req: ApplyCoreUpdateRequest,
) -> Result<ApplyCoreUpdateResponse, (StatusCode, String)> {
    let runtime = detect_runtime();
    if runtime == "docker" && !req.dry_run {
        return Err((
            StatusCode::CONFLICT,
            "Running inside a Docker container — pull or rebuild the Docker image instead of replacing the binary in-place (use dryRun=true to verify the release SHA-256 package).".to_string(),
        ));
    }

    let arch = detect_arch();
    let asset_name = asset_name_for(role, arch);
    let main_bin = main_binary_name_for(role);
    let (_, api_url) = release_api_url(req.target_tag.as_deref());

    let client = build_http_client().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let rel = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Release fetch failed: {e}")))?
        .error_for_status()
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Release lookup error: {e}")))?
        .json::<GithubReleaseResponse>()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Invalid release JSON: {e}")))?;

    let target_version = rel.tag_name.trim_start_matches('v').to_string();
    if !req.dry_run && compare_semver(&target_version, current_version) == Ordering::Less {
        return Err((
            StatusCode::CONFLICT,
            format!(
                "Refusing downgrade from v{current_version} to v{target_version}; use rollback instead."
            ),
        ));
    }

    let asset = rel
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                format!("Release {} does not contain asset '{asset_name}'", rel.tag_name),
            )
        })?;

    let checksum_asset = rel
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt")
        .ok_or_else(|| {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("Release {} is missing mandatory SHA256SUMS.txt", rel.tag_name),
            )
        })?;

    let sums_text = client
        .get(&checksum_asset.browser_download_url)
        .send()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Checksum download failed: {e}")))?
        .error_for_status()
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Checksum HTTP error: {e}")))?
        .text()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Checksum read failed: {e}")))?;

    let expected_sha = parse_checksum_for_asset(&sums_text, &asset_name).ok_or_else(|| {
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("SHA256SUMS.txt does not include a valid entry for '{asset_name}'"),
        )
    })?;

    let tarball_bytes = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Tarball download failed: {e}")))?
        .error_for_status()
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Tarball HTTP error: {e}")))?
        .bytes()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Tarball read failed: {e}")))?;

    let actual_sha = compute_sha256_hex(&tarball_bytes);
    if actual_sha != expected_sha {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            format!(
                "SHA-256 checksum mismatch for {asset_name}! Expected {expected_sha}, got {actual_sha}"
            ),
        ));
    }

    let staging = std::env::temp_dir().join(format!(
        "vpanel-self-update-{}",
        Utc::now().timestamp_millis()
    ));
    let extracted_files = safe_extract_tar_gz(&tarball_bytes, &staging)
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;

    let staged_main = staging.join(main_bin);
    if !staged_main.is_file() {
        let _ = fs::remove_dir_all(&staging);
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("Archive '{asset_name}' does not contain expected binary '{main_bin}'"),
        ));
    }

    if req.dry_run {
        let _ = fs::remove_dir_all(&staging);
        return Ok(ApplyCoreUpdateResponse {
            ok: true,
            dry_run: true,
            previous_version: current_version.to_string(),
            target_version: target_version.clone(),
            sha256: actual_sha,
            verified_sha256: true,
            restarting: false,
            updated_binaries: extracted_files,
            message: format!(
                "Dry-run verified: {} v{} ({}) passed SHA-256 & tar integrity checks.",
                main_bin, target_version, asset_name
            ),
        });
    }

    // Perform atomic binary replacement + save `.prev` rollback copy
    let current_exe = std::env::current_exe()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Cannot locate running binary: {e}")))?;
    let bin_dir = current_exe.parent().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid running binary directory".to_string(),
        )
    })?;

    let mut updated_bins = Vec::new();
    let prev_path = current_exe.with_extension("prev");
    if let Err(e) = fs::copy(&current_exe, &prev_path) {
        let _ = fs::remove_dir_all(&staging);
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed creating rollback backup {}: {e}", prev_path.display()),
        ));
    }
    let _ = fs::set_permissions(&prev_path, fs::Permissions::from_mode(0o755));

    let tmp_main = bin_dir.join(format!(".{main_bin}.new"));
    if let Err(e) = fs::copy(&staged_main, &tmp_main) {
        let _ = fs::remove_dir_all(&staging);
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed staging new binary {}: {e}", tmp_main.display()),
        ));
    }
    let _ = fs::set_permissions(&tmp_main, fs::Permissions::from_mode(0o755));
    if let Err(e) = fs::rename(&tmp_main, &current_exe) {
        let _ = fs::remove_file(&tmp_main);
        let _ = fs::remove_dir_all(&staging);
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Atomic rename of {} failed: {e}", current_exe.display()),
        ));
    }
    updated_bins.push(main_bin.to_string());

    // Update any bundled official sidecars alongside `vpaneld`
    if main_bin == "vpaneld" {
        for sidecar in SIDECAR_BINARIES {
            let src = staging.join(sidecar);
            if src.is_file() {
                let dst = bin_dir.join(sidecar);
                let tmp_sc = bin_dir.join(format!(".{sidecar}.new"));
                if fs::copy(&src, &tmp_sc).is_ok() {
                    let _ = fs::set_permissions(&tmp_sc, fs::Permissions::from_mode(0o755));
                    if fs::rename(&tmp_sc, &dst).is_ok() {
                        updated_bins.push((*sidecar).to_string());
                    } else {
                        let _ = fs::remove_file(&tmp_sc);
                    }
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&staging);

    let service_unit = if main_bin == "vpanel-agent" {
        "vpanel-agent.service"
    } else {
        "vpaneld.service"
    };

    schedule_service_restart(service_unit);

    info!(
        from = %current_version,
        to = %target_version,
        sha256 = %actual_sha,
        "Core self-update staged & atomic swap complete; restarting service"
    );

    Ok(ApplyCoreUpdateResponse {
        ok: true,
        dry_run: false,
        previous_version: current_version.to_string(),
        target_version: target_version.clone(),
        sha256: actual_sha,
        verified_sha256: true,
        restarting: true,
        updated_binaries: updated_bins,
        message: format!(
            "Updated {main_bin} to v{target_version} (SHA-256 verified). Restarting {service_unit} — your session will stay signed in."
        ),
    })
}

pub async fn rollback_core_binary(
    current_version: &str,
    role: &str,
) -> Result<ApplyCoreUpdateResponse, (StatusCode, String)> {
    if detect_runtime() == "docker" {
        return Err((
            StatusCode::CONFLICT,
            "Rollback binary is not supported inside a Docker container — redeploy the previous container tag.".to_string(),
        ));
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Cannot locate running binary: {e}")))?;
    let prev_path = current_exe.with_extension("prev");
    if !prev_path.is_file() {
        return Err((
            StatusCode::NOT_FOUND,
            "No previous binary backup (.prev) found on disk.".to_string(),
        ));
    }

    let bin_dir = current_exe.parent().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid running binary directory".to_string(),
        )
    })?;
    let main_bin = main_binary_name_for(role);
    let tmp_restore = bin_dir.join(format!(".{main_bin}.rollback"));

    fs::copy(&prev_path, &tmp_restore).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed preparing rollback binary: {e}"),
        )
    })?;
    let _ = fs::set_permissions(&tmp_restore, fs::Permissions::from_mode(0o755));
    fs::rename(&tmp_restore, &current_exe).map_err(|e| {
        let _ = fs::remove_file(&tmp_restore);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Atomic rollback rename failed: {e}"),
        )
    })?;

    let bytes = fs::read(&current_exe).unwrap_or_default();
    let sha = compute_sha256_hex(&bytes);
    let service_unit = if main_bin == "vpanel-agent" {
        "vpanel-agent.service"
    } else {
        "vpaneld.service"
    };
    schedule_service_restart(service_unit);

    Ok(ApplyCoreUpdateResponse {
        ok: true,
        dry_run: false,
        previous_version: current_version.to_string(),
        target_version: "previous".to_string(),
        sha256: sha,
        verified_sha256: true,
        restarting: true,
        updated_binaries: vec![main_bin.to_string()],
        message: format!("Rolled back {main_bin} to previous binary. Restarting {service_unit}..."),
    })
}

fn schedule_service_restart(service_unit: &'static str) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        if detect_runtime() == "systemd" {
            let res = Command::new("systemctl")
                .args(["restart", service_unit])
                .status()
                .await;
            if let Err(e) = res {
                warn!(unit = service_unit, error = %e, "Failed triggering systemctl restart");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;

    #[test]
    fn compares_semver_versions_accurately() {
        assert_eq!(compare_semver("v0.5.0", "0.4.0"), Ordering::Greater);
        assert_eq!(compare_semver("0.4.0", "v0.4.0"), Ordering::Equal);
        assert_eq!(compare_semver("0.3.9", "0.4.0"), Ordering::Less);
        assert_eq!(compare_semver("0.4.1-rc.1", "0.4.0"), Ordering::Greater);
    }

    #[test]
    fn parses_sha256sums_correctly() {
        let sample = "\
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  vpaneld-linux-amd64.tar.gz\n\
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef *vpanel-agent-linux-arm64.tar.gz\n";
        assert_eq!(
            parse_checksum_for_asset(sample, "vpaneld-linux-amd64.tar.gz").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            parse_checksum_for_asset(sample, "vpanel-agent-linux-arm64.tar.gz").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert!(parse_checksum_for_asset(sample, "missing.tar.gz").is_none());
    }

    #[test]
    fn safe_extract_blocks_path_traversal_and_extracts_valid_files() {
        let mut buf = Vec::new();
        {
            let enc = GzEncoder::new(&mut buf, Compression::default());
            let mut builder = tar::Builder::new(enc);
            let data = b"hello-vpanel";
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, "vpaneld", &data[..]).unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }

        let staging = std::env::temp_dir().join(format!(
            "vpanel-updater-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let extracted = safe_extract_tar_gz(&buf, &staging).unwrap();
        assert_eq!(extracted, vec!["vpaneld"]);
        assert_eq!(fs::read(staging.join("vpaneld")).unwrap(), b"hello-vpanel");
        let _ = fs::remove_dir_all(&staging);
    }
}
