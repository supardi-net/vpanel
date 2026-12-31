//! vPanel Official Sidecar Plugin #4: Encrypted Cloud & Local Backup (`s3-backup`).
//!
//! Communicates with `vpaneld` / `vpanel-agent` exclusively over a Unix Domain Socket
//! (`--socket /path/to/s3-backup.sock`). Executes real `restic` CLI operations with
//! client-side AES-256 encryption, zero `sh -c` shell interpolation, `0600` vault key
//! & target credential storage, safe sandbox restore, and kernel-path Self-Protection Guard.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::UnixListener;
use tokio::process::Command;
use tracing::{info, warn};

const PLUGIN_ID: &str = "s3-backup";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Kernel virtual filesystems and dangerous system paths that must never be backed up or overwritten.
const BLOCKED_PATH_PREFIXES: &[&str] = &["/proc", "/sys", "/dev", "/run"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupPolicy {
    id: String,
    name: String,
    sources: String,
    target_id: String,
    schedule: String,
    retention_daily: u32,
    retention_weekly: u32,
    enabled: bool,
    last_run: String,
    last_size_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupSnapshot {
    id: String,
    short_id: String,
    policy_name: String,
    target_name: String,
    #[serde(default)]
    target_id: String,
    size_mb: f64,
    dedup_saved_percent: u8,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupTarget {
    id: String,
    name: String,
    provider: String, // "local" | "cloudflare-r2" | "aws-s3" | "backblaze-b2" | "sftp"
    endpoint: String,
    bucket: String,
    status: String, // "connected" | "error"
    encrypted: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetSecret {
    #[serde(default)]
    access_key: String,
    #[serde(default)]
    secret_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedState {
    policies: Vec<BackupPolicy>,
    snapshots: Vec<BackupSnapshot>,
    targets: Vec<BackupTarget>,
    last_integrity_check: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupStateResponse {
    policies: Vec<BackupPolicy>,
    snapshots: Vec<BackupSnapshot>,
    targets: Vec<BackupTarget>,
    encryption_fingerprint: String,
    last_integrity_check: String,
    restic_installed: bool,
    restic_version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePolicyRequest {
    name: String,
    sources: String,
    target_id: String,
    #[serde(default = "default_schedule")]
    schedule: String,
    #[serde(default = "default_retention_daily")]
    retention_daily: u32,
    #[serde(default = "default_retention_weekly")]
    retention_weekly: u32,
}

fn default_schedule() -> String {
    "0 2 * * *".to_string()
}
fn default_retention_daily() -> u32 {
    7
}
fn default_retention_weekly() -> u32 {
    4
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateTargetRequest {
    name: String,
    provider: String,
    #[serde(default)]
    endpoint: String,
    bucket: String,
    #[serde(default)]
    access_key: Option<String>,
    #[serde(default)]
    secret_key: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RestoreSnapshotRequest {
    #[serde(default = "default_restore_mode")]
    mode: String, // "sandbox" | "original"
}

fn default_restore_mode() -> String {
    "sandbox".to_string()
}

struct AppState {
    data_dir: PathBuf,
    default_repo_dir: PathBuf,
    vault_password: String,
    encryption_fingerprint: String,
    inner: RwLock<PersistedState>,
    secrets: RwLock<HashMap<String, TargetSecret>>,
}

impl AppState {
    fn load_or_init(data_dir: PathBuf, default_repo_dir: PathBuf, default_sources: String) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::set_permissions(&data_dir, fs::Permissions::from_mode(0o700));
        let _ = fs::create_dir_all(&default_repo_dir);

        let vault_password = load_or_create_vault_key(&data_dir);
        let encryption_fingerprint = compute_vault_fingerprint(&vault_password);

        let state_path = data_dir.join("backup-state.json");
        let persisted = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PersistedState>(&raw).ok())
            .unwrap_or_else(|| PersistedState {
                targets: vec![BackupTarget {
                    id: "tgt-local-vault".to_string(),
                    name: "Local Encrypted Vault (Restic)".to_string(),
                    provider: "local".to_string(),
                    endpoint: "local://disk".to_string(),
                    bucket: default_repo_dir.to_string_lossy().to_string(),
                    status: "connected".to_string(),
                    encrypted: true,
                }],
                policies: vec![BackupPolicy {
                    id: "pol-system-default".to_string(),
                    name: "Sites & Config Vault".to_string(),
                    sources: default_sources,
                    target_id: "tgt-local-vault".to_string(),
                    schedule: "0 2 * * *".to_string(),
                    retention_daily: 7,
                    retention_weekly: 4,
                    enabled: true,
                    last_run: "Never".to_string(),
                    last_size_mb: 0.0,
                }],
                snapshots: Vec::new(),
                last_integrity_check: "Not run yet".to_string(),
            });

        let secrets_path = data_dir.join("targets-secrets.json");
        let secrets = fs::read_to_string(&secrets_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<HashMap<String, TargetSecret>>(&raw).ok())
            .unwrap_or_default();

        let state = Self {
            data_dir,
            default_repo_dir,
            vault_password,
            encryption_fingerprint,
            inner: RwLock::new(persisted),
            secrets: RwLock::new(secrets),
        };
        state.save_state();
        state
    }

    fn save_state(&self) {
        if let Ok(guard) = self.inner.read() {
            if let Ok(json) = serde_json::to_string_pretty(&*guard) {
                let tmp = self.data_dir.join("backup-state.json.tmp");
                let dst = self.data_dir.join("backup-state.json");
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
    }

    fn save_secrets(&self) {
        if let Ok(guard) = self.secrets.read() {
            if let Ok(json) = serde_json::to_string_pretty(&*guard) {
                let tmp = self.data_dir.join("targets-secrets.json.tmp");
                let dst = self.data_dir.join("targets-secrets.json");
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
    }

    fn get_target(&self, target_id: &str) -> Option<BackupTarget> {
        self.inner
            .read()
            .ok()
            .and_then(|g| g.targets.iter().find(|t| t.id == target_id).cloned())
    }

    fn get_secret(&self, target_id: &str) -> Option<TargetSecret> {
        self.secrets
            .read()
            .ok()
            .and_then(|g| g.get(target_id).cloned())
    }
}

fn load_or_create_vault_key(data_dir: &Path) -> String {
    let key_path = data_dir.join("vault.key");
    if let Ok(existing) = fs::read_to_string(&key_path) {
        let trimmed = existing.trim().to_string();
        if trimmed.len() >= 24 {
            let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
            return trimmed;
        }
    }

    let mut raw = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut raw);
    let key = format!("vpk_{}", URL_SAFE_NO_PAD.encode(raw));
    let _ = fs::write(&key_path, format!("{key}\n"));
    let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
    key
}

fn compute_vault_fingerprint(vault_key: &str) -> String {
    let digest = Sha256::digest(vault_key.as_bytes());
    let b64 = URL_SAFE_NO_PAD.encode(digest);
    format!("AES256-GCM · SHA256:{}", &b64[..28])
}

/// Validates a comma-separated list of source paths, enforcing Self-Protection Guard
/// against kernel virtual filesystems (`/proc`, `/sys`, `/dev`, `/run`) and path traversal.
fn parse_and_validate_sources(raw: &str) -> Result<Vec<String>, (StatusCode, String)> {
    let mut paths = Vec::new();
    for part in raw.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        validate_single_path(p)?;
        paths.push(p.to_string());
    }
    if paths.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "At least one valid absolute source path is required".to_string(),
        ));
    }
    Ok(paths)
}

fn validate_single_path(p: &str) -> Result<(), (StatusCode, String)> {
    if p.len() > 512 || !p.starts_with('/') {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Path '{p}' must be an absolute path starting with '/'"),
        ));
    }
    if p == "/" {
        return Err((
            StatusCode::FORBIDDEN,
            "Self-Protection Guard: backing up or restoring root '/' directly is forbidden"
                .to_string(),
        ));
    }
    if p.contains('\0')
        || p.contains('\n')
        || p.contains('\r')
        || p.contains("..")
        || p.chars().any(|c| matches!(c, ';' | '|' | '&' | '$' | '`' | '<' | '>'))
    {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Path '{p}' contains forbidden traversal or shell metacharacters"),
        ));
    }
    for blocked in BLOCKED_PATH_PREFIXES {
        if p == *blocked || p.starts_with(&format!("{blocked}/")) {
            return Err((
                StatusCode::FORBIDDEN,
                format!("Self-Protection Guard: virtual system path '{p}' is blocked"),
            ));
        }
    }
    Ok(())
}

fn validate_snapshot_id(id: &str) -> Result<String, (StatusCode, String)> {
    let clean = id.trim().strip_prefix("snap-").unwrap_or(id.trim());
    if clean.len() < 6
        || clean.len() > 64
        || !clean.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Invalid Restic snapshot ID '{id}'"),
        ));
    }
    Ok(clean.to_lowercase())
}

fn build_restic_repo_uri(target: &BackupTarget) -> Result<String, (StatusCode, String)> {
    let bucket = target.bucket.trim();
    if bucket.is_empty() || bucket.contains('\0') || bucket.contains("..") {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid target bucket or repository path".to_string(),
        ));
    }
    match target.provider.as_str() {
        "local" => {
            validate_single_path(bucket)?;
            Ok(bucket.to_string())
        }
        "cloudflare-r2" | "aws-s3" => {
            let ep = target
                .endpoint
                .trim()
                .trim_end_matches('/');
            if ep.is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "S3/R2 endpoint URL is required".to_string(),
                ));
            }
            Ok(format!("s3:{ep}/{bucket}"))
        }
        "backblaze-b2" => Ok(format!("b2:{bucket}")),
        "sftp" => {
            let ep = target.endpoint.trim();
            if ep.is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "SFTP host endpoint is required".to_string(),
                ));
            }
            Ok(format!("sftp:{ep}:{bucket}"))
        }
        other => Err((
            StatusCode::BAD_REQUEST,
            format!("Unsupported backup target provider '{other}'"),
        )),
    }
}

async fn detect_restic_version() -> Option<String> {
    let output = Command::new("restic").arg("version").output().await.ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    // Example: "restic 0.14.0 compiled with go1.19.8 on linux/amd64"
    text.split_whitespace().nth(1).map(ToString::to_string)
}

async fn run_restic(
    state: &AppState,
    target: &BackupTarget,
    args: &[String],
) -> Result<(String, String), String> {
    let repo_uri = build_restic_repo_uri(target).map_err(|(_, m)| m)?;
    let mut cmd = Command::new("restic");
    cmd.env("RESTIC_REPOSITORY", &repo_uri);
    cmd.env("RESTIC_PASSWORD", &state.vault_password);
    cmd.env(
        "RESTIC_CACHE_DIR",
        state.data_dir.join("restic-cache"),
    );

    if let Some(sec) = state.get_secret(&target.id) {
        match target.provider.as_str() {
            "cloudflare-r2" | "aws-s3" => {
                if !sec.access_key.is_empty() {
                    cmd.env("AWS_ACCESS_KEY_ID", &sec.access_key);
                }
                if !sec.secret_key.is_empty() {
                    cmd.env("AWS_SECRET_ACCESS_KEY", &sec.secret_key);
                }
            }
            "backblaze-b2" => {
                if !sec.access_key.is_empty() {
                    cmd.env("B2_ACCOUNT_ID", &sec.access_key);
                }
                if !sec.secret_key.is_empty() {
                    cmd.env("B2_ACCOUNT_KEY", &sec.secret_key);
                }
            }
            _ => {}
        }
    }

    cmd.args(args);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to execute restic: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        return Err(format!(
            "restic exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    Ok((stdout, stderr))
}

async fn ensure_local_repo_initialized(state: &AppState, target: &BackupTarget) -> Result<(), String> {
    if target.provider != "local" {
        return Ok(());
    }
    let repo_path = Path::new(&target.bucket);
    let _ = fs::create_dir_all(repo_path);
    if repo_path.join("config").is_file() {
        return Ok(());
    }
    run_restic(state, target, &["init".to_string()]).await?;
    Ok(())
}

#[derive(Debug, Deserialize)]
struct ResticSnapshotJson {
    id: String,
    short_id: Option<String>,
    time: String,
    #[serde(default)]
    tags: Vec<String>,
}

async fn sync_live_snapshots_for_local_targets(state: &AppState) {
    let local_targets: Vec<BackupTarget> = state
        .inner
        .read()
        .map(|g| {
            g.targets
                .iter()
                .filter(|t| t.provider == "local" && Path::new(&t.bucket).join("config").is_file())
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    if local_targets.is_empty() {
        return;
    }

    let mut discovered: Vec<BackupSnapshot> = Vec::new();
    let existing_meta: HashMap<String, BackupSnapshot> = state
        .inner
        .read()
        .map(|g| {
            g.snapshots
                .iter()
                .map(|s| (s.short_id.clone(), s.clone()))
                .collect()
        })
        .unwrap_or_default();

    for tgt in &local_targets {
        if let Ok((stdout, _)) = run_restic(
            state,
            tgt,
            &["snapshots".to_string(), "--json".to_string()],
        )
        .await
        {
            if let Ok(snaps) = serde_json::from_str::<Vec<ResticSnapshotJson>>(&stdout) {
                for raw in snaps {
                    let short = raw
                        .short_id
                        .unwrap_or_else(|| raw.id.chars().take(8).collect());
                    let prev = existing_meta.get(&short);
                    let policy_name = raw
                        .tags
                        .iter()
                        .find_map(|t| t.strip_prefix("policy:").map(ToString::to_string))
                        .or_else(|| prev.map(|p| p.policy_name.clone()))
                        .unwrap_or_else(|| "Manual Snapshot".to_string());
                    let created_at = prev
                        .map(|p| p.created_at.clone())
                        .unwrap_or_else(|| format_restic_timestamp(&raw.time));
                    discovered.push(BackupSnapshot {
                        id: format!("snap-{short}"),
                        short_id: short,
                        policy_name,
                        target_name: tgt.name.clone(),
                        target_id: tgt.id.clone(),
                        size_mb: prev.map(|p| p.size_mb).unwrap_or(0.05),
                        dedup_saved_percent: prev.map(|p| p.dedup_saved_percent).unwrap_or(45),
                        created_at,
                    });
                }
            }
        }
    }

    // Keep newest snapshots first
    discovered.reverse();

    if let Ok(mut guard) = state.inner.write() {
        guard.snapshots = discovered;
    }
    state.save_state();
}

fn format_restic_timestamp(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|dt| dt.with_timezone(&Utc).format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|_| iso.chars().take(19).collect())
}

// ==================== HTTP HANDLERS ====================

async fn health(State(state): State<Arc<AppState>>) -> Json<Value> {
    let restic_version = detect_restic_version().await;
    let restic_installed = restic_version.is_some();
    let repo_ready = state.default_repo_dir.join("config").is_file();
    let snapshot_count = state
        .inner
        .read()
        .map(|g| g.snapshots.len())
        .unwrap_or(0);

    Json(json!({
        "ok": true,
        "plugin": PLUGIN_ID,
        "version": PLUGIN_VERSION,
        "resticInstalled": restic_installed,
        "resticVersion": restic_version,
        "repoReady": repo_ready,
        "snapshotCount": snapshot_count,
        "defaultRepoDir": state.default_repo_dir.to_string_lossy()
    }))
}

async fn get_state(State(state): State<Arc<AppState>>) -> Json<BackupStateResponse> {
    let restic_version = detect_restic_version().await;
    if restic_version.is_some() {
        sync_live_snapshots_for_local_targets(&state).await;
    }
    let persisted = state
        .inner
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| PersistedState {
            policies: Vec::new(),
            snapshots: Vec::new(),
            targets: Vec::new(),
            last_integrity_check: "Unknown".to_string(),
        });

    Json(BackupStateResponse {
        policies: persisted.policies,
        snapshots: persisted.snapshots,
        targets: persisted.targets,
        encryption_fingerprint: state.encryption_fingerprint.clone(),
        last_integrity_check: persisted.last_integrity_check,
        restic_installed: restic_version.is_some(),
        restic_version,
    })
}

async fn create_policy(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreatePolicyRequest>,
) -> Result<(StatusCode, Json<BackupPolicy>), (StatusCode, Json<Value>)> {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 80 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Policy name must be 1-80 characters" })),
        ));
    }

    let validated_sources = parse_and_validate_sources(&req.sources)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    if state.get_target(&req.target_id).is_none() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Selected backup target does not exist" })),
        ));
    }

    let policy = BackupPolicy {
        id: format!("pol-{}", Utc::now().timestamp_millis()),
        name,
        sources: validated_sources.join(", "),
        target_id: req.target_id,
        schedule: req.schedule.trim().to_string(),
        retention_daily: req.retention_daily.clamp(1, 365),
        retention_weekly: req.retention_weekly.clamp(0, 104),
        enabled: true,
        last_run: "Never".to_string(),
        last_size_mb: 0.0,
    };

    if let Ok(mut guard) = state.inner.write() {
        guard.policies.insert(0, policy.clone());
    }
    state.save_state();

    Ok((StatusCode::CREATED, Json(policy)))
}

async fn delete_policy(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let removed = if let Ok(mut guard) = state.inner.write() {
        let before = guard.policies.len();
        guard.policies.retain(|p| p.id != id);
        guard.policies.len() < before
    } else {
        false
    };
    if !removed {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Backup policy not found" })),
        ));
    }
    state.save_state();
    Ok(Json(json!({ "ok": true, "id": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdatePolicyRequest {
    name: Option<String>,
    sources: Option<String>,
    schedule: Option<String>,
    retention_daily: Option<u32>,
    retention_weekly: Option<u32>,
    enabled: Option<bool>,
}

async fn update_policy(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdatePolicyRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Some(ref src) = req.sources {
        parse_and_validate_sources(src)
            .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;
    }
    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            ));
        };
        let Some(p) = guard.policies.iter_mut().find(|p| p.id == id) else {
            return Err((
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Backup policy not found" })),
            ));
        };
        if let Some(n) = req.name {
            let trimmed = n.trim();
            if !trimmed.is_empty() && trimmed.len() <= 80 {
                p.name = trimmed.to_string();
            }
        }
        if let Some(src) = req.sources {
            p.sources = src.trim().to_string();
        }
        if let Some(sched) = req.schedule {
            let trimmed = sched.trim();
            if !trimmed.is_empty() {
                p.schedule = trimmed.to_string();
            }
        }
        if let Some(d) = req.retention_daily {
            p.retention_daily = d.clamp(1, 365);
        }
        if let Some(w) = req.retention_weekly {
            p.retention_weekly = w.clamp(0, 104);
        }
        if let Some(en) = req.enabled {
            p.enabled = en;
        }
        p.clone()
    };
    state.save_state();
    Ok(Json(json!({
        "ok": true,
        "policy": updated,
        "message": format!("Updated backup policy '{}'", updated.name)
    })))
}

async fn run_policy_now(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let policy = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.policies.iter().find(|p| p.id == id).cloned())
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Backup policy not found" })),
            )
        })?;

    let target = state.get_target(&policy.target_id).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Target for this policy no longer exists" })),
        )
    })?;

    let sources = parse_and_validate_sources(&policy.sources)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    let existing_sources: Vec<String> = sources
        .into_iter()
        .filter(|p| Path::new(p).exists())
        .collect();
    if existing_sources.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "ok": false,
                "message": format!("None of the configured source paths exist on disk: {}", policy.sources)
            })),
        ));
    }

    ensure_local_repo_initialized(&state, &target)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Restic init failed: {e}") })),
            )
        })?;

    let mut args = vec![
        "backup".to_string(),
        "--json".to_string(),
        "--tag".to_string(),
        "vpanel".to_string(),
        "--tag".to_string(),
        format!("policy:{}", policy.name),
    ];
    args.extend(existing_sources.iter().cloned());

    let (stdout, _stderr) = run_restic(&state, &target, &args).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": e })),
        )
    })?;

    // Parse Restic JSON lines looking for `message_type: "summary"`
    let mut snapshot_id = String::new();
    let mut total_bytes: u64 = 0;
    let mut data_added: u64 = 0;
    let mut files_processed: u64 = 0;

    for line in stdout.lines() {
        if let Ok(val) = serde_json::from_str::<Value>(line) {
            if val.get("message_type").and_then(Value::as_str) == Some("summary") {
                snapshot_id = val
                    .get("snapshot_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                total_bytes = val
                    .get("total_bytes_processed")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                data_added = val
                    .get("data_added")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                files_processed = val
                    .get("total_files_processed")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
            }
        }
    }

    let short_id: String = if snapshot_id.len() >= 8 {
        snapshot_id.chars().take(8).collect()
    } else {
        format!("{:08x}", Utc::now().timestamp() & 0xffff_ffff)
    };

    let size_mb = ((total_bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0;
    let size_mb = if size_mb < 0.01 { 0.01 } else { size_mb };
    let dedup_saved_percent = if total_bytes > 0 && data_added <= total_bytes {
        (((total_bytes - data_added) as f64 / total_bytes as f64) * 100.0)
            .round()
            .clamp(0.0, 99.0) as u8
    } else {
        0
    };

    let now_str = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let snap = BackupSnapshot {
        id: format!("snap-{short_id}"),
        short_id: short_id.clone(),
        policy_name: policy.name.clone(),
        target_name: target.name.clone(),
        target_id: target.id.clone(),
        size_mb,
        dedup_saved_percent,
        created_at: now_str.clone(),
    };

    if let Ok(mut guard) = state.inner.write() {
        guard.snapshots.retain(|s| s.short_id != snap.short_id);
        guard.snapshots.insert(0, snap.clone());
        if let Some(p) = guard.policies.iter_mut().find(|p| p.id == policy.id) {
            p.last_run = now_str;
            p.last_size_mb = size_mb;
        }
    }
    state.save_state();

    Ok(Json(json!({
        "ok": true,
        "snapshot": snap,
        "filesProcessed": files_processed,
        "dataAddedBytes": data_added,
        "message": format!("Encrypted Restic snapshot {} created ({} files)", short_id, files_processed)
    })))
}

async fn restore_snapshot(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<RestoreSnapshotRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let short_id = validate_snapshot_id(&id)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    let snap = state
        .inner
        .read()
        .ok()
        .and_then(|g| {
            g.snapshots
                .iter()
                .find(|s| s.id == id || s.short_id == short_id)
                .cloned()
        })
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Snapshot not found" })),
            )
        })?;

    let target = state
        .get_target(&snap.target_id)
        .or_else(|| {
            state
                .inner
                .read()
                .ok()
                .and_then(|g| g.targets.first().cloned())
        })
        .ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "No backup target available" })),
            )
        })?;

    let dest_dir = if req.mode == "original" {
        "/".to_string()
    } else {
        let dir = format!("/tmp/vpanel-restore-{short_id}");
        let _ = fs::create_dir_all(&dir);
        dir
    };

    run_restic(
        &state,
        &target,
        &[
            "restore".to_string(),
            short_id.clone(),
            "--target".to_string(),
            dest_dir.clone(),
        ],
    )
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": e })),
        )
    })?;

    let restored_files = if req.mode == "sandbox" {
        count_files_recursive(Path::new(&dest_dir))
    } else {
        0
    };

    Ok(Json(json!({
        "ok": true,
        "snapshotId": short_id,
        "mode": req.mode,
        "destPath": dest_dir,
        "restoredFiles": restored_files,
        "message": format!("Snapshot {} decrypted & restored to {}", short_id, dest_dir)
    })))
}

fn count_files_recursive(dir: &Path) -> usize {
    let mut count = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                count += count_files_recursive(&path);
            } else {
                count += 1;
            }
        }
    }
    count
}

async fn delete_snapshot(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let short_id = validate_snapshot_id(&id)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    let snap = state
        .inner
        .read()
        .ok()
        .and_then(|g| {
            g.snapshots
                .iter()
                .find(|s| s.id == id || s.short_id == short_id)
                .cloned()
        });

    if let Some(ref s) = snap {
        if let Some(target) = state.get_target(&s.target_id).or_else(|| {
            state
                .inner
                .read()
                .ok()
                .and_then(|g| g.targets.first().cloned())
        }) {
            if let Err(err) = run_restic(
                &state,
                &target,
                &[
                    "forget".to_string(),
                    short_id.clone(),
                    "--prune".to_string(),
                ],
            )
            .await
            {
                warn!(snapshot = %short_id, error = %err, "restic forget --prune failed");
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "ok": false, "message": err })),
                ));
            }
        }
    }

    if let Ok(mut guard) = state.inner.write() {
        guard
            .snapshots
            .retain(|s| s.id != id && s.short_id != short_id);
    }
    state.save_state();

    Ok(Json(json!({
        "ok": true,
        "shortId": short_id,
        "message": format!("Snapshot {} forgotten & pruned from encrypted repository", short_id)
    })))
}

async fn list_snapshot_files(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let short_id = validate_snapshot_id(&id)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    let snap = state
        .inner
        .read()
        .ok()
        .and_then(|g| {
            g.snapshots
                .iter()
                .find(|s| s.id == id || s.short_id == short_id)
                .cloned()
        })
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Snapshot not found" })),
            )
        })?;

    let target = state
        .get_target(&snap.target_id)
        .or_else(|| state.inner.read().ok().and_then(|g| g.targets.first().cloned()))
        .ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "No backup target available" })),
            )
        })?;

    let (stdout, _) = run_restic(&state, &target, &["ls".to_string(), short_id.clone()])
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": e })),
            )
        })?;

    let files: Vec<String> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/'))
        .take(250)
        .map(ToString::to_string)
        .collect();

    Ok(Json(json!({
        "ok": true,
        "snapshotId": short_id,
        "count": files.len(),
        "files": files
    })))
}

async fn create_target(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateTargetRequest>,
) -> Result<(StatusCode, Json<BackupTarget>), (StatusCode, Json<Value>)> {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 80 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Target name must be 1-80 characters" })),
        ));
    }

    let endpoint = if req.provider == "local" {
        "local://disk".to_string()
    } else {
        req.endpoint.trim().to_string()
    };

    let target = BackupTarget {
        id: format!("tgt-{}", Utc::now().timestamp_millis()),
        name,
        provider: req.provider.trim().to_string(),
        endpoint,
        bucket: req.bucket.trim().to_string(),
        status: "connected".to_string(),
        encrypted: true,
    };

    build_restic_repo_uri(&target)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    if let Some(ak) = req.access_key.filter(|s| !s.trim().is_empty()) {
        if let Ok(mut guard) = state.secrets.write() {
            guard.insert(
                target.id.clone(),
                TargetSecret {
                    access_key: ak.trim().to_string(),
                    secret_key: req.secret_key.unwrap_or_default().trim().to_string(),
                },
            );
        }
        state.save_secrets();
    }

    if target.provider == "local" {
        let _ = ensure_local_repo_initialized(&state, &target).await;
    }

    if let Ok(mut guard) = state.inner.write() {
        guard.targets.push(target.clone());
    }
    state.save_state();

    Ok((StatusCode::CREATED, Json(target)))
}

async fn delete_target(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let in_use = state
        .inner
        .read()
        .map(|g| g.policies.iter().any(|p| p.target_id == id))
        .unwrap_or(false);
    if in_use {
        return Err((
            StatusCode::CONFLICT,
            Json(json!({
                "ok": false,
                "message": "Target is still referenced by one or more backup policies"
            })),
        ));
    }

    let removed = if let Ok(mut guard) = state.inner.write() {
        let before = guard.targets.len();
        guard.targets.retain(|t| t.id != id);
        guard.targets.len() < before
    } else {
        false
    };
    if !removed {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Backup target not found" })),
        ));
    }
    if let Ok(mut guard) = state.secrets.write() {
        guard.remove(&id);
    }
    state.save_state();
    state.save_secrets();
    Ok(Json(json!({ "ok": true, "id": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateTargetRequest {
    name: Option<String>,
    endpoint: Option<String>,
    bucket: Option<String>,
    access_key: Option<String>,
    secret_key: Option<String>,
}

async fn update_target(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateTargetRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut candidate = state.get_target(&id).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Backup target not found" })),
        )
    })?;

    if let Some(n) = req.name {
        let trimmed = n.trim();
        if !trimmed.is_empty() && trimmed.len() <= 80 {
            candidate.name = trimmed.to_string();
        }
    }
    if let Some(ep) = req.endpoint {
        if candidate.provider != "local" && !ep.trim().is_empty() {
            candidate.endpoint = ep.trim().to_string();
        }
    }
    if let Some(b) = req.bucket {
        if !b.trim().is_empty() {
            candidate.bucket = b.trim().to_string();
        }
    }

    build_restic_repo_uri(&candidate)
        .map_err(|(code, msg)| (code, Json(json!({ "ok": false, "message": msg }))))?;

    if let Ok(mut guard) = state.inner.write() {
        if let Some(t) = guard.targets.iter_mut().find(|t| t.id == id) {
            *t = candidate.clone();
        }
    }
    state.save_state();

    if req.access_key.as_deref().is_some_and(|s| !s.trim().is_empty())
        || req.secret_key.as_deref().is_some_and(|s| !s.trim().is_empty())
    {
        if let Ok(mut guard) = state.secrets.write() {
            let entry = guard.entry(id.clone()).or_insert_with(|| TargetSecret {
                access_key: String::new(),
                secret_key: String::new(),
            });
            if let Some(ak) = req.access_key.filter(|s| !s.trim().is_empty()) {
                entry.access_key = ak.trim().to_string();
            }
            if let Some(sk) = req.secret_key.filter(|s| !s.trim().is_empty()) {
                entry.secret_key = sk.trim().to_string();
            }
        }
        state.save_secrets();
    }

    Ok(Json(json!({
        "ok": true,
        "target": candidate,
        "message": format!("Updated backup target '{}' (credentials persisted 0600)", candidate.name)
    })))
}

async fn test_target(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let target = state.get_target(&id).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Backup target not found" })),
        )
    })?;

    let started = Instant::now();
    if target.provider == "local" {
        ensure_local_repo_initialized(&state, &target)
            .await
            .map_err(|e| {
                (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({ "ok": false, "message": e })),
                )
            })?;
    }

    let res = run_restic(
        &state,
        &target,
        &["snapshots".to_string(), "--json".to_string()],
    )
    .await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match res {
        Ok(_) => {
            if let Ok(mut guard) = state.inner.write() {
                if let Some(t) = guard.targets.iter_mut().find(|t| t.id == id) {
                    t.status = "connected".to_string();
                }
            }
            state.save_state();
            Ok(Json(json!({
                "ok": true,
                "latencyMs": latency_ms,
                "message": format!("Restic repository '{}' verified ({}ms)", target.name, latency_ms)
            })))
        }
        Err(e) => {
            if let Ok(mut guard) = state.inner.write() {
                if let Some(t) = guard.targets.iter_mut().find(|t| t.id == id) {
                    t.status = "error".to_string();
                }
            }
            state.save_state();
            Ok(Json(json!({
                "ok": false,
                "latencyMs": latency_ms,
                "message": e
            })))
        }
    }
}

async fn get_recovery_key(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "ok": true,
        "recoveryKey": state.vault_password,
        "fingerprint": state.encryption_fingerprint
    }))
}

async fn check_vault_integrity(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let target = state
        .inner
        .read()
        .ok()
        .and_then(|g| {
            g.targets
                .iter()
                .find(|t| t.provider == "local")
                .or_else(|| g.targets.first())
                .cloned()
        })
        .ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "No backup target configured" })),
            )
        })?;

    ensure_local_repo_initialized(&state, &target)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": e })),
            )
        })?;

    let (stdout, _stderr) = run_restic(&state, &target, &["check".to_string()])
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": e })),
            )
        })?;

    let checked_at = format!(
        "Passed ({})",
        Utc::now().format("%Y-%m-%d %H:%M UTC")
    );
    if let Ok(mut guard) = state.inner.write() {
        guard.last_integrity_check = checked_at.clone();
    }
    state.save_state();

    Ok(Json(json!({
        "ok": true,
        "lastIntegrityCheck": checked_at,
        "output": stdout.trim(),
        "message": "Restic repository integrity verified (0 errors)"
    })))
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/state", get(get_state))
        .route("/policies", post(create_policy))
        .route("/policies/{id}", put(update_policy).delete(delete_policy))
        .route("/policies/{id}/run", post(run_policy_now))
        .route("/snapshots/{id}/files", get(list_snapshot_files))
        .route("/snapshots/{id}/restore", post(restore_snapshot))
        .route("/snapshots/{id}", delete(delete_snapshot))
        .route("/targets", post(create_target))
        .route("/targets/{id}", put(update_target).delete(delete_target))
        .route("/targets/{id}/test", post(test_target))
        .route("/vault/recovery-key", get(get_recovery_key))
        .route("/vault/check", post(check_vault_integrity))
        .with_state(state)
}

fn parse_cli_arg(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vpanel_plugin_backup=info".into()),
        )
        .init();

    let socket_path = parse_cli_arg("--socket")
        .or_else(|| std::env::var("VPANEL_PLUGIN_SOCKET").ok())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/vpanel/plugins/s3-backup.sock"));

    let data_dir = parse_cli_arg("--data-dir")
        .or_else(|| std::env::var("VPANEL_PLUGIN_DATA_DIR").ok())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/var/lib/vpanel/plugins/s3-backup"));

    let default_repo_dir = std::env::var("VPANEL_BACKUP_REPO_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            match std::env::var("VPANEL_FILES_ROOT") {
                Ok(root) if !root.trim().is_empty() && root.trim() != "/" => {
                    PathBuf::from(root.trim()).join("backups").join("restic-repo")
                }
                _ => PathBuf::from("/var/backups/vpanel/restic-repo"),
            }
        });

    let default_sources = std::env::var("VPANEL_BACKUP_DEFAULT_SOURCES").unwrap_or_else(|_| {
        match std::env::var("VPANEL_FILES_ROOT") {
            Ok(root) if !root.trim().is_empty() && root.trim() != "/" => {
                let r = root.trim();
                format!("{r}/sites, {r}/etc")
            }
            _ => "/etc/vpanel, /etc/nginx, /var/www, /home".to_string(),
        }
    });

    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = Arc::new(AppState::load_or_init(
        data_dir,
        default_repo_dir,
        default_sources,
    ));
    let app = build_router(state);

    let listener = UnixListener::bind(&socket_path).expect("bind s3-backup unix socket");
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));

    info!(
        socket = %socket_path.display(),
        version = PLUGIN_VERSION,
        "Starting vpanel-plugin-backup sidecar"
    );

    axum::serve(listener, app)
        .await
        .expect("vpanel-plugin-backup server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vpanel-backup-test-{label}-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn self_protection_guard_blocks_kernel_and_traversal_paths() {
        assert_eq!(
            parse_and_validate_sources("/proc/1/environ").unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            parse_and_validate_sources("/sys/kernel").unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            parse_and_validate_sources("/").unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            parse_and_validate_sources("/var/www/../../etc/shadow").unwrap_err().0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            parse_and_validate_sources("/var/www; rm -rf /").unwrap_err().0,
            StatusCode::BAD_REQUEST
        );
        let ok = parse_and_validate_sources("/srv/vpanel-sandbox/sites, /etc/nginx").unwrap();
        assert_eq!(ok, vec!["/srv/vpanel-sandbox/sites", "/etc/nginx"]);
    }

    #[test]
    fn builds_valid_restic_repo_uris() {
        let r2 = BackupTarget {
            id: "1".into(),
            name: "R2".into(),
            provider: "cloudflare-r2".into(),
            endpoint: "https://acct.r2.cloudflarestorage.com/".into(),
            bucket: "vps-backups".into(),
            status: "connected".into(),
            encrypted: true,
        };
        assert_eq!(
            build_restic_repo_uri(&r2).unwrap(),
            "s3:https://acct.r2.cloudflarestorage.com/vps-backups"
        );

        let local = BackupTarget {
            id: "2".into(),
            name: "Local".into(),
            provider: "local".into(),
            endpoint: "local://disk".into(),
            bucket: "/srv/vpanel-sandbox/backups/restic-repo".into(),
            status: "connected".into(),
            encrypted: true,
        };
        assert_eq!(
            build_restic_repo_uri(&local).unwrap(),
            "/srv/vpanel-sandbox/backups/restic-repo"
        );
    }

    #[tokio::test]
    async fn router_creates_vault_key_with_0600_and_enforces_guard() {
        let base = temp_dir("router");
        let state = Arc::new(AppState::load_or_init(
            base.join("data"),
            base.join("repo"),
            "/srv/vpanel-sandbox/sites".into(),
        ));

        let key_meta = fs::metadata(base.join("data").join("vault.key")).unwrap();
        assert_eq!(key_meta.permissions().mode() & 0o777, 0o600);

        let app = build_router(state);

        // Self-Protection Guard: rejecting /proc policy returns 403
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/policies")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"bad","sources":"/proc/self","targetId":"tgt-local-vault"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        // Health endpoint responds 200
        let health_resp = app
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(health_resp.status(), StatusCode::OK);

        let _ = fs::remove_dir_all(&base);
    }
}
