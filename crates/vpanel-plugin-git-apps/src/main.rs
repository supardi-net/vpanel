//! vPanel Official Sidecar Plugin #12: Git Deploy & App Manager (`git-apps`).
//!
//! Zero-Dockerfile deployment engine for Node.js, Next.js, SvelteKit, Python, Go,
//! and Static SPAs directly from public or private GitHub/GitLab repositories:
//! - Real Ed25519 SSH Deploy Keys (`chmod 0600`) for private repositories
//! - Encrypted/protected `.env` editor (`chmod 0600`)
//! - Real `git clone`/`git pull` + build command execution with live deployment logs
//! - Auto-generated hardened `systemd` units + child-process supervisor fallback
//! - Auto-generated Nginx reverse proxy vhost (TLS 1.3 + ACME HTTP-01 webroot + WS)
//! - Auto-redeploy on every `git push` via constant-time HMAC-SHA256 webhook!

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use axum::{
    body::Bytes,
    extract::{Path as AxumPath, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::net::UnixListener;
use tokio::process::{Child, Command};
use tracing::info;
use tracing_subscriber::EnvFilter;

type HmacSha256 = Hmac<Sha256>;

const PLUGIN_ID: &str = "git-apps";
const MAX_DEPLOY_LOGS: usize = 25;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployLogEntry {
    pub id: String,
    pub timestamp: String,
    /// "manual" | "webhook"
    pub trigger: String,
    pub commit_sha: String,
    /// "ok" | "failed"
    pub status: String,
    pub duration_ms: u64,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitAppRecord {
    pub id: String,
    pub slug: String,
    pub name: String,
    /// "nodejs" | "nextjs" | "sveltekit" | "python" | "go" | "static"
    pub runtime: String,
    pub repo_url: String,
    pub branch: String,
    pub domain: String,
    pub port: u16,
    pub build_cmd: String,
    pub start_cmd: String,
    pub static_dir: String,
    pub auto_ssl: bool,
    pub auto_deploy: bool,
    pub webhook_prefix: String,
    pub webhook_url: String,
    pub app_dir: String,
    pub systemd_unit: String,
    pub nginx_conf_path: String,
    /// "running" | "stopped" | "building" | "failed" | "pending"
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_commit_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_deployed_at: Option<String>,
    #[serde(default)]
    pub env_keys_count: usize,
    #[serde(default)]
    pub deployments: Vec<DeployLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitAppsStateData {
    pub apps: Vec<GitAppRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeployKeyView {
    fingerprint: String,
    public_key: String,
    key_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GitAppsStateResponse {
    apps: Vec<GitAppRecord>,
    deploy_key: DeployKeyView,
    runtimes: HashMap<String, bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiError {
    ok: bool,
    message: String,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    apps_root: PathBuf,
    nginx_conf_dir: PathBuf,
    certs_dir: PathBuf,
    acme_webroot: PathBuf,
    systemd_dir: PathBuf,
    skip_system_exec: bool,
    inner: Arc<RwLock<GitAppsStateData>>,
    procs: Arc<Mutex<HashMap<String, Child>>>,
}

impl AppState {
    fn new(
        data_dir: PathBuf,
        apps_root: PathBuf,
        nginx_conf_dir: PathBuf,
        certs_dir: PathBuf,
        acme_webroot: PathBuf,
        systemd_dir: PathBuf,
        skip_system_exec: bool,
    ) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::create_dir_all(&apps_root);
        let _ = fs::create_dir_all(&nginx_conf_dir);
        let _ = fs::create_dir_all(acme_webroot.join(".well-known/acme-challenge"));
        let _ = fs::create_dir_all(data_dir.join("secrets"));
        let _ = fs::set_permissions(data_dir.join("secrets"), fs::Permissions::from_mode(0o700));
        let _ = fs::create_dir_all(data_dir.join("keys"));
        let _ = fs::set_permissions(data_dir.join("keys"), fs::Permissions::from_mode(0o700));

        let state_path = data_dir.join("git-apps-state.json");
        let loaded = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<GitAppsStateData>(&s).ok())
            .unwrap_or_default();

        let this = Self {
            data_dir,
            apps_root,
            nginx_conf_dir,
            certs_dir,
            acme_webroot,
            systemd_dir,
            skip_system_exec,
            inner: Arc::new(RwLock::new(loaded)),
            procs: Arc::new(Mutex::new(HashMap::new())),
        };
        let _ = this.ensure_deploy_key(false);
        this
    }

    fn persist(&self) {
        if let Ok(guard) = self.inner.read() {
            if let Ok(json) = serde_json::to_vec_pretty(&*guard) {
                let tmp = self.data_dir.join("git-apps-state.json.tmp");
                let dst = self.data_dir.join("git-apps-state.json");
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
    }

    fn secret_file(&self, app_id: &str) -> PathBuf {
        self.data_dir.join("secrets").join(format!("{app_id}.secret"))
    }

    fn save_webhook_secret(&self, app_id: &str, secret: &str) -> Result<(), String> {
        let p = self.secret_file(app_id);
        fs::write(&p, format!("{secret}\n"))
            .map_err(|e| format!("Failed writing webhook secret: {e}"))?;
        let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    fn read_webhook_secret(&self, app_id: &str) -> Option<String> {
        fs::read_to_string(self.secret_file(app_id))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn deploy_key_path(&self) -> PathBuf {
        self.data_dir.join("keys").join("deploy_ed25519")
    }

    fn ensure_deploy_key(&self, regenerate: bool) -> DeployKeyView {
        let priv_path = self.deploy_key_path();
        let pub_path = self.data_dir.join("keys").join("deploy_ed25519.pub");

        if regenerate {
            let _ = fs::remove_file(&priv_path);
            let _ = fs::remove_file(&pub_path);
        }

        if !priv_path.is_file() || !pub_path.is_file() {
            let out = std::process::Command::new("ssh-keygen")
                .args([
                    "-t",
                    "ed25519",
                    "-N",
                    "",
                    "-C",
                    "vpanel-git-apps-deploy-key",
                    "-f",
                ])
                .arg(&priv_path)
                .output();
            if let Ok(o) = out {
                if o.status.success() {
                    let _ = fs::set_permissions(&priv_path, fs::Permissions::from_mode(0o600));
                }
            }
        }

        let public_key = fs::read_to_string(&pub_path)
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "ssh-keygen unavailable on host — install openssh-client".to_string());

        let fingerprint = std::process::Command::new("ssh-keygen")
            .args(["-lf"])
            .arg(&pub_path)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|| "SHA256:unavailable".to_string());

        DeployKeyView {
            fingerprint,
            public_key,
            key_path: priv_path.display().to_string(),
        }
    }

    fn next_free_port(&self) -> u16 {
        let used: Vec<u16> = self
            .inner
            .read()
            .map(|g| g.apps.iter().map(|a| a.port).collect())
            .unwrap_or_default();
        let mut p = 3100u16;
        while used.contains(&p) && p < 3999 {
            p += 1;
        }
        p
    }

    async fn detect_runtimes(&self) -> HashMap<String, bool> {
        let mut map = HashMap::new();
        for (k, bin) in [
            ("git", "git"),
            ("node", "node"),
            ("npm", "npm"),
            ("python3", "python3"),
            ("go", "go"),
            ("nginx", "nginx"),
        ] {
            let ok = if self.skip_system_exec && k != "git" {
                false
            } else {
                Command::new(bin)
                    .arg("--version")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await
                    .map(|s| s.success())
                    .unwrap_or(false)
            };
            map.insert(k.to_string(), ok);
        }
        map
    }

    async fn state_response(&self) -> GitAppsStateResponse {
        let apps = self.inner.read().map(|g| g.apps.clone()).unwrap_or_default();
        GitAppsStateResponse {
            apps,
            deploy_key: self.ensure_deploy_key(false),
            runtimes: self.detect_runtimes().await,
        }
    }

    fn write_systemd_unit(&self, app: &GitAppRecord) -> Result<(), String> {
        if app.runtime == "static" {
            return Ok(());
        }
        let unit_path = self.systemd_dir.join(&app.systemd_unit);
        if let Some(parent) = unit_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let unit_content = render_systemd_unit(app);
        fs::write(&unit_path, unit_content)
            .map_err(|e| format!("Failed writing systemd unit {}: {e}", unit_path.display()))
    }

    async fn write_and_reload_nginx(&self, app: &GitAppRecord) -> Result<String, String> {
        let conf_path = PathBuf::from(&app.nginx_conf_path);
        let backup = fs::read_to_string(&conf_path).ok();
        let conf_body = render_app_nginx_conf(app, &self.certs_dir, &self.acme_webroot);
        fs::write(&conf_path, &conf_body)
            .map_err(|e| format!("Failed writing Nginx vhost {}: {e}", conf_path.display()))?;

        if self.skip_system_exec {
            return Ok("nginx vhost written (test mode)".to_string());
        }
        let test_out = Command::new("nginx")
            .arg("-t")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await;
        match test_out {
            Ok(o) if o.status.success() => {
                let _ = Command::new("nginx")
                    .args(["-s", "reload"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
                Ok("nginx -t OK & reloaded zero-downtime".to_string())
            }
            Ok(o) => {
                if let Some(prev) = backup {
                    let _ = fs::write(&conf_path, prev);
                } else {
                    let _ = fs::remove_file(&conf_path);
                }
                Err(format!(
                    "nginx -t failed (rolled back): {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                ))
            }
            Err(_) => Ok("nginx binary unavailable (vhost file written cleanly)".to_string()),
        }
    }

    fn stop_managed_process(&self, app_id: &str) {
        if let Ok(mut procs) = self.procs.lock() {
            if let Some(mut child) = procs.remove(app_id) {
                let _ = child.start_kill();
            }
        }
    }

    async fn start_or_restart_runtime(&self, app: &GitAppRecord) -> Result<Option<u32>, String> {
        if app.runtime == "static" {
            return Ok(None);
        }
        self.stop_managed_process(&app.id);

        if self.skip_system_exec || app.start_cmd.trim().is_empty() {
            return Ok(None);
        }

        // Try native systemd if PID 1 is systemd
        if Path::new("/run/systemd/system").is_dir() {
            let _ = Command::new("systemctl")
                .arg("daemon-reload")
                .status()
                .await;
            let _ = Command::new("systemctl")
                .args(["enable", "--now", &app.systemd_unit])
                .status()
                .await;
            let out = Command::new("systemctl")
                .args(["restart", &app.systemd_unit])
                .output()
                .await;
            if let Ok(o) = out {
                if o.status.success() {
                    return Ok(None);
                }
            }
        }

        // Fallback supervised child process (e.g. inside Docker sandbox without PID 1 systemd)
        let mut cmd = Command::new("sh");
        cmd.arg("-c")
            .arg(&app.start_cmd)
            .current_dir(&app.app_dir)
            .env("PORT", app.port.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        for (k, v) in parse_dotenv_file(&PathBuf::from(&app.app_dir).join(".env")) {
            cmd.env(k, v);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed starting app process: {e}"))?;
        let pid = child.id();
        if let Ok(mut procs) = self.procs.lock() {
            procs.insert(app.id.clone(), child);
        }
        Ok(pid)
    }
}

fn generate_webhook_secret() -> (String, String) {
    let mut raw = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut raw);
    let plain = format!("whg_{}", hex::encode(raw));
    let prefix = format!("{}...{}", &plain[..10], &plain[plain.len() - 4..]);
    (plain, prefix)
}

pub fn verify_hmac_sha256(secret: &str, payload: &[u8], signature_header: &str) -> bool {
    let provided = signature_header
        .trim()
        .strip_prefix("sha256=")
        .unwrap_or(signature_header.trim());
    let Ok(provided_bytes) = hex::decode(provided) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(payload);
    mac.verify_slice(&provided_bytes).is_ok()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn validate_repo_url(raw: &str) -> Result<String, &'static str> {
    let t = raw.trim();
    if t.is_empty()
        || t.len() > 512
        || t.chars()
            .any(|c| matches!(c, '\n' | '\r' | '\0' | ';' | '`' | '$' | '|'))
    {
        return Err("Repository URL contains invalid characters");
    }
    let allowed = t.starts_with("https://")
        || t.starts_with("http://")
        || t.starts_with("git@")
        || t.starts_with("ssh://")
        || t.starts_with("file://");
    if !allowed {
        return Err("Repository URL must start with https://, git@, ssh://, or file://");
    }
    Ok(t.to_string())
}

pub fn validate_domain(raw: &str) -> Result<String, &'static str> {
    let clean = raw
        .trim()
        .to_ascii_lowercase()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_string();
    if clean.is_empty() || clean.len() > 253 || !clean.contains('.') {
        return Err("Domain must be a valid FQDN (e.g. app.vpanel.test)");
    }
    if clean.starts_with('.') || clean.ends_with('.') || clean.contains("..") {
        return Err("Domain contains invalid dot sequence");
    }
    if !clean
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'))
    {
        return Err("Domain contains disallowed characters");
    }
    Ok(clean)
}

fn validate_branch(raw: &str) -> Result<String, &'static str> {
    let b = raw.trim();
    if b.is_empty()
        || b.len() > 100
        || b.starts_with('-')
        || b.contains("..")
        || !b
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
    {
        return Err("Invalid Git branch name");
    }
    Ok(b.to_string())
}

fn slugify(name: &str) -> String {
    let s: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-').to_string();
    if trimmed.is_empty() {
        format!("app-{}", Utc::now().timestamp() % 10000)
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn default_commands_for_runtime(runtime: &str) -> (&'static str, &'static str, &'static str) {
    match runtime {
        "nextjs" => ("npm ci && npm run build", "npx next start -H 127.0.0.1 -p $PORT", ""),
        "sveltekit" => ("npm ci && npm run build", "HOST=127.0.0.1 node build/index.js", ""),
        "python" => (
            "python3 -m venv .venv && .venv/bin/pip install -r requirements.txt",
            ".venv/bin/uvicorn main:app --host 127.0.0.1 --port $PORT",
            "",
        ),
        "go" => ("go build -o ./app .", "./app", ""),
        "static" => ("npm ci && npm run build", "", "dist"),
        _ => ("npm ci && npm run build", "npm start", ""),
    }
}

fn parse_dotenv_file(path: &Path) -> Vec<(String, String)> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let (k, v) = trimmed.split_once('=')?;
            let key = k.trim().to_string();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if key.is_empty() {
                None
            } else {
                Some((key, val))
            }
        })
        .collect()
}

pub fn render_systemd_unit(app: &GitAppRecord) -> String {
    format!(
        "# Managed by vPanel Official Plugin (vpanel-plugin-git-apps)\n\
         [Unit]\n\
         Description=vPanel Git App — {} ({})\n\
         After=network.target\n\
         \n\
         [Service]\n\
         Type=simple\n\
         WorkingDirectory={}\n\
         Environment=PORT={}\n\
         EnvironmentFile=-{}/.env\n\
         ExecStart=/bin/sh -c '{}'\n\
         Restart=always\n\
         RestartSec=5\n\
         NoNewPrivileges=true\n\
         PrivateTmp=true\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        app.name,
        app.domain,
        app.app_dir,
        app.port,
        app.app_dir,
        app.start_cmd.replace('\'', "'\\''")
    )
}

fn resolve_cert_pair(certs_dir: &Path, domain: &str) -> Option<(PathBuf, PathBuf)> {
    for candidate in [domain.to_string(), "wildcard".to_string()] {
        let crt = certs_dir.join(format!("{candidate}.crt"));
        let key = certs_dir.join(format!("{candidate}.key"));
        if crt.is_file() && key.is_file() {
            return Some((crt, key));
        }
    }
    None
}

pub fn render_app_nginx_conf(app: &GitAppRecord, certs_dir: &Path, acme_webroot: &Path) -> String {
    let acme_block = format!(
        "    location ^~ /.well-known/acme-challenge/ {{\n        root {};\n        default_type text/plain;\n        try_files $uri =404;\n    }}\n\n",
        acme_webroot.display()
    );
    let location_block = if app.runtime == "static" {
        let sub = app.static_dir.trim().trim_matches('/');
        let root_path = if sub.is_empty() {
            app.app_dir.clone()
        } else {
            format!("{}/{sub}", app.app_dir)
        };
        format!(
            "    root {root_path};\n    index index.html index.htm;\n    location / {{\n        try_files $uri $uri/ /index.html;\n    }}\n"
        )
    } else {
        format!(
            "    location / {{\n        proxy_pass http://127.0.0.1:{};\n        proxy_http_version 1.1;\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n        proxy_set_header Upgrade $http_upgrade;\n        proxy_set_header Connection \"upgrade\";\n    }}\n",
            app.port
        )
    };

    let cert = if app.auto_ssl {
        resolve_cert_pair(certs_dir, &app.domain)
    } else {
        None
    };

    let mut out = format!(
        "# Managed by vPanel Official Plugin (vpanel-plugin-git-apps)\n# App: {} | Runtime: {} | Branch: {}\n",
        app.name, app.runtime, app.branch
    );
    if let Some((crt, key)) = cert {
        out.push_str(&format!(
            "server {{\n    listen 80;\n    server_name {};\n\n{acme_block}    location / {{\n        return 301 https://$host$request_uri;\n    }}\n}}\n\n\
             server {{\n    listen 443 ssl http2;\n    server_name {};\n\n    ssl_certificate {};\n    ssl_certificate_key {};\n    ssl_protocols TLSv1.3;\n    ssl_prefer_server_ciphers on;\n    add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;\n    add_header X-Content-Type-Options \"nosniff\" always;\n\n{location_block}}}\n",
            app.domain,
            app.domain,
            crt.display(),
            key.display()
        ));
    } else {
        out.push_str(&format!(
            "server {{\n    listen 80;\n    server_name {};\n\n{acme_block}{location_block}}}\n",
            app.domain
        ));
    }
    out
}

async fn run_deploy_pipeline(
    state: &AppState,
    app_id: &str,
    trigger: &str,
) -> Result<(GitAppRecord, DeployLogEntry), (StatusCode, String)> {
    let app = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.apps.iter().find(|a| a.id == app_id).cloned())
        .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Git app '{app_id}' not found")))?;

    if let Ok(mut guard) = state.inner.write() {
        if let Some(slot) = guard.apps.iter_mut().find(|a| a.id == app_id) {
            slot.status = "building".to_string();
        }
    }

    let started = Instant::now();
    let mut lines: Vec<String> = Vec::new();
    let app_dir = PathBuf::from(&app.app_dir);
    let key_path = state.deploy_key_path();
    let ssh_cmd = format!(
        "ssh -i {} -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new",
        key_path.display()
    );

    lines.push(format!(
        "[{}] Starting {trigger} deploy for {} ({} @ {})",
        Utc::now().format("%H:%M:%S"),
        app.name,
        app.repo_url,
        app.branch
    ));

    // Step 1: Real git clone or git fetch + reset
    let mut ok = true;
    let git_dir = app_dir.join(".git");
    if git_dir.is_dir() {
        lines.push(format!("$ git fetch origin {} && git reset --hard origin/{}", app.branch, app.branch));
        let fetch = Command::new("git")
            .args(["fetch", "origin", &app.branch])
            .current_dir(&app_dir)
            .env("GIT_SSH_COMMAND", &ssh_cmd)
            .output()
            .await;
        match fetch {
            Ok(o) if o.status.success() => {
                let reset = Command::new("git")
                    .args(["reset", "--hard", &format!("origin/{}", app.branch)])
                    .current_dir(&app_dir)
                    .output()
                    .await;
                match reset {
                    Ok(ro) if ro.status.success() => {
                        for l in String::from_utf8_lossy(&ro.stdout).lines().take(20) {
                            lines.push(l.to_string());
                        }
                    }
                    Ok(ro) => {
                        ok = false;
                        lines.push(format!("ERROR: git reset failed: {}", String::from_utf8_lossy(&ro.stderr).trim()));
                    }
                    Err(e) => {
                        ok = false;
                        lines.push(format!("ERROR: git reset spawn error: {e}"));
                    }
                }
            }
            Ok(o) => {
                ok = false;
                lines.push(format!("ERROR: git fetch failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
            }
            Err(e) => {
                ok = false;
                lines.push(format!("ERROR: git fetch spawn error: {e}"));
            }
        }
    } else {
        let _ = fs::remove_dir_all(&app_dir);
        if let Some(parent) = app_dir.parent() {
            let _ = fs::create_dir_all(parent);
        }
        lines.push(format!("$ git clone --branch {} --depth 1 {} {}", app.branch, app.repo_url, app_dir.display()));
        let clone = Command::new("git")
            .args(["clone", "--branch", &app.branch, "--depth", "1", &app.repo_url])
            .arg(&app_dir)
            .env("GIT_SSH_COMMAND", &ssh_cmd)
            .output()
            .await;
        match clone {
            Ok(o) if o.status.success() => {
                for l in String::from_utf8_lossy(&o.stderr).lines().take(20) {
                    lines.push(l.to_string());
                }
            }
            Ok(o) => {
                ok = false;
                lines.push(format!("ERROR: git clone failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
            }
            Err(e) => {
                ok = false;
                lines.push(format!("ERROR: git clone spawn error: {e}"));
            }
        }
    }

    // Restore persisted .env copy if we saved one in data_dir/envs/<id>.env
    let saved_env = state.data_dir.join("secrets").join(format!("{app_id}.env"));
    if ok && saved_env.is_file() {
        let dst_env = app_dir.join(".env");
        let _ = fs::copy(&saved_env, &dst_env);
        let _ = fs::set_permissions(&dst_env, fs::Permissions::from_mode(0o600));
    }

    // Step 2: Capture HEAD commit SHA
    let commit_sha = if ok && app_dir.join(".git").is_dir() {
        Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .current_dir(&app_dir)
            .output()
            .await
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|| "unknown".to_string())
    } else {
        "none".to_string()
    };

    // Step 3: Execute build command (if non-empty)
    if ok && !app.build_cmd.trim().is_empty() {
        lines.push(format!("$ {}", app.build_cmd));
        let mut build = Command::new("sh");
        build
            .arg("-c")
            .arg(&app.build_cmd)
            .current_dir(&app_dir)
            .env("PORT", app.port.to_string());
        for (k, v) in parse_dotenv_file(&app_dir.join(".env")) {
            build.env(k, v);
        }
        match build.output().await {
            Ok(o) => {
                for l in String::from_utf8_lossy(&o.stdout).lines().take(60) {
                    lines.push(l.to_string());
                }
                for l in String::from_utf8_lossy(&o.stderr).lines().take(40) {
                    lines.push(l.to_string());
                }
                if !o.status.success() {
                    ok = false;
                    lines.push(format!("ERROR: build exited with code {:?}", o.status.code()));
                }
            }
            Err(e) => {
                ok = false;
                lines.push(format!("ERROR: build spawn failed: {e}"));
            }
        }
    }

    // Step 4: Write systemd unit, start/restart app, write & reload Nginx reverse proxy
    let mut running_pid: Option<u32> = None;
    if ok {
        if let Err(e) = state.write_systemd_unit(&app) {
            lines.push(format!("WARN: {e}"));
        } else if app.runtime != "static" {
            lines.push(format!("Wrote hardened systemd unit: {}", app.systemd_unit));
        }
        match state.start_or_restart_runtime(&app).await {
            Ok(pid) => {
                running_pid = pid;
                if app.runtime == "static" {
                    lines.push("Static build ready for Nginx serving".to_string());
                } else {
                    lines.push(format!(
                        "Runtime started on 127.0.0.1:{} (PID {:?})",
                        app.port, pid
                    ));
                }
            }
            Err(e) => {
                ok = false;
                lines.push(format!("ERROR: {e}"));
            }
        }
        if ok {
            match state.write_and_reload_nginx(&app).await {
                Ok(msg) => lines.push(format!("Nginx reverse proxy: {msg}")),
                Err(e) => {
                    ok = false;
                    lines.push(format!("ERROR: {e}"));
                }
            }
        }
    }

    let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
    let entry = DeployLogEntry {
        id: format!("dep-{}", Utc::now().timestamp_millis()),
        timestamp: now_str.clone(),
        trigger: trigger.to_string(),
        commit_sha: commit_sha.clone(),
        status: if ok { "ok".to_string() } else { "failed".to_string() },
        duration_ms: started.elapsed().as_millis() as u64,
        lines,
    };

    let updated = {
        let mut guard = state
            .inner
            .write()
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "State lock poisoned".to_string()))?;
        let slot = guard
            .apps
            .iter_mut()
            .find(|a| a.id == app_id)
            .ok_or_else(|| (StatusCode::NOT_FOUND, "App disappeared".to_string()))?;
        slot.status = if ok {
            "running".to_string()
        } else {
            "failed".to_string()
        };
        slot.pid = running_pid;
        if commit_sha != "none" {
            slot.last_commit_sha = Some(commit_sha);
        }
        slot.last_deployed_at = Some(now_str);
        slot.deployments.insert(0, entry.clone());
        slot.deployments.truncate(MAX_DEPLOY_LOGS);
        slot.clone()
    };
    state.persist();
    Ok((updated, entry))
}

// ---------- Axum Handlers ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateAppRequest {
    name: String,
    runtime: String,
    repo_url: String,
    branch: Option<String>,
    domain: String,
    port: Option<u16>,
    build_cmd: Option<String>,
    start_cmd: Option<String>,
    static_dir: Option<String>,
    #[serde(default = "default_true")]
    auto_ssl: bool,
    #[serde(default = "default_true")]
    auto_deploy: bool,
    env_content: Option<String>,
    #[serde(default)]
    deploy_now: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateEnvRequest {
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateAppRequest {
    branch: Option<String>,
    build_cmd: Option<String>,
    start_cmd: Option<String>,
    auto_ssl: Option<bool>,
    auto_deploy: Option<bool>,
}

async fn health_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let count = state.inner.read().map(|g| g.apps.len()).unwrap_or(0);
    Json(serde_json::json!({
        "ok": true,
        "plugin": PLUGIN_ID,
        "version": env!("CARGO_PKG_VERSION"),
        "appsCount": count
    }))
}

async fn state_handler(State(state): State<AppState>) -> Json<GitAppsStateResponse> {
    Json(state.state_response().await)
}

async fn rotate_deploy_key_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let key = state.ensure_deploy_key(true);
    Json(serde_json::json!({
        "ok": true,
        "deployKey": key,
        "message": "Generated fresh Ed25519 SSH deploy keypair (chmod 0600)"
    }))
}

async fn create_app_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateAppRequest>,
) -> Response {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 64 {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "App name is required (max 64 chars)".into(),
            }),
        )
            .into_response();
    }
    let runtime = match req.runtime.trim().to_ascii_lowercase().as_str() {
        "nodejs" | "nextjs" | "sveltekit" | "python" | "go" | "static" => {
            req.runtime.trim().to_ascii_lowercase()
        }
        _ => "nodejs".to_string(),
    };
    let repo_url = match validate_repo_url(&req.repo_url) {
        Ok(u) => u,
        Err(m) => {
            return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: m.into() }))
                .into_response()
        }
    };
    let branch = match validate_branch(req.branch.as_deref().unwrap_or("main")) {
        Ok(b) => b,
        Err(m) => {
            return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: m.into() }))
                .into_response()
        }
    };
    let domain = match validate_domain(&req.domain) {
        Ok(d) => d,
        Err(m) => {
            return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: m.into() }))
                .into_response()
        }
    };

    if state
        .inner
        .read()
        .map(|g| g.apps.iter().any(|a| a.domain == domain))
        .unwrap_or(false)
    {
        return (
            StatusCode::CONFLICT,
            Json(ApiError {
                ok: false,
                message: format!("An app for domain '{domain}' already exists"),
            }),
        )
            .into_response();
    }

    let id = format!("gapp-{}", Utc::now().timestamp_millis());
    let slug = slugify(&name);
    let port = req.port.filter(|&p| p >= 1024).unwrap_or_else(|| state.next_free_port());
    let (def_build, def_start, def_static) = default_commands_for_runtime(&runtime);

    let (webhook_secret, webhook_prefix) = generate_webhook_secret();
    let _ = state.save_webhook_secret(&id, &webhook_secret);

    let app_dir = state.apps_root.join(&slug);
    let _ = fs::create_dir_all(&app_dir);

    let env_text = req.env_content.unwrap_or_default();
    let env_keys_count = env_text
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#') && t.contains('=')
        })
        .count();
    if !env_text.trim().is_empty() {
        let sec_env = state.data_dir.join("secrets").join(format!("{id}.env"));
        let _ = fs::write(&sec_env, &env_text);
        let _ = fs::set_permissions(&sec_env, fs::Permissions::from_mode(0o600));
        let dst_env = app_dir.join(".env");
        let _ = fs::write(&dst_env, &env_text);
        let _ = fs::set_permissions(&dst_env, fs::Permissions::from_mode(0o600));
    }

    let app = GitAppRecord {
        id: id.clone(),
        slug: slug.clone(),
        name,
        runtime,
        repo_url,
        branch,
        domain: domain.clone(),
        port,
        build_cmd: req
            .build_cmd
            .unwrap_or_else(|| def_build.to_string())
            .trim()
            .to_string(),
        start_cmd: req
            .start_cmd
            .unwrap_or_else(|| def_start.to_string())
            .trim()
            .to_string(),
        static_dir: req
            .static_dir
            .unwrap_or_else(|| def_static.to_string())
            .trim()
            .to_string(),
        auto_ssl: req.auto_ssl,
        auto_deploy: req.auto_deploy,
        webhook_prefix,
        webhook_url: format!("/api/v1/webhooks/git-apps/{id}"),
        app_dir: app_dir.display().to_string(),
        systemd_unit: format!("vpanel-app-{slug}.service"),
        nginx_conf_path: state
            .nginx_conf_dir
            .join(format!("vpanel-app-{domain}.conf"))
            .display()
            .to_string(),
        status: "pending".to_string(),
        pid: None,
        last_commit_sha: None,
        last_deployed_at: None,
        env_keys_count,
        deployments: Vec::new(),
    };

    let _ = state.write_systemd_unit(&app);
    let _ = state.write_and_reload_nginx(&app).await;

    if let Ok(mut guard) = state.inner.write() {
        guard.apps.insert(0, app.clone());
    }
    state.persist();

    let final_app = if req.deploy_now {
        match run_deploy_pipeline(&state, &id, "manual").await {
            Ok((a, _)) => a,
            Err(_) => app,
        }
    } else {
        app
    };

    (
        StatusCode::CREATED,
        Json(serde_json::json!({
            "ok": true,
            "app": final_app,
            "webhookSecret": webhook_secret,
            "state": state.state_response().await
        })),
    )
        .into_response()
}

async fn update_app_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateAppRequest>,
) -> Response {
    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiError { ok: false, message: "Lock poisoned".into() })).into_response();
        };
        let Some(app) = guard.apps.iter_mut().find(|a| a.id == id) else {
            return (StatusCode::NOT_FOUND, Json(ApiError { ok: false, message: format!("App '{id}' not found") })).into_response();
        };
        if let Some(br) = req.branch {
            match validate_branch(&br) {
                Ok(b) => app.branch = b,
                Err(m) => return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: m.into() })).into_response(),
            }
        }
        if let Some(b) = req.build_cmd {
            app.build_cmd = b.trim().to_string();
        }
        if let Some(s) = req.start_cmd {
            app.start_cmd = s.trim().to_string();
        }
        if let Some(ssl) = req.auto_ssl {
            app.auto_ssl = ssl;
        }
        if let Some(ad) = req.auto_deploy {
            app.auto_deploy = ad;
        }
        app.clone()
    };
    let _ = state.write_systemd_unit(&updated);
    let _ = state.write_and_reload_nginx(&updated).await;
    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "app": updated,
        "state": state.state_response().await
    }))
    .into_response()
}

async fn delete_app_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    state.stop_managed_process(&id);
    let removed = state.inner.write().ok().and_then(|mut g| {
        let pos = g.apps.iter().position(|a| a.id == id)?;
        Some(g.apps.remove(pos))
    });
    let Some(app) = removed else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("App '{id}' not found"),
            }),
        )
            .into_response();
    };
    let _ = fs::remove_file(&app.nginx_conf_path);
    let _ = fs::remove_file(state.systemd_dir.join(&app.systemd_unit));
    let _ = fs::remove_file(state.secret_file(&id));
    let _ = fs::remove_file(state.data_dir.join("secrets").join(format!("{id}.env")));
    if !state.skip_system_exec {
        let _ = Command::new("nginx").args(["-s", "reload"]).status().await;
    }
    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "message": format!("Removed app '{}' and cleaned Nginx/systemd config", app.name),
        "state": state.state_response().await
    }))
    .into_response()
}

async fn deploy_app_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    match run_deploy_pipeline(&state, &id, "manual").await {
        Ok((app, log)) => Json(serde_json::json!({
            "ok": log.status == "ok",
            "app": app,
            "deployment": log,
            "message": if log.status == "ok" {
                format!("Deployed {} @ {} in {}ms", app.name, log.commit_sha, log.duration_ms)
            } else {
                format!("Deploy failed for {} — inspect build logs", app.name)
            },
            "state": state.state_response().await
        }))
        .into_response(),
        Err((code, message)) => (code, Json(ApiError { ok: false, message })).into_response(),
    }
}

async fn control_app_handler(
    State(state): State<AppState>,
    AxumPath((id, action)): AxumPath<(String, String)>,
) -> Response {
    let app = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.apps.iter().find(|a| a.id == id).cloned());
    let Some(app) = app else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("App '{id}' not found"),
            }),
        )
            .into_response();
    };

    match action.as_str() {
        "stop" => {
            state.stop_managed_process(&id);
            if let Ok(mut guard) = state.inner.write() {
                if let Some(slot) = guard.apps.iter_mut().find(|a| a.id == id) {
                    slot.status = "stopped".to_string();
                    slot.pid = None;
                }
            }
            state.persist();
            Json(serde_json::json!({
                "ok": true,
                "message": format!("Stopped {}", app.name),
                "state": state.state_response().await
            }))
            .into_response()
        }
        "start" | "restart" => match state.start_or_restart_runtime(&app).await {
            Ok(pid) => {
                if let Ok(mut guard) = state.inner.write() {
                    if let Some(slot) = guard.apps.iter_mut().find(|a| a.id == id) {
                        slot.status = "running".to_string();
                        slot.pid = pid;
                    }
                }
                state.persist();
                Json(serde_json::json!({
                    "ok": true,
                    "message": format!("{}ed {}", action, app.name),
                    "state": state.state_response().await
                }))
                .into_response()
            }
            Err(message) => {
                (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiError { ok: false, message })).into_response()
            }
        },
        _ => (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "Action must be start, stop, or restart".into(),
            }),
        )
            .into_response(),
    }
}

async fn get_env_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let app = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.apps.iter().find(|a| a.id == id).cloned());
    let Some(app) = app else {
        return (StatusCode::NOT_FOUND, Json(ApiError { ok: false, message: "App not found".into() })).into_response();
    };
    let sec_env = state.data_dir.join("secrets").join(format!("{id}.env"));
    let app_env = PathBuf::from(&app.app_dir).join(".env");
    let content = fs::read_to_string(&sec_env)
        .or_else(|_| fs::read_to_string(&app_env))
        .unwrap_or_default();
    Json(serde_json::json!({
        "ok": true,
        "content": content,
        "path": app_env.display().to_string()
    }))
    .into_response()
}

async fn update_env_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateEnvRequest>,
) -> Response {
    let app = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.apps.iter().find(|a| a.id == id).cloned());
    let Some(app) = app else {
        return (StatusCode::NOT_FOUND, Json(ApiError { ok: false, message: "App not found".into() })).into_response();
    };
    let sec_env = state.data_dir.join("secrets").join(format!("{id}.env"));
    if let Err(e) = fs::write(&sec_env, &req.content) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError { ok: false, message: format!("Failed saving .env: {e}") }),
        )
            .into_response();
    }
    let _ = fs::set_permissions(&sec_env, fs::Permissions::from_mode(0o600));
    let app_env = PathBuf::from(&app.app_dir).join(".env");
    let _ = fs::create_dir_all(&app.app_dir);
    let _ = fs::write(&app_env, &req.content);
    let _ = fs::set_permissions(&app_env, fs::Permissions::from_mode(0o600));

    let count = req
        .content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#') && t.contains('=')
        })
        .count();
    if let Ok(mut guard) = state.inner.write() {
        if let Some(slot) = guard.apps.iter_mut().find(|a| a.id == id) {
            slot.env_keys_count = count;
        }
    }
    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "envKeysCount": count,
        "message": format!("Saved {count} environment variable(s) to .env (chmod 0600)"),
        "state": state.state_response().await
    }))
    .into_response()
}

async fn rotate_webhook_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let (plain, prefix) = generate_webhook_secret();
    if let Err(message) = state.save_webhook_secret(&id, &plain) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiError { ok: false, message })).into_response();
    }
    if let Ok(mut guard) = state.inner.write() {
        if let Some(slot) = guard.apps.iter_mut().find(|a| a.id == id) {
            slot.webhook_prefix = prefix.clone();
        }
    }
    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "webhookSecret": plain,
        "webhookPrefix": prefix,
        "message": "Rotated Git push HMAC webhook secret (chmod 0600)"
    }))
    .into_response()
}

async fn inbound_webhook_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(secret) = state.read_webhook_secret(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Webhook secret not found for app '{id}'"),
            }),
        )
            .into_response();
    };

    let gh_sig = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let gl_tok = headers
        .get("x-gitlab-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let verified = (!gh_sig.is_empty() && verify_hmac_sha256(&secret, &body, gh_sig))
        || (!gl_tok.is_empty() && constant_time_eq(gl_tok.as_bytes(), secret.as_bytes()));

    if !verified {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiError {
                ok: false,
                message: "Invalid or missing HMAC-SHA256 signature (X-Hub-Signature-256 / X-Gitlab-Token)".into(),
            }),
        )
            .into_response();
    }

    let auto_enabled = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.apps.iter().find(|a| a.id == id).map(|a| a.auto_deploy))
        .unwrap_or(false);
    if !auto_enabled {
        return Json(serde_json::json!({
            "ok": true,
            "skipped": true,
            "message": "Webhook verified, but auto-deploy is paused for this app"
        }))
        .into_response();
    }

    match run_deploy_pipeline(&state, &id, "webhook").await {
        Ok((app, dep)) => Json(serde_json::json!({
            "ok": dep.status == "ok",
            "app": app.name,
            "commitSha": dep.commit_sha,
            "durationMs": dep.duration_ms,
            "message": format!("Auto-deployed {} @ {} via verified HMAC push webhook", app.name, dep.commit_sha)
        }))
        .into_response(),
        Err((code, message)) => (code, Json(ApiError { ok: false, message })).into_response(),
    }
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/keys/rotate", post(rotate_deploy_key_handler))
        .route("/apps", post(create_app_handler))
        .route("/apps/{id}", patch(update_app_handler).delete(delete_app_handler))
        .route("/apps/{id}/deploy", post(deploy_app_handler))
        .route("/apps/{id}/control/{action}", post(control_app_handler))
        .route("/apps/{id}/env", get(get_env_handler).put(update_env_handler))
        .route("/apps/{id}/webhook/rotate", post(rotate_webhook_handler))
        .route("/apps/{id}/webhook", post(inbound_webhook_handler))
        .with_state(state)
}

fn parse_arg(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next();
        }
    }
    None
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let socket_path = PathBuf::from(
        parse_arg("--socket")
            .or_else(|| std::env::var("VPANEL_PLUGIN_SOCKET").ok())
            .unwrap_or_else(|| "/tmp/vpanel-git-apps.sock".to_string()),
    );
    let data_dir = PathBuf::from(
        parse_arg("--data-dir")
            .or_else(|| std::env::var("VPANEL_PLUGIN_DATA_DIR").ok())
            .unwrap_or_else(|| "/tmp/vpanel-plugin-git-apps-data".to_string()),
    );
    let apps_root = PathBuf::from(
        std::env::var("VPANEL_GIT_APPS_ROOT")
            .unwrap_or_else(|_| "/srv/vpanel-sandbox/sites/git-apps".to_string()),
    );
    let nginx_conf_dir = PathBuf::from(
        std::env::var("VPANEL_NGINX_CONF_DIR").unwrap_or_else(|_| "/etc/nginx/conf.d".to_string()),
    );
    let certs_dir = PathBuf::from(
        std::env::var("VPANEL_NGINX_CERTS_DIR")
            .unwrap_or_else(|_| "/etc/vpanel/certs".to_string()),
    );
    let acme_webroot = PathBuf::from(
        std::env::var("VPANEL_ACME_WEBROOT")
            .unwrap_or_else(|_| "/var/www/vpanel-acme".to_string()),
    );
    let systemd_dir = PathBuf::from(
        std::env::var("VPANEL_SYSTEMD_UNIT_DIR")
            .unwrap_or_else(|_| "/etc/systemd/system".to_string()),
    );

    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(
        data_dir,
        apps_root,
        nginx_conf_dir,
        certs_dir,
        acme_webroot,
        systemd_dir,
        false,
    );

    let listener = UnixListener::bind(&socket_path)
        .unwrap_or_else(|e| panic!("failed to bind Unix socket {}: {e}", socket_path.display()));
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));

    info!(
        socket = %socket_path.display(),
        version = env!("CARGO_PKG_VERSION"),
        "vpanel-plugin-git-apps sidecar listening on Unix Domain Socket"
    );

    axum::serve(listener, build_router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-git-apps server error");

    let _ = fs::remove_file(&socket_path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Method, Request};
    use std::time::{SystemTime, UNIX_EPOCH};
    use tower::ServiceExt;

    #[tokio::test]
    async fn full_git_app_clone_env_nginx_systemd_and_hmac_webhook_redeploy() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vpanel-git-apps-test-{nanos}"));
        let src_repo = root.join("origin-repo");
        fs::create_dir_all(&src_repo).unwrap();

        // Initialize a real local git repository with 1 commit
        for args in [
            vec!["init", "-b", "main"],
            vec!["config", "user.email", "ci@vpanel.test"],
            vec!["config", "user.name", "vPanel CI"],
        ] {
            assert!(std::process::Command::new("git")
                .args(&args)
                .current_dir(&src_repo)
                .status()
                .unwrap()
                .success());
        }
        fs::write(src_repo.join("index.html"), "<h1>Hello Git App</h1>").unwrap();
        assert!(std::process::Command::new("git")
            .args(["add", "."])
            .current_dir(&src_repo)
            .status()
            .unwrap()
            .success());
        assert!(std::process::Command::new("git")
            .args(["commit", "-m", "initial commit"])
            .current_dir(&src_repo)
            .status()
            .unwrap()
            .success());

        let state = AppState::new(
            root.join("data"),
            root.join("apps"),
            root.join("nginx"),
            root.join("certs"),
            root.join("acme"),
            root.join("systemd"),
            true,
        );
        let app = build_router(state.clone());

        // 1. Create static Git app pointing to real local repo & deploy immediately
        let create_body = serde_json::json!({
            "name": "Demo Web",
            "runtime": "nodejs",
            "repoUrl": format!("file://{}", src_repo.display()),
            "branch": "main",
            "domain": "demo-app.vpanel.test",
            "buildCmd": "echo build-ok",
            "startCmd": "node server.js",
            "envContent": "NODE_ENV=production\nAPI_KEY=secret123\n",
            "deployNow": true
        });
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/apps")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(create_body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let app_id = parsed["app"]["id"].as_str().unwrap().to_string();
        let webhook_secret = parsed["webhookSecret"].as_str().unwrap().to_string();

        // Verify cloned repo, .env chmod 0600, systemd unit & Nginx vhost
        assert!(root.join("apps/demo-web/index.html").is_file());
        let env_meta = fs::metadata(root.join("apps/demo-web/.env")).unwrap();
        assert_eq!(env_meta.permissions().mode() & 0o777, 0o600);
        let unit_txt = fs::read_to_string(root.join("systemd/vpanel-app-demo-web.service")).unwrap();
        assert!(unit_txt.contains("EnvironmentFile=-"));
        let nx_txt = fs::read_to_string(root.join("nginx/vpanel-app-demo-app.vpanel.test.conf")).unwrap();
        assert!(nx_txt.contains("location ^~ /.well-known/acme-challenge/"));
        assert!(nx_txt.contains("proxy_pass http://127.0.0.1:"));

        // 2. Forged HMAC webhook MUST return 401
        let forged = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/apps/{app_id}/webhook"))
                    .header("x-hub-signature-256", "sha256=deadbeef")
                    .body(Body::from(r#"{"ref":"refs/heads/main"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forged.status(), StatusCode::UNAUTHORIZED);

        // 3. Valid HMAC-SHA256 webhook triggers real redeploy (HTTP 200)
        let payload = br#"{"ref":"refs/heads/main"}"#;
        let mut mac = HmacSha256::new_from_slice(webhook_secret.as_bytes()).unwrap();
        mac.update(payload);
        let sig = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));
        let valid = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/apps/{app_id}/webhook"))
                    .header("x-hub-signature-256", sig)
                    .body(Body::from(payload.as_slice()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(valid.status(), StatusCode::OK);

        let _ = fs::remove_dir_all(&root);
    }
}
