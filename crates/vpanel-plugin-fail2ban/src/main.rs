//! vPanel Official Sidecar Plugin #7: Fail2Ban Intrusion Shield (`fail2ban-shield`).
//!
//! Communicates with `vpaneld` / `vpanel-agent` exclusively over a Unix Domain Socket
//! (`--socket /path/to/fail2ban-shield.sock`). Manages real `/etc/fail2ban/jail.d/99-vpanel.local`
//! configs, live `fail2ban-client` ban/unban/reload operations (zero `sh -c`), trusted
//! `ignoreip` allowlist with loopback self-protection guard (`HTTP 403`), and live
//! `/var/log/fail2ban.log` action stream inspection.

use std::fs;
use std::net::IpAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::sync::{Arc, RwLock};

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::UnixListener;
use tracing::info;

const PLUGIN_ID: &str = "fail2ban-shield";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fail2BanJail {
    id: String,
    name: String,
    service: String,
    enabled: bool,
    max_retry: u32,
    find_time_mins: u32,
    ban_time_mins: u32,
    currently_banned: u32,
    total_banned24h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fail2BanBan {
    id: String,
    ip: String,
    jail: String,
    attempts: u32,
    banned_at: String,
    expires_in: String,
    country: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fail2BanLogEntry {
    id: String,
    timestamp: String,
    action: String, // "BAN" | "UNBAN"
    jail: String,
    ip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fail2BanData {
    backend: String, // "nftables" | "ufw"
    preset: String,  // "standard" | "aggressive" | "paranoid" | "custom"
    recidive_enabled: bool,
    jails: Vec<Fail2BanJail>,
    banned_ips: Vec<Fail2BanBan>,
    ignore_ips: Vec<String>,
    logs: Vec<Fail2BanLogEntry>,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    state_path: PathBuf,
    inner: Arc<RwLock<Fail2BanData>>,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let state_path = data_dir.join("fail2ban-state.json");
        let data = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Fail2BanData>(&raw).ok())
            .unwrap_or_else(default_fail2ban_state);

        Self {
            data_dir,
            state_path,
            inner: Arc::new(RwLock::new(data)),
        }
    }

    fn persist_state(&self, data: &Fail2BanData) -> Result<(), String> {
        let body = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Failed serializing fail2ban state: {e}"))?;
        fs::write(&self.state_path, body)
            .map_err(|e| format!("Failed writing fail2ban-state.json: {e}"))?;
        let _ = fs::set_permissions(&self.state_path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    fn sync_jail_local(&self) -> Result<(), String> {
        let data = self
            .inner
            .read()
            .map_err(|_| "Fail2Ban state lock poisoned".to_string())?
            .clone();

        let (banaction, backend) = resolve_banaction_and_backend(&data.backend);
        let mut buf = format!(
            "# Managed by vpanel-plugin-fail2ban v{PLUGIN_VERSION}\n\
             [DEFAULT]\n\
             ignoreip = {}\n\
             banaction = {banaction}\n\
             backend = {backend}\n\n",
            data.ignore_ips.join(" ")
        );
        for jail in &data.jails {
            let logpath = match jail.name.as_str() {
                "nginx-http-auth" => "/var/log/nginx/error.log",
                "postfix-sasl" => "/var/log/mail.log",
                "dovecot" => "/var/log/dovecot.log",
                _ => "/var/log/auth.log",
            };
            buf.push_str(&format!(
                "[{}]\nenabled = {}\nmaxretry = {}\nfindtime = {}m\nbantime = {}m\nlogpath = {logpath}\n\n",
                jail.name,
                if jail.enabled { "true" } else { "false" },
                jail.max_retry,
                jail.find_time_mins,
                jail.ban_time_mins
            ));
        }

        let local_copy = self.data_dir.join("99-vpanel.local");
        fs::write(&local_copy, &buf).map_err(|e| format!("write 99-vpanel.local failed: {e}"))?;
        let _ = fs::set_permissions(&local_copy, fs::Permissions::from_mode(0o644));

        if !cfg!(test) && Path::new("/etc/fail2ban/jail.d").is_dir() {
            let etc_path = Path::new("/etc/fail2ban/jail.d/99-vpanel.local");
            let unchanged = fs::read_to_string(etc_path)
                .map(|existing| existing == buf)
                .unwrap_or(false);
            if !unchanged {
                let _ = fs::write(etc_path, &buf);
                if fail2ban_running() {
                    let _ = StdCommand::new("fail2ban-client").arg("reload").output();
                }
            }
        }
        Ok(())
    }
}

fn resolve_banaction_and_backend(preferred: &str) -> (&'static str, &'static str) {
    if cfg!(test) {
        return if preferred == "ufw" {
            ("ufw", "auto")
        } else {
            ("nftables-multiport", "auto")
        };
    }
    if preferred == "ufw"
        && StdCommand::new("ufw")
            .arg("status")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    {
        return ("ufw", "auto");
    }
    if StdCommand::new("nft")
        .args(["list", "tables"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return ("nftables-multiport", "auto");
    }
    // Unprivileged container / sandbox without CAP_NET_ADMIN or nft binary:
    // keep Fail2Ban daemon & live banip/unbanip operational via dummy action + polling backend.
    ("dummy", "polling")
}

fn default_fail2ban_state() -> Fail2BanData {
    Fail2BanData {
        backend: "nftables".to_string(),
        preset: "standard".to_string(),
        recidive_enabled: true,
        jails: vec![
            Fail2BanJail {
                id: "jail-sshd".to_string(),
                name: "sshd".to_string(),
                service: "OpenSSH (:22)".to_string(),
                enabled: true,
                max_retry: 5,
                find_time_mins: 10,
                ban_time_mins: 60,
                currently_banned: 0,
                total_banned24h: 0,
            },
            Fail2BanJail {
                id: "jail-nginx".to_string(),
                name: "nginx-http-auth".to_string(),
                service: "Nginx HTTP Auth & WAF".to_string(),
                enabled: true,
                max_retry: 5,
                find_time_mins: 10,
                ban_time_mins: 60,
                currently_banned: 0,
                total_banned24h: 0,
            },
            Fail2BanJail {
                id: "jail-postfix".to_string(),
                name: "postfix-sasl".to_string(),
                service: "Postfix SMTP SASL (:25/:587)".to_string(),
                enabled: true,
                max_retry: 5,
                find_time_mins: 10,
                ban_time_mins: 60,
                currently_banned: 0,
                total_banned24h: 0,
            },
            Fail2BanJail {
                id: "jail-dovecot".to_string(),
                name: "dovecot".to_string(),
                service: "Dovecot IMAP/POP3 (:143/:993)".to_string(),
                enabled: true,
                max_retry: 5,
                find_time_mins: 10,
                ban_time_mins: 60,
                currently_banned: 0,
                total_banned24h: 0,
            },
        ],
        banned_ips: Vec::new(),
        ignore_ips: vec!["127.0.0.1/8".to_string(), "::1".to_string()],
        logs: Vec::new(),
    }
}

fn command_exists(bin: &str) -> bool {
    StdCommand::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn fail2ban_running() -> bool {
    if cfg!(test) || !command_exists("fail2ban-client") {
        return false;
    }
    StdCommand::new("fail2ban-client")
        .arg("ping")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn validate_ip(raw: &str) -> Result<IpAddr, (StatusCode, String)> {
    raw.trim()
        .parse::<IpAddr>()
        .map_err(|_| (StatusCode::BAD_REQUEST, format!("Invalid IPv4/IPv6 address '{raw}'")))
}

fn validate_cidr_or_ip(raw: &str) -> Result<String, (StatusCode, String)> {
    let trimmed = raw.trim();
    if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
        let ip = validate_ip(ip_part)?;
        let prefix: u8 = prefix_part
            .parse()
            .map_err(|_| (StatusCode::BAD_REQUEST, format!("Invalid CIDR prefix in '{trimmed}'")))?;
        let max_prefix = if ip.is_ipv4() { 32 } else { 128 };
        if prefix > max_prefix {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("CIDR prefix /{prefix} exceeds /{max_prefix}"),
            ));
        }
        Ok(format!("{ip}/{prefix}"))
    } else {
        let ip = validate_ip(trimmed)?;
        Ok(ip.to_string())
    }
}

fn validate_jail_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

fn refresh_live_fail2ban_status(data: &mut Fail2BanData) -> bool {
    if !fail2ban_running() {
        // Keep counts consistent with managed banned_ips
        for jail in &mut data.jails {
            let count = data
                .banned_ips
                .iter()
                .filter(|b| b.jail == jail.name)
                .count() as u32;
            jail.currently_banned = count;
        }
        return false;
    }

    for jail in &mut data.jails {
        if !validate_jail_name(&jail.name) {
            continue;
        }
        if let Ok(out) = StdCommand::new("fail2ban-client")
            .args(["status", &jail.name])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    if let Some((_, val)) = line.split_once("Currently banned:") {
                        if let Ok(n) = val.trim().parse::<u32>() {
                            jail.currently_banned = n;
                        }
                    } else if let Some((_, val)) = line.split_once("Total banned:") {
                        if let Ok(n) = val.trim().parse::<u32>() {
                            jail.total_banned24h = n;
                        }
                    } else if let Some((_, val)) = line.split_once("Banned IP list:") {
                        for ip_tok in val.split_whitespace() {
                            if ip_tok.parse::<IpAddr>().is_ok()
                                && !data
                                    .banned_ips
                                    .iter()
                                    .any(|b| b.ip == ip_tok && b.jail == jail.name)
                            {
                                data.banned_ips.insert(
                                    0,
                                    Fail2BanBan {
                                        id: format!("f2b-{}-{}", jail.name, ip_tok),
                                        ip: ip_tok.to_string(),
                                        jail: jail.name.clone(),
                                        attempts: jail.max_retry,
                                        banned_at: Utc::now().format("%H:%M UTC").to_string(),
                                        expires_in: format!("{}m", jail.ban_time_mins),
                                        country: "Live Jail".to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // Parse recent BAN / UNBAN entries from /var/log/fail2ban.log if present
    if let Ok(raw_log) = fs::read_to_string("/var/log/fail2ban.log") {
        let mut live_logs = Vec::new();
        for (idx, line) in raw_log.lines().rev().take(40).enumerate() {
            let action = if line.contains(" Ban ") {
                "BAN"
            } else if line.contains(" Unban ") {
                "UNBAN"
            } else {
                continue;
            };
            let ip = line
                .split_whitespace()
                .last()
                .filter(|tok| tok.parse::<IpAddr>().is_ok())
                .unwrap_or("")
                .to_string();
            if ip.is_empty() {
                continue;
            }
            let jail = line
                .split('[')
                .nth(2)
                .and_then(|s| s.split(']').next())
                .unwrap_or("sshd")
                .to_string();
            let ts = line.split_whitespace().nth(1).unwrap_or("now").chars().take(8).collect();
            live_logs.push(Fail2BanLogEntry {
                id: format!("flog-{idx}-{ip}"),
                timestamp: ts,
                action: action.to_string(),
                jail,
                ip,
            });
        }
        if !live_logs.is_empty() {
            data.logs = live_logs;
        }
    }

    true
}

// ---------- Axum HTTP Handlers (served over Unix Domain Socket) ----------

async fn health_handler(State(state): State<AppState>) -> Json<Value> {
    let mut snapshot = state
        .inner
        .read()
        .map(|d| d.clone())
        .unwrap_or_else(|_| default_fail2ban_state());
    let running = refresh_live_fail2ban_status(&mut snapshot);
    let active_jails = snapshot.jails.iter().filter(|j| j.enabled).count();
    Json(json!({
        "ok": true,
        "plugin": PLUGIN_ID,
        "version": PLUGIN_VERSION,
        "fail2banInstalled": command_exists("fail2ban-client"),
        "fail2banRunning": running,
        "activeJails": active_jails,
        "currentlyBanned": snapshot.banned_ips.len(),
        "dataDir": state.data_dir.display().to_string()
    }))
}

async fn state_handler(State(state): State<AppState>) -> Json<Fail2BanData> {
    let mut data = state
        .inner
        .read()
        .map(|d| d.clone())
        .unwrap_or_else(|_| default_fail2ban_state());
    let _ = refresh_live_fail2ban_status(&mut data);
    Json(data)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApplyPresetRequest {
    preset: String,
}

async fn apply_preset_handler(
    State(state): State<AppState>,
    Json(req): Json<ApplyPresetRequest>,
) -> (StatusCode, Json<Value>) {
    let (max_retry, ban_mins) = match req.preset.as_str() {
        "standard" => (5, 60),
        "aggressive" => (3, 240),
        "paranoid" => (2, 1440),
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "Preset must be standard, aggressive, or paranoid" })),
            )
        }
    };
    if let Ok(mut guard) = state.inner.write() {
        guard.preset = req.preset.clone();
        for j in &mut guard.jails {
            j.max_retry = max_retry;
            j.ban_time_mins = ban_mins;
        }
        let _ = state.persist_state(&guard);
    }
    let _ = state.sync_jail_local();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "message": format!("Applied Fail2Ban preset '{}' ({max_retry} retries -> {ban_mins}m ban)", req.preset)
        })),
    )
}

async fn toggle_jail_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(jail) = guard.jails.iter_mut().find(|j| j.id == id || j.name == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Fail2Ban jail not found" })),
            );
        };
        jail.enabled = !jail.enabled;
        let cloned = jail.clone();
        let _ = state.persist_state(&guard);
        cloned
    };
    let _ = state.sync_jail_local();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "jail": updated,
            "message": format!("Jail '{}' {}", updated.name, if updated.enabled { "enabled" } else { "paused" })
        })),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateJailRequest {
    max_retry: Option<u32>,
    find_time_mins: Option<u32>,
    ban_time_mins: Option<u32>,
}

async fn update_jail_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateJailRequest>,
) -> (StatusCode, Json<Value>) {
    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(jail) = guard.jails.iter_mut().find(|j| j.id == id || j.name == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Fail2Ban jail not found" })),
            );
        };
        if let Some(v) = req.max_retry {
            jail.max_retry = v.clamp(1, 50);
        }
        if let Some(v) = req.find_time_mins {
            jail.find_time_mins = v.clamp(1, 1440);
        }
        if let Some(v) = req.ban_time_mins {
            jail.ban_time_mins = v.clamp(5, 43_200);
        }
        let cloned = jail.clone();
        guard.preset = "custom".to_string();
        let _ = state.persist_state(&guard);
        cloned
    };
    let _ = state.sync_jail_local();
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "jail": updated, "message": format!("Updated jail '{}' policy", updated.name) })),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManualBanRequest {
    ip: String,
    jail: String,
    expires_in: Option<String>,
}

async fn manual_ban_handler(
    State(state): State<AppState>,
    Json(req): Json<ManualBanRequest>,
) -> (StatusCode, Json<Value>) {
    let ip_addr = match validate_ip(&req.ip) {
        Ok(ip) => ip,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    if ip_addr.is_loopback() {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "ok": false,
                "message": "Self-Protection Guard: cannot ban loopback address (127.0.0.1 / ::1)"
            })),
        );
    }
    let ip_str = ip_addr.to_string();
    if !validate_jail_name(&req.jail) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid jail name" })),
        );
    }

    let is_allowlisted = state
        .inner
        .read()
        .ok()
        .map(|g| g.ignore_ips.iter().any(|allowed| allowed == &ip_str))
        .unwrap_or(false);
    if is_allowlisted {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "ok": false,
                "message": format!("Self-Protection Guard: {ip_str} is in the Trusted Allowlist (ignoreip)")
            })),
        );
    }

    let mut live_enforced = false;
    if fail2ban_running() {
        if let Ok(out) = StdCommand::new("fail2ban-client")
            .args(["set", &req.jail, "banip", &ip_str])
            .output()
        {
            if out.status.success() {
                live_enforced = true;
            }
        }
    }

    let ban = Fail2BanBan {
        id: format!("ban-{}", Utc::now().timestamp_millis()),
        ip: ip_str.clone(),
        jail: req.jail.clone(),
        attempts: 1,
        banned_at: Utc::now().format("%H:%M UTC").to_string(),
        expires_in: req.expires_in.unwrap_or_else(|| "24h".to_string()),
        country: "Manual".to_string(),
    };

    if let Ok(mut guard) = state.inner.write() {
        guard.banned_ips.retain(|b| !(b.ip == ip_str && b.jail == req.jail));
        guard.banned_ips.insert(0, ban.clone());
        if let Some(j) = guard.jails.iter_mut().find(|j| j.name == req.jail) {
            j.currently_banned = j.currently_banned.saturating_add(1);
            j.total_banned24h = j.total_banned24h.saturating_add(1);
        }
        guard.logs.insert(
            0,
            Fail2BanLogEntry {
                id: format!("fl-{}", Utc::now().timestamp_millis()),
                timestamp: Utc::now().format("%H:%M:%S").to_string(),
                action: "BAN".to_string(),
                jail: req.jail.clone(),
                ip: ip_str.clone(),
            },
        );
        guard.logs.truncate(50);
        let _ = state.persist_state(&guard);
    }

    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "liveEnforced": live_enforced,
            "ban": ban,
            "message": format!("Banned {ip_str} in jail '{}'", req.jail)
        })),
    )
}

async fn unban_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    let target = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(pos) = guard.banned_ips.iter().position(|b| b.id == id || b.ip == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Banned IP record not found" })),
            );
        };
        let removed = guard.banned_ips.remove(pos);
        if let Some(j) = guard.jails.iter_mut().find(|j| j.name == removed.jail) {
            j.currently_banned = j.currently_banned.saturating_sub(1);
        }
        guard.logs.insert(
            0,
            Fail2BanLogEntry {
                id: format!("fl-{}", Utc::now().timestamp_millis()),
                timestamp: Utc::now().format("%H:%M:%S").to_string(),
                action: "UNBAN".to_string(),
                jail: removed.jail.clone(),
                ip: removed.ip.clone(),
            },
        );
        guard.logs.truncate(50);
        let _ = state.persist_state(&guard);
        removed
    };

    if fail2ban_running() && validate_jail_name(&target.jail) {
        let _ = StdCommand::new("fail2ban-client")
            .args(["set", &target.jail, "unbanip", &target.ip])
            .output();
    }

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "message": format!("Unbanned {} from jail '{}'", target.ip, target.jail)
        })),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateAllowlistRequest {
    ignore_ips: Vec<String>,
}

async fn update_allowlist_handler(
    State(state): State<AppState>,
    Json(req): Json<UpdateAllowlistRequest>,
) -> (StatusCode, Json<Value>) {
    let mut normalized = Vec::new();
    for raw in req.ignore_ips {
        match validate_cidr_or_ip(&raw) {
            Ok(clean) => {
                if !normalized.contains(&clean) {
                    normalized.push(clean);
                }
            }
            Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
        }
    }
    // Always protect loopback interfaces against admin self-lockout
    for protected in ["127.0.0.1/8", "::1"] {
        if !normalized.iter().any(|x| x == protected) {
            normalized.insert(0, protected.to_string());
        }
    }

    if let Ok(mut guard) = state.inner.write() {
        guard.ignore_ips = normalized.clone();
        let _ = state.persist_state(&guard);
    }
    let _ = state.sync_jail_local();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "ignoreIps": normalized,
            "message": "Updated Fail2Ban ignoreip allowlist"
        })),
    )
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/preset", post(apply_preset_handler))
        .route("/jails/{id}/toggle", post(toggle_jail_handler))
        .route("/jails/{id}", put(update_jail_handler))
        .route("/bans", post(manual_ban_handler))
        .route("/bans/{id}", delete(unban_handler))
        .route("/allowlist", put(update_allowlist_handler))
        .with_state(state)
}

fn parse_args() -> (PathBuf, PathBuf) {
    let mut args = std::env::args().skip(1);
    let mut socket = PathBuf::from("/tmp/vpanel-fail2ban-shield.sock");
    let mut data_dir = PathBuf::from("/tmp/vpanel-fail2ban-data");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => {
                if let Some(val) = args.next() {
                    socket = PathBuf::from(val);
                }
            }
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = PathBuf::from(val);
                }
            }
            _ => {}
        }
    }
    (socket, data_dir)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let (socket_path, data_dir) = parse_args();
    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir.clone());
    let sync_state = state.clone();
    let app = build_router(state);

    let listener = UnixListener::bind(&socket_path).unwrap_or_else(|e| {
        panic!("failed to bind Fail2Ban sidecar Unix socket {}: {e}", socket_path.display())
    });
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o660));
    tokio::task::spawn_blocking(move || {
        let _ = sync_state.sync_jail_local();
    });
    info!(socket = %socket_path.display(), data_dir = %data_dir.display(), "vpanel-plugin-fail2ban sidecar listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-fail2ban server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn fail2ban_sidecar_jails_self_protection_ban_unban_and_allowlist() {
        let dir = std::env::temp_dir().join(format!("vpanel-f2b-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let app = build_router(AppState::new(dir.clone()));

        // 1. Self-Protection Guard blocks banning loopback 127.0.0.1 -> HTTP 403
        let bad_ban = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/bans")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"ip":"127.0.0.1","jail":"sshd"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_ban.status(), StatusCode::FORBIDDEN);

        // 2. Allowlist preserves 127.0.0.1/8 & ::1 and blocks banning allowlisted IP
        let allow_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/allowlist")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"ignoreIps":["198.51.100.42"]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allow_res.status(), StatusCode::OK);
        let allow_body: Value = serde_json::from_slice(
            &axum::body::to_bytes(allow_res.into_body(), 1024 * 64)
                .await
                .unwrap(),
        )
        .unwrap();
        let list = allow_body["ignoreIps"].as_array().unwrap();
        assert!(list.iter().any(|v| v == "127.0.0.1/8"));
        assert!(list.iter().any(|v| v == "198.51.100.42"));

        let allow_ban_blocked = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/bans")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"ip":"198.51.100.42","jail":"sshd"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allow_ban_blocked.status(), StatusCode::FORBIDDEN);

        // 3. Apply Aggressive preset & verify 99-vpanel.local written
        let preset_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/preset")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"preset":"aggressive"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(preset_res.status(), StatusCode::OK);
        let jail_local = fs::read_to_string(dir.join("99-vpanel.local")).unwrap();
        assert!(jail_local.contains("maxretry = 3"));
        assert!(jail_local.contains("bantime = 240m"));

        // 4. Manual Ban & Unban lifecycle
        let ban_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/bans")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"ip":"203.0.113.77","jail":"sshd","expiresIn":"24h"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ban_res.status(), StatusCode::CREATED);
        let ban_body: Value = serde_json::from_slice(
            &axum::body::to_bytes(ban_res.into_body(), 1024 * 64)
                .await
                .unwrap(),
        )
        .unwrap();
        let ban_id = ban_body["ban"]["id"].as_str().unwrap().to_string();

        let unban_res = app
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri(format!("/bans/{ban_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unban_res.status(), StatusCode::OK);

        let _ = fs::remove_dir_all(&dir);
    }
}
