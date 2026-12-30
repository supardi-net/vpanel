use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command as StdCommand;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use vpanel_core::{ApiMessage, AuthManager};

use crate::db::ControlPlaneDb;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub action: String, // "check" | "dry-run" | "apply" | "rollback"
    pub from_version: String,
    pub to_version: String,
    pub sha256_prefix: String,
    pub status: String, // "ok" | "failed" | "rolled-back"
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedUpdateState {
    pub repo: String,
    pub channel: String, // "stable" | "prerelease"
    pub auto_check_enabled: bool,
    pub last_checked_at: Option<String>,
    pub latest_version: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub backup_path: Option<String>,
    pub backup_version: Option<String>,
    #[serde(default)]
    pub history: Vec<UpdateHistoryEntry>,
}

impl Default for PersistedUpdateState {
    fn default() -> Self {
        let repo = std::env::var("VPANEL_GITHUB_REPO")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "supardi-net/vpanel".to_string());
        Self {
            repo,
            channel: "stable".to_string(),
            auto_check_enabled: true,
            last_checked_at: None,
            latest_version: None,
            release_notes: None,
            release_url: None,
            published_at: None,
            download_url: None,
            checksum_url: None,
            backup_path: None,
            backup_version: None,
            history: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemUpdateStatusResponse {
    pub ok: bool,
    pub current_version: String,
    pub target_binary: String,
    pub arch: String,
    pub binary_path: String,
    pub systemd_available: bool,
    pub repo: String,
    pub channel: String,
    pub auto_check_enabled: bool,
    pub last_checked_at: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub backup_available: bool,
    pub backup_version: Option<String>,
    pub history: Vec<UpdateHistoryEntry>,
}

#[derive(Clone)]
pub struct UpdaterState {
    data_dir: PathBuf,
    binary_path: PathBuf,
    auth: AuthManager,
    db: ControlPlaneDb,
    http: reqwest::Client,
    inner: Arc<RwLock<PersistedUpdateState>>,
}

pub fn detect_linux_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}

fn systemd_is_active() -> bool {
    Path::new("/run/systemd/system").is_dir()
        && StdCommand::new("systemctl")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
}

/// Parses `v0.4.2-beta.1` -> `((0, 4, 2), pre_is_empty)` for semver comparison.
pub fn parse_semver_tuple(raw: &str) -> Option<((u64, u64, u64), bool)> {
    let trimmed = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let (core, pre) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (trimmed, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let major = parts[0].parse::<u64>().ok()?;
    let minor = parts[1].parse::<u64>().ok()?;
    let patch = parts[2].parse::<u64>().ok()?;
    Some(((major, minor, patch), pre.is_none()))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some((c_ver, c_stable)), Some((n_ver, n_stable))) => {
            if n_ver != c_ver {
                n_ver > c_ver
            } else {
                // Stable 0.5.0 is newer than prerelease 0.5.0-rc.1
                n_stable && !c_stable
            }
        }
        _ => candidate.trim().trim_start_matches('v') != current.trim().trim_start_matches('v'),
    }
}

/// Extracts the 64-char hex SHA-256 checksum for `filename` from standard `SHA256SUMS.txt`.
pub fn parse_sha256sums(sums_text: &str, filename: &str) -> Option<String> {
    let target = filename.trim();
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_part) = parts.next() else {
            continue;
        };
        let clean_file = file_part.trim_start_matches('*').trim_start_matches("./");
        let base_file = clean_file.rsplit('/').next().unwrap_or(clean_file);
        if (clean_file == target || base_file == target)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn is_safe_update_url(url: &str) -> bool {
    let clean = url.trim();
    if clean.starts_with("https://") {
        return true;
    }
    // Allow loopback HTTP strictly for automated tests and local sandbox verification
    clean.starts_with("http://127.0.0.1:")
        || clean.starts_with("http://localhost:")
        || clean.starts_with("http://[::1]:")
}

fn is_valid_github_repo(repo: &str) -> bool {
    let Some((owner, name)) = repo.trim().split_once('/') else {
        return false;
    };
    !owner.is_empty()
        && !name.is_empty()
        && !name.contains('/')
        && owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn verify_tar_no_zip_slip(archive: &Path) -> Result<(), String> {
    let out = StdCommand::new("tar")
        .args(["-tzf"])
        .arg(archive)
        .output()
        .map_err(|e| format!("Failed listing update tarball: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    for entry in String::from_utf8_lossy(&out.stdout).lines() {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('/') || trimmed.starts_with('\\') {
            return Err(format!("Blocked absolute path in update archive: {trimmed}"));
        }
        for comp in Path::new(trimmed).components() {
            if matches!(
                comp,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            ) {
                return Err(format!("Blocked zip-slip entry in update archive: {trimmed}"));
            }
        }
    }
    Ok(())
}

/// Performs verified SHA-256 extraction + POSIX atomic swap (`.new` -> target) with backup creation.
pub fn apply_verified_tarball_atomic(
    tarball_bytes: &[u8],
    expected_sha256: &str,
    binary_name: &str,
    target_binary: &Path,
    staging_root: &Path,
    current_version: &str,
    dry_run: bool,
) -> Result<(String, Option<PathBuf>), String> {
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid SHA-256 expected checksum format (must be 64 hex chars)".to_string());
    }

    let actual = hex::encode(Sha256::digest(tarball_bytes));
    if !vpanel_core::constant_time_eq(actual.as_bytes(), expected.as_bytes()) {
        return Err(format!(
            "SHA-256 checksum mismatch! Expected {expected}, got {actual}. Update aborted."
        ));
    }

    fs::create_dir_all(staging_root)
        .map_err(|e| format!("Failed creating update staging dir: {e}"))?;
    let work_dir = staging_root.join(format!("stage-{}", Utc::now().timestamp_millis()));
    fs::create_dir_all(&work_dir).map_err(|e| format!("Failed creating work dir: {e}"))?;

    let archive_path = work_dir.join("release.tar.gz");
    let extract_dir = work_dir.join("extracted");
    fs::create_dir_all(&extract_dir).map_err(|e| format!("mkdir extracted failed: {e}"))?;

    let outcome = (|| -> Result<(String, Option<PathBuf>), String> {
        fs::write(&archive_path, tarball_bytes)
            .map_err(|e| format!("Failed writing tarball: {e}"))?;
        verify_tar_no_zip_slip(&archive_path)?;

        let ext = StdCommand::new("tar")
            .args(["-xzf"])
            .arg(&archive_path)
            .args(["-C"])
            .arg(&extract_dir)
            .output()
            .map_err(|e| format!("tar extraction failed: {e}"))?;
        if !ext.status.success() {
            return Err(String::from_utf8_lossy(&ext.stderr).trim().to_string());
        }

        // Locate binary either at root of tarball or 1 level nested
        let mut candidate = extract_dir.join(binary_name);
        if !candidate.is_file() {
            if let Ok(entries) = fs::read_dir(&extract_dir) {
                for ent in entries.flatten() {
                    let sub = ent.path().join(binary_name);
                    if sub.is_file() {
                        candidate = sub;
                        break;
                    }
                }
            }
        }
        if !candidate.is_file() {
            return Err(format!(
                "Verified archive does not contain expected binary '{binary_name}'"
            ));
        }

        if dry_run {
            return Ok((actual, None));
        }

        let parent = target_binary
            .parent()
            .ok_or_else(|| "Invalid target binary path".to_string())?;
        fs::create_dir_all(parent).map_err(|e| format!("mkdir binary parent failed: {e}"))?;

        let backup_path = if target_binary.is_file() {
            let bp = parent.join(format!("{binary_name}.bak.{current_version}"));
            fs::copy(target_binary, &bp)
                .map_err(|e| format!("Failed creating pre-update backup: {e}"))?;
            #[cfg(unix)]
            {
                let _ = fs::set_permissions(&bp, fs::Permissions::from_mode(0o755));
            }
            Some(bp)
        } else {
            None
        };

        // Stage next binary on the SAME filesystem as target so `fs::rename` is POSIX-atomic
        let staged_new = parent.join(format!(".{binary_name}.new.{}", Utc::now().timestamp_millis()));
        fs::copy(&candidate, &staged_new)
            .map_err(|e| format!("Failed staging new binary: {e}"))?;
        #[cfg(unix)]
        {
            fs::set_permissions(&staged_new, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Failed setting +x on new binary: {e}"))?;
        }
        fs::rename(&staged_new, target_binary).map_err(|e| {
            let _ = fs::remove_file(&staged_new);
            format!("Atomic binary swap failed: {e}")
        })?;

        // Also atomically refresh any bundled official sidecar binaries (`vpanel-plugin-*`) in the same dir
        if let Ok(entries) = fs::read_dir(&extract_dir) {
            for ent in entries.flatten() {
                let fname = ent.file_name().to_string_lossy().to_string();
                if fname.starts_with("vpanel-plugin-") && ent.path().is_file() {
                    let dst = parent.join(&fname);
                    let tmp = parent.join(format!(".{fname}.new.{}", Utc::now().timestamp_millis()));
                    if fs::copy(ent.path(), &tmp).is_ok() {
                        #[cfg(unix)]
                        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
                        if fs::rename(&tmp, &dst).is_err() {
                            let _ = fs::remove_file(&tmp);
                        }
                    }
                }
            }
        }

        Ok((actual, backup_path))
    })();

    let _ = fs::remove_dir_all(&work_dir);
    outcome
}

/// Atomically restores `backup_path` over `target_binary`.
pub fn rollback_binary_atomic(backup_path: &Path, target_binary: &Path) -> Result<(), String> {
    if !backup_path.is_file() {
        return Err(format!(
            "Backup binary '{}' does not exist on disk",
            backup_path.display()
        ));
    }
    let parent = target_binary
        .parent()
        .ok_or_else(|| "Invalid target binary path".to_string())?;
    let staged = parent.join(format!(".vpaneld.rollback.{}", Utc::now().timestamp_millis()));
    fs::copy(backup_path, &staged).map_err(|e| format!("Failed staging rollback binary: {e}"))?;
    #[cfg(unix)]
    {
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("chmod +x rollback binary failed: {e}"))?;
    }
    fs::rename(&staged, target_binary).map_err(|e| {
        let _ = fs::remove_file(&staged);
        format!("Atomic rollback rename failed: {e}")
    })?;
    Ok(())
}

/// Spawns a detached shell watchdog when running under systemd: restarts `vpaneld.service`,
/// polls `/api/v1/health` for 15s, and automatically rolls back to `backup_path` if unhealthy.
fn spawn_systemd_restart_with_auto_rollback(target_binary: &Path, backup_path: Option<&Path>) {
    if cfg!(test) || !systemd_is_active() {
        return;
    }
    let health_port = std::env::var("VPANEL_ADMIN_ADDR")
        .ok()
        .and_then(|a| a.rsplit(':').next()?.parse::<u16>().ok())
        .unwrap_or(8443);
    let bin = target_binary.display().to_string();
    let bak = backup_path.map(|p| p.display().to_string()).unwrap_or_default();

    let script = format!(
        "sleep 1; \
         systemctl restart vpaneld.service || true; \
         ok=0; \
         for i in $(seq 1 15); do \
           if curl -fsSk --max-time 2 http://127.0.0.1:{health_port}/api/v1/health >/dev/null 2>&1 || \
              curl -fsSk --max-time 2 https://127.0.0.1:{health_port}/api/v1/health >/dev/null 2>&1; then \
             ok=1; break; \
           fi; \
           sleep 1; \
         done; \
         if [ \"$ok\" -ne 1 ] && [ -n \"{bak}\" ] && [ -f \"{bak}\" ]; then \
           cp -f \"{bak}\" \"{bin}.rollback\" && chmod 0755 \"{bin}.rollback\" && mv -f \"{bin}.rollback\" \"{bin}\"; \
           systemctl restart vpaneld.service || true; \
         fi"
    );
    // Prefer `systemd-run --no-block` so the restart + 15s health/rollback watchdog runs in its own
    // transient unit and is NOT killed when `vpaneld.service` stops during restart.
    let detached = StdCommand::new("systemd-run")
        .args([
            "--no-block",
            "--collect",
            "--description=vPanel Self-Update Restart & Auto-Rollback Watchdog",
            "/bin/sh",
            "-c",
            &script,
        ])
        .spawn();
    if detached.is_err() {
        let _ = StdCommand::new("sh").args(["-c", &script]).spawn();
    }
}

impl UpdaterState {
    pub fn new(data_dir: PathBuf, auth: AuthManager, db: ControlPlaneDb) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let state_path = data_dir.join("update-state.json");
        let loaded = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedUpdateState>(&s).ok())
            .unwrap_or_default();
        let binary_path = std::env::var("VPANEL_SELF_BINARY_PATH")
            .ok()
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| {
                std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/usr/local/bin/vpaneld"))
            });
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(300))
            .user_agent(format!("vpanel-updater/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("updater http client");
        Self {
            data_dir,
            binary_path,
            auth,
            db,
            http,
            inner: Arc::new(RwLock::new(loaded)),
        }
    }

    fn persist(&self) {
        if let Ok(guard) = self.inner.read() {
            if let Ok(raw) = serde_json::to_string_pretty(&*guard) {
                let _ = fs::write(self.data_dir.join("update-state.json"), raw);
            }
        }
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
        if let Some(session) = self.auth.verify_cookie_header(cookie) {
            return Ok(session.username);
        }
        let bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        if let Some(raw) = bearer {
            if let Some(tok) = self.auth.verify_api_token(raw) {
                return Ok(format!("token:{}", tok.name));
            }
        }
        if self.auth.require_auth() {
            return Err(StatusCode::UNAUTHORIZED);
        }
        Ok("admin".to_string())
    }

    fn snapshot_status(&self) -> SystemUpdateStatusResponse {
        let cur = env!("CARGO_PKG_VERSION").to_string();
        let guard = self.inner.read().expect("updater lock");
        let update_available = guard
            .latest_version
            .as_deref()
            .map(|lv| is_newer_version(&cur, lv))
            .unwrap_or(false);
        let backup_available = guard
            .backup_path
            .as_deref()
            .map(|p| Path::new(p).is_file())
            .unwrap_or(false);
        SystemUpdateStatusResponse {
            ok: true,
            current_version: cur,
            target_binary: "vpaneld".to_string(),
            arch: detect_linux_arch().to_string(),
            binary_path: self.binary_path.display().to_string(),
            systemd_available: systemd_is_active(),
            repo: guard.repo.clone(),
            channel: guard.channel.clone(),
            auto_check_enabled: guard.auto_check_enabled,
            last_checked_at: guard.last_checked_at.clone(),
            latest_version: guard.latest_version.clone(),
            update_available,
            release_notes: guard.release_notes.clone(),
            release_url: guard.release_url.clone(),
            published_at: guard.published_at.clone(),
            download_url: guard.download_url.clone(),
            checksum_url: guard.checksum_url.clone(),
            backup_available,
            backup_version: if backup_available {
                guard.backup_version.clone()
            } else {
                None
            },
            history: guard.history.clone(),
        }
    }

    fn push_history(&self, entry: UpdateHistoryEntry) {
        if let Ok(mut guard) = self.inner.write() {
            guard.history.insert(0, entry);
            guard.history.truncate(25);
        }
        self.persist();
    }
}

pub fn build_updater_router(state: UpdaterState) -> Router {
    Router::new()
        .route("/api/v1/panel-updates/status", get(update_status_handler))
        .route("/api/v1/panel-updates/check", post(update_check_handler))
        .route("/api/v1/panel-updates/apply", post(update_apply_handler))
        .route(
            "/api/v1/panel-updates/rollback",
            post(update_rollback_handler),
        )
        .route("/api/v1/panel-updates/config", put(update_config_handler))
        .with_state(state)
}

async fn update_status_handler(
    State(state): State<UpdaterState>,
    headers: HeaderMap,
) -> Result<Json<SystemUpdateStatusResponse>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.snapshot_status()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateConfigRequest {
    channel: Option<String>,
    auto_check_enabled: Option<bool>,
    repo: Option<String>,
}

async fn update_config_handler(
    State(state): State<UpdaterState>,
    headers: HeaderMap,
    Json(req): Json<UpdateConfigRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    {
        let mut guard = state.inner.write().expect("updater lock");
        if let Some(ch) = req.channel {
            if matches!(ch.as_str(), "stable" | "prerelease") {
                guard.channel = ch;
            }
        }
        if let Some(ac) = req.auto_check_enabled {
            guard.auto_check_enabled = ac;
        }
        if let Some(repo) = req.repo {
            if !is_valid_github_repo(&repo) {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    Json(ApiMessage {
                        ok: false,
                        message: "Repository must be in 'owner/name' format".to_string(),
                    }),
                )
                    .into_response());
            }
            guard.repo = repo.trim().to_string();
        }
    }
    state.persist();
    state.db.append_audit(
        &actor,
        "control-plane",
        "system",
        "Updated self-update channel configuration",
        "vpaneld",
        "ok",
    );
    Ok(Json(state.snapshot_status()).into_response())
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct UpdateCheckRequest {
    channel: Option<String>,
}

async fn update_check_handler(
    State(state): State<UpdaterState>,
    headers: HeaderMap,
    body: Option<Json<UpdateCheckRequest>>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let (repo, channel) = {
        let guard = state.inner.read().expect("updater lock");
        let ch = body
            .and_then(|b| b.0.channel)
            .filter(|c| matches!(c.as_str(), "stable" | "prerelease"))
            .unwrap_or_else(|| guard.channel.clone());
        (guard.repo.clone(), ch)
    };

    let api_url = if channel == "prerelease" {
        format!("https://api.github.com/repos/{repo}/releases?per_page=5")
    } else {
        format!("https://api.github.com/repos/{repo}/releases/latest")
    };

    let arch = detect_linux_arch();
    let expected_asset = format!("vpaneld-linux-{arch}.tar.gz");
    let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
    let cur = env!("CARGO_PKG_VERSION").to_string();

    let fetched: Result<Value, String> = match state.http.get(&api_url).send().await {
        Ok(resp) if resp.status().is_success() => resp
            .json::<Value>()
            .await
            .map_err(|e| format!("Invalid GitHub JSON response: {e}")),
        Ok(resp) if resp.status() == StatusCode::NOT_FOUND => {
            // Repo exists or has no published GitHub Release yet — report up-to-date gracefully
            {
                let mut guard = state.inner.write().expect("updater lock");
                guard.last_checked_at = Some(now_str.clone());
                guard.latest_version = Some(cur.clone());
                guard.release_notes = Some(
                    "No newer GitHub Release published yet; currently running latest build."
                        .to_string(),
                );
                guard.release_url = Some(format!("https://github.com/{repo}/releases"));
                guard.download_url = None;
                guard.checksum_url = None;
            }
            state.persist();
            return Ok(Json(json!({
                "ok": true,
                "message": format!("Checked {repo}: no newer release published (running v{cur})"),
                "status": state.snapshot_status()
            }))
            .into_response());
        }
        Ok(resp) => Err(format!("GitHub API returned HTTP {}", resp.status())),
        Err(e) => Err(format!("Could not reach GitHub Releases API: {e}")),
    };

    let rel_val = match fetched {
        Ok(v) => {
            if let Some(arr) = v.as_array() {
                arr.first().cloned().unwrap_or(Value::Null)
            } else {
                v
            }
        }
        Err(err_msg) => {
            state.push_history(UpdateHistoryEntry {
                id: format!("upd-{}", Utc::now().timestamp_millis()),
                timestamp: now_str,
                action: "check".to_string(),
                from_version: cur.clone(),
                to_version: cur,
                sha256_prefix: "-".to_string(),
                status: "failed".to_string(),
                message: err_msg.clone(),
            });
            return Ok((
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: err_msg,
                }),
            )
                .into_response());
        }
    };

    let tag = rel_val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().trim_start_matches('v').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| cur.clone());
    let notes = rel_val
        .get("body")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(1800).collect::<String>());
    let html_url = rel_val
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(String::from);
    let published_at = rel_val
        .get("published_at")
        .and_then(|v| v.as_str())
        .map(String::from);

    let mut download_url: Option<String> = None;
    let mut checksum_url: Option<String> = None;
    if let Some(assets) = rel_val.get("assets").and_then(|v| v.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name == expected_asset && !url.is_empty() {
                download_url = Some(url.to_string());
            } else if name.eq_ignore_ascii_case("SHA256SUMS.txt") && !url.is_empty() {
                checksum_url = Some(url.to_string());
            }
        }
    }

    {
        let mut guard = state.inner.write().expect("updater lock");
        guard.last_checked_at = Some(now_str.clone());
        guard.latest_version = Some(tag.clone());
        guard.release_notes = notes;
        guard.release_url = html_url;
        guard.published_at = published_at;
        guard.download_url = download_url;
        guard.checksum_url = checksum_url;
    }
    state.persist();

    let status = state.snapshot_status();
    let msg = if status.update_available {
        format!("Update available: v{cur} -> v{tag} ({repo})")
    } else {
        format!("vPanel v{cur} is up to date (latest: v{tag})")
    };
    state.db.append_audit(&actor, "control-plane", "system", &msg, "vpaneld", "ok");
    Ok(Json(json!({
        "ok": true,
        "message": msg,
        "status": status
    }))
    .into_response())
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct UpdateApplyRequest {
    target_version: Option<String>,
    download_url: Option<String>,
    checksum_url: Option<String>,
    expected_sha256: Option<String>,
    #[serde(default)]
    dry_run: bool,
}

async fn update_apply_handler(
    State(state): State<UpdaterState>,
    headers: HeaderMap,
    Json(req): Json<UpdateApplyRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let cur = env!("CARGO_PKG_VERSION").to_string();
    let (saved_ver, saved_dl, saved_sum) = {
        let g = state.inner.read().expect("updater lock");
        (
            g.latest_version.clone(),
            g.download_url.clone(),
            g.checksum_url.clone(),
        )
    };

    let target_version = req
        .target_version
        .filter(|s| !s.trim().is_empty())
        .or(saved_ver)
        .unwrap_or_else(|| cur.clone());
    let Some(download_url) = req
        .download_url
        .filter(|s| !s.trim().is_empty())
        .or(saved_dl)
    else {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "No release tarball download URL available. Run 'Check for Updates' first."
                    .to_string(),
            }),
        )
            .into_response());
    };

    if !is_safe_update_url(&download_url) {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Update download URL must use HTTPS".to_string(),
            }),
        )
            .into_response());
    }

    // Resolve expected SHA-256 either from explicit field or SHA256SUMS.txt
    let asset_name = download_url
        .rsplit('/')
        .next()
        .unwrap_or("vpaneld-linux-amd64.tar.gz")
        .split('?')
        .next()
        .unwrap_or("vpaneld-linux-amd64.tar.gz");

    let expected_sha256 = if let Some(exp) = req.expected_sha256.filter(|s| !s.trim().is_empty()) {
        exp
    } else if let Some(sum_url) = req.checksum_url.filter(|s| !s.trim().is_empty()).or(saved_sum) {
        if !is_safe_update_url(&sum_url) {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: "Checksum URL must use HTTPS".to_string(),
                }),
            )
                .into_response());
        }
        let sums_text = match state.http.get(&sum_url).send().await {
            Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
            Ok(r) => {
                return Ok((
                    StatusCode::BAD_GATEWAY,
                    Json(ApiMessage {
                        ok: false,
                        message: format!("Failed downloading SHA256SUMS.txt (HTTP {})", r.status()),
                    }),
                )
                    .into_response());
            }
            Err(e) => {
                return Ok((
                    StatusCode::BAD_GATEWAY,
                    Json(ApiMessage {
                        ok: false,
                        message: format!("Failed downloading SHA256SUMS.txt: {e}"),
                    }),
                )
                    .into_response());
            }
        };
        match parse_sha256sums(&sums_text, asset_name) {
            Some(h) => h,
            None => {
                return Ok((
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(ApiMessage {
                        ok: false,
                        message: format!(
                            "SHA256SUMS.txt does not contain a valid checksum entry for '{asset_name}'. Refusing unverified update."
                        ),
                    }),
                )
                    .into_response());
            }
        }
    } else {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Verified SHA-256 checksum (SHA256SUMS.txt) is required before applying updates."
                    .to_string(),
            }),
        )
            .into_response());
    };

    let tarball_bytes = match state.http.get(&download_url).send().await {
        Ok(r) if r.status().is_success() => match r.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return Ok((
                    StatusCode::BAD_GATEWAY,
                    Json(ApiMessage {
                        ok: false,
                        message: format!("Failed reading release tarball stream: {e}"),
                    }),
                )
                    .into_response());
            }
        },
        Ok(r) => {
            return Ok((
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Release tarball download failed (HTTP {})", r.status()),
                }),
            )
                .into_response());
        }
        Err(e) => {
            return Ok((
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Release tarball download error: {e}"),
                }),
            )
                .into_response());
        }
    };

    let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
    let staging_root = state.data_dir.join("updates");

    match apply_verified_tarball_atomic(
        &tarball_bytes,
        &expected_sha256,
        "vpaneld",
        &state.binary_path,
        &staging_root,
        &cur,
        req.dry_run,
    ) {
        Ok((verified_sha, backup_path)) => {
            let sha_prefix: String = verified_sha.chars().take(16).collect();
            if let Some(ref bp) = backup_path {
                if let Ok(mut guard) = state.inner.write() {
                    guard.backup_path = Some(bp.display().to_string());
                    guard.backup_version = Some(cur.clone());
                }
            }
            let action = if req.dry_run { "dry-run" } else { "apply" };
            let msg = if req.dry_run {
                format!(
                    "Dry-run passed: verified SHA-256 ({sha_prefix}…) & extracted v{target_version} cleanly (live binary untouched)."
                )
            } else if systemd_is_active() {
                spawn_systemd_restart_with_auto_rollback(
                    &state.binary_path,
                    backup_path.as_deref(),
                );
                format!(
                    "Verified SHA-256 ({sha_prefix}…), atomically swapped vpaneld to v{target_version}, and triggered systemd restart with 15s auto-rollback watchdog."
                )
            } else {
                format!(
                    "Verified SHA-256 ({sha_prefix}…) and atomically swapped binary to v{target_version} (restart daemon manually in non-systemd environments)."
                )
            };
            state.push_history(UpdateHistoryEntry {
                id: format!("upd-{}", Utc::now().timestamp_millis()),
                timestamp: now_str,
                action: action.to_string(),
                from_version: cur,
                to_version: target_version.clone(),
                sha256_prefix: sha_prefix,
                status: "ok".to_string(),
                message: msg.clone(),
            });
            state
                .db
                .append_audit(&actor, "control-plane", "system", &msg, "vpaneld", "ok");
            Ok(Json(json!({
                "ok": true,
                "dryRun": req.dry_run,
                "verifiedSha256": verified_sha,
                "message": msg,
                "status": state.snapshot_status()
            }))
            .into_response())
        }
        Err(err_msg) => {
            state.push_history(UpdateHistoryEntry {
                id: format!("upd-{}", Utc::now().timestamp_millis()),
                timestamp: now_str,
                action: if req.dry_run { "dry-run" } else { "apply" }.to_string(),
                from_version: cur,
                to_version: target_version,
                sha256_prefix: "mismatch".to_string(),
                status: "failed".to_string(),
                message: err_msg.clone(),
            });
            state.db.append_audit(
                &actor,
                "control-plane",
                "security",
                &format!("Blocked panel update: {err_msg}"),
                "vpaneld",
                "warn",
            );
            Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(ApiMessage {
                    ok: false,
                    message: err_msg,
                }),
            )
                .into_response())
        }
    }
}

async fn update_rollback_handler(
    State(state): State<UpdaterState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let cur = env!("CARGO_PKG_VERSION").to_string();
    let (backup_path, backup_ver) = {
        let g = state.inner.read().expect("updater lock");
        (g.backup_path.clone(), g.backup_version.clone())
    };
    let Some(bp_str) = backup_path else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "No previous binary backup available for rollback.".to_string(),
            }),
        )
            .into_response());
    };
    let bp = PathBuf::from(&bp_str);
    let to_ver = backup_ver.unwrap_or_else(|| "previous".to_string());
    let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

    match rollback_binary_atomic(&bp, &state.binary_path) {
        Ok(()) => {
            if systemd_is_active() {
                spawn_systemd_restart_with_auto_rollback(&state.binary_path, None);
            }
            let msg = format!(
                "Atomically rolled back vpaneld binary to backup v{to_ver} ({})",
                bp.display()
            );
            state.push_history(UpdateHistoryEntry {
                id: format!("upd-{}", Utc::now().timestamp_millis()),
                timestamp: now_str,
                action: "rollback".to_string(),
                from_version: cur,
                to_version: to_ver,
                sha256_prefix: "backup".to_string(),
                status: "rolled-back".to_string(),
                message: msg.clone(),
            });
            state
                .db
                .append_audit(&actor, "control-plane", "system", &msg, "vpaneld", "warn");
            Ok(Json(json!({
                "ok": true,
                "message": msg,
                "status": state.snapshot_status()
            }))
            .into_response())
        }
        Err(err_msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: err_msg,
            }),
        )
            .into_response()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_and_sha256sums_parsing_work() {
        assert!(is_newer_version("0.4.0", "0.5.0"));
        assert!(is_newer_version("0.4.0", "v0.4.1"));
        assert!(is_newer_version("0.5.0-rc.1", "0.5.0"));
        assert!(!is_newer_version("0.4.0", "0.4.0"));
        assert!(!is_newer_version("0.5.0", "0.4.9"));

        let sums = "\
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  vpanel-agent-linux-amd64.tar.gz\n\
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  vpaneld-linux-amd64.tar.gz\n";
        assert_eq!(
            parse_sha256sums(sums, "vpaneld-linux-amd64.tar.gz").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert!(parse_sha256sums(sums, "missing.tar.gz").is_none());
    }

    #[test]
    fn verified_atomic_swap_rejects_bad_sha256_and_supports_rollback() {
        let dir = std::env::temp_dir().join(format!(
            "vpanel-updater-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let target_bin = dir.join("vpaneld");
        fs::write(&target_bin, b"OLD_BINARY_V0_4_0").unwrap();

        // Create a genuine .tar.gz containing a new `vpaneld` binary
        let src_dir = dir.join("src");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("vpaneld"), b"NEW_BINARY_V0_5_0").unwrap();
        let tar_path = dir.join("vpaneld-linux-amd64.tar.gz");
        let status = StdCommand::new("tar")
            .args(["-czf"])
            .arg(&tar_path)
            .args(["-C"])
            .arg(&src_dir)
            .arg("vpaneld")
            .status()
            .unwrap();
        assert!(status.success());
        let tar_bytes = fs::read(&tar_path).unwrap();
        let good_sha = hex::encode(Sha256::digest(&tar_bytes));
        let bad_sha = "0".repeat(64);

        // 1. Tampered SHA-256 must abort without touching binary
        let err = apply_verified_tarball_atomic(
            &tar_bytes,
            &bad_sha,
            "vpaneld",
            &target_bin,
            &dir.join("staging"),
            "0.4.0",
            false,
        )
        .unwrap_err();
        assert!(err.contains("mismatch"));
        assert_eq!(fs::read(&target_bin).unwrap(), b"OLD_BINARY_V0_4_0");

        // 2. Dry-run verifies SHA-256 & extraction without modifying target_bin
        let (dry_sha, dry_bak) = apply_verified_tarball_atomic(
            &tar_bytes,
            &good_sha,
            "vpaneld",
            &target_bin,
            &dir.join("staging"),
            "0.4.0",
            true,
        )
        .unwrap();
        assert_eq!(dry_sha, good_sha);
        assert!(dry_bak.is_none());
        assert_eq!(fs::read(&target_bin).unwrap(), b"OLD_BINARY_V0_4_0");

        // 3. Real atomic swap updates binary and creates .bak.0.4.0
        let (applied_sha, bak_path) = apply_verified_tarball_atomic(
            &tar_bytes,
            &good_sha,
            "vpaneld",
            &target_bin,
            &dir.join("staging"),
            "0.4.0",
            false,
        )
        .unwrap();
        assert_eq!(applied_sha, good_sha);
        let bak = bak_path.expect("backup path created");
        assert_eq!(fs::read(&target_bin).unwrap(), b"NEW_BINARY_V0_5_0");
        assert_eq!(fs::read(&bak).unwrap(), b"OLD_BINARY_V0_4_0");

        // 4. Atomic rollback restores OLD_BINARY_V0_4_0
        rollback_binary_atomic(&bak, &target_bin).unwrap();
        assert_eq!(fs::read(&target_bin).unwrap(), b"OLD_BINARY_V0_4_0");

        let _ = fs::remove_dir_all(&dir);
    }
}
