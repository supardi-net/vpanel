use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, RwLock};

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use chrono::{NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::net::UnixListener;
use tokio::process::Command;
use tracing::info;
use tracing_subscriber::EnvFilter;

// ---------- Data Models matching web/src/lib/api/types.ts (`NginxData`) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxSslConfig {
    pub enabled: bool,
    pub provider: String,
    pub expires_days: u32,
    pub force_https: bool,
    pub hsts: bool,
    pub http3: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    /// "valid" | "expiring" | "expired" | "san-mismatch" | "missing-cert" | "disabled"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_san: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxSiteSecurity {
    pub waf_enabled: bool,
    pub rate_limit_rps: u32,
    pub security_headers: bool,
    pub block_bad_bots: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxBasicAuthRule {
    pub id: String,
    pub path: String,
    pub realm: String,
    pub username: String,
    pub htpasswd_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxRedirectRule {
    pub id: String,
    pub from_path: String,
    pub to_url: String,
    pub status_code: u16, // 301 | 302 | 307 | 308
    #[serde(default = "default_true")]
    pub preserve_query: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxSite {
    pub id: String,
    pub domain: String,
    #[serde(rename = "type")]
    pub site_type: String, // "reverse-proxy" | "static" | "load-balancer"
    pub upstream: String,
    pub ssl: NginxSslConfig,
    pub security: NginxSiteSecurity,
    pub status: String, // "active" | "paused"
    pub traffic24h: String,
    pub custom_directives: String,
    #[serde(default)]
    pub basic_auth: Vec<NginxBasicAuthRule>,
    #[serde(default)]
    pub redirects: Vec<NginxRedirectRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxGlobalSecurity {
    pub preset: String,
    pub http3_quic: bool,
    pub brotli_level: u8,
    pub server_tokens_off: bool,
    pub tls_min_version: String,
    pub client_max_body_mb: u32,
    pub default_rate_limit_rps: u32,
}

impl Default for NginxGlobalSecurity {
    fn default() -> Self {
        Self {
            preset: "recommended".to_string(),
            http3_quic: true,
            brotli_level: 5,
            server_tokens_off: true,
            tls_min_version: "1.3".to_string(),
            client_max_body_mb: 64,
            default_rate_limit_rps: 60,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxLogEntry {
    pub id: String,
    pub timestamp: String,
    pub domain: String,
    pub status: u16,
    pub method: String,
    pub path: String,
    pub ip: String,
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcmeConfig {
    pub email: String,
    pub staging: bool,
    /// "http-01" | "dns-01-cloudflare"
    pub preferred_challenge: String,
    pub auto_renew_enabled: bool,
    pub renew_before_days: u32,
    pub sync_mail_tls: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_renew_run_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_renew_summary: Option<String>,
}

impl Default for AcmeConfig {
    fn default() -> Self {
        Self {
            email: String::new(),
            staging: false,
            preferred_challenge: "http-01".to_string(),
            auto_renew_enabled: true,
            renew_before_days: 30,
            sync_mail_tls: true,
            last_renew_run_at: None,
            last_renew_summary: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AcmeConfigView {
    #[serde(flatten)]
    config: AcmeConfig,
    has_cloudflare_token: bool,
    acme_webroot: String,
    certbot_available: bool,
    acme_sh_available: bool,
    due_domains: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NginxStateData {
    pub sites: Vec<NginxSite>,
    pub global_security: NginxGlobalSecurity,
    pub logs: Vec<NginxLogEntry>,
    #[serde(default)]
    pub acme: AcmeConfig,
}

impl Default for NginxStateData {
    fn default() -> Self {
        Self {
            sites: Vec::new(),
            global_security: NginxGlobalSecurity::default(),
            logs: Vec::new(),
            acme: AcmeConfig::default(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateSiteRequest {
    domain: String,
    #[serde(rename = "type")]
    site_type: String,
    upstream: Option<String>,
    #[serde(default)]
    auto_ssl: bool,
    #[serde(default = "default_true")]
    waf_enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateSiteRequest {
    #[serde(rename = "type")]
    site_type: Option<String>,
    upstream: Option<String>,
    ssl: Option<NginxSslConfig>,
    security: Option<NginxSiteSecurity>,
    status: Option<String>,
    custom_directives: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthReply {
    ok: bool,
    plugin: String,
    version: String,
    nginx_installed: bool,
    sites_count: usize,
    conf_dir: String,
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
    conf_dir: PathBuf,
    sites_root: PathBuf,
    certs_dir: PathBuf,
    acme_webroot: PathBuf,
    skip_nginx_exec: bool,
    inner: Arc<RwLock<NginxStateData>>,
}

impl AppState {
    fn new(
        data_dir: PathBuf,
        conf_dir: PathBuf,
        sites_root: PathBuf,
        certs_dir: PathBuf,
        acme_webroot: PathBuf,
        skip_nginx_exec: bool,
    ) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::create_dir_all(&conf_dir);
        let _ = fs::create_dir_all(&sites_root);
        let _ = fs::create_dir_all(acme_webroot.join(".well-known/acme-challenge"));

        let state_path = data_dir.join("nginx-state.json");
        let loaded = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<NginxStateData>(&s).ok())
            .unwrap_or_default();

        Self {
            data_dir,
            conf_dir,
            sites_root,
            certs_dir,
            acme_webroot,
            skip_nginx_exec,
            inner: Arc::new(RwLock::new(loaded)),
        }
    }

    fn cloudflare_cred_file(&self) -> PathBuf {
        self.data_dir.join("acme").join("cloudflare.ini")
    }

    fn has_cloudflare_token(&self) -> bool {
        self.cloudflare_cred_file().is_file()
    }

    fn persist(&self) {
        if let Ok(guard) = self.inner.read() {
            if let Ok(json) = serde_json::to_vec_pretty(&*guard) {
                let tmp = self.data_dir.join("nginx-state.json.tmp");
                let dst = self.data_dir.join("nginx-state.json");
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
    }

    fn append_log(&self, domain: &str, method: &str, path: &str, status: u16, category: &str, note: &str) {
        if let Ok(mut guard) = self.inner.write() {
            let now = Utc::now();
            guard.logs.insert(
                0,
                NginxLogEntry {
                    id: format!("nxl-{}", now.timestamp_nanos_opt().unwrap_or(0)),
                    timestamp: now.format("%Y-%m-%d %H:%M:%S").to_string(),
                    domain: domain.to_string(),
                    status,
                    method: method.to_string(),
                    path: path.to_string(),
                    ip: "127.0.0.1".to_string(),
                    category: category.to_string(),
                    note: Some(note.to_string()),
                },
            );
            guard.logs.truncate(80);
        }
    }

    fn conf_file_for(&self, domain: &str) -> PathBuf {
        self.conf_dir.join(format!("vpanel-{domain}.conf"))
    }

    fn write_global_conf(&self, sec: &NginxGlobalSecurity) -> Result<(), String> {
        let main_conf = fs::read_to_string("/etc/nginx/nginx.conf").unwrap_or_default();
        let has_directive = |name: &str| {
            main_conf.lines().any(|line| {
                let t = line.trim();
                !t.starts_with('#') && t.starts_with(name)
            })
        };
        let mut content = String::from("# Managed by vPanel Official Plugin (vpanel-plugin-nginx)\n");
        if !has_directive("server_tokens ") {
            content.push_str(&format!(
                "server_tokens {};\n",
                if sec.server_tokens_off { "off" } else { "on" }
            ));
        }
        if !has_directive("client_max_body_size ") {
            content.push_str(&format!(
                "client_max_body_size {}m;\n",
                sec.client_max_body_mb.clamp(1, 2048)
            ));
        }
        fs::write(self.conf_dir.join("00-vpanel-global.conf"), content)
            .map_err(|e| format!("Failed writing global Nginx config: {e}"))
    }

    async fn test_and_reload_nginx(&self) -> Result<String, String> {
        if self.skip_nginx_exec {
            return Ok("nginx validation skipped (test mode)".to_string());
        }
        if !nginx_binary_exists().await {
            return Ok("nginx binary not installed on host (config written cleanly)".to_string());
        }

        let test_out = Command::new("nginx")
            .arg("-t")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Failed to invoke nginx -t: {e}"))?;

        if !test_out.status.success() {
            let stderr = String::from_utf8_lossy(&test_out.stderr).trim().to_string();
            return Err(format!("nginx -t validation failed: {stderr}"));
        }

        let reload_out = Command::new("nginx")
            .args(["-s", "reload"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Failed to invoke nginx -s reload: {e}"))?;

        if reload_out.status.success() {
            return Ok("nginx -t OK & reloaded zero-downtime".to_string());
        }

        // If nginx master process isn't running yet (e.g. fresh Docker container), start it cleanly!
        let start_out = Command::new("nginx")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Failed to start nginx daemon: {e}"))?;

        if start_out.status.success() {
            Ok("nginx -t OK & nginx daemon started".to_string())
        } else {
            let stderr = String::from_utf8_lossy(&start_out.stderr).trim().to_string();
            Err(format!("nginx start failed: {stderr}"))
        }
    }
}

async fn nginx_binary_exists() -> bool {
    Command::new("nginx")
        .arg("-v")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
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
        return Err("Domain must be a valid FQDN (e.g. tokobagus.test)");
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

pub fn validate_upstream(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err("Upstream/root target is required");
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, ';' | '{' | '}' | '\n' | '\r' | '\0' | '`' | '$'))
        || trimmed.contains("..")
    {
        return Err("Upstream/root target contains forbidden characters");
    }
    Ok(trimmed.to_string())
}

pub fn resolve_ssl_cert_pair(certs_dir: &Path, domain: &str) -> Option<(PathBuf, PathBuf)> {
    let per_domain_crt = certs_dir.join(format!("{domain}.crt"));
    let per_domain_key = certs_dir.join(format!("{domain}.key"));
    if per_domain_crt.is_file() && per_domain_key.is_file() {
        return Some((per_domain_crt, per_domain_key));
    }
    // Check parent wildcard cert e.g. `app.example.com` -> `example.com.crt`
    if let Some((_, parent)) = domain.split_once('.') {
        if parent.contains('.') {
            let parent_crt = certs_dir.join(format!("{parent}.crt"));
            let parent_key = certs_dir.join(format!("{parent}.key"));
            if parent_crt.is_file() && parent_key.is_file() {
                return Some((parent_crt, parent_key));
            }
        }
    }
    let wildcard_crt = certs_dir.join("wildcard.crt");
    let wildcard_key = certs_dir.join("wildcard.key");
    if wildcard_crt.is_file() && wildcard_key.is_file() {
        return Some((wildcard_crt, wildcard_key));
    }
    // Also inspect system Let's Encrypt live certificates (e.g. Certbot for panel/portal/sites)
    let le_crt = PathBuf::from("/etc/letsencrypt/live")
        .join(domain)
        .join("fullchain.pem");
    let le_key = PathBuf::from("/etc/letsencrypt/live")
        .join(domain)
        .join("privkey.pem");
    if le_crt.is_file() && le_key.is_file() {
        return Some((le_crt, le_key));
    }
    if let Some((_, parent)) = domain.split_once('.') {
        if parent.contains('.') {
            let parent_le_crt = PathBuf::from("/etc/letsencrypt/live")
                .join(parent)
                .join("fullchain.pem");
            let parent_le_key = PathBuf::from("/etc/letsencrypt/live")
                .join(parent)
                .join("privkey.pem");
            if parent_le_crt.is_file() && parent_le_key.is_file() {
                return Some((parent_le_crt, parent_le_key));
            }
        }
    }
    None
}

/// Strict RFC 6125 DNS SAN matcher (rejects 1-level TLD wildcards like `*.test` just like Chrome/curl).
pub fn san_matches_domain(san: &str, domain: &str) -> bool {
    let s = san.trim().to_ascii_lowercase();
    let d = domain.trim().to_ascii_lowercase();
    if s.is_empty() || d.is_empty() {
        return false;
    }
    if s == d {
        return true;
    }
    if let Some(rest) = s.strip_prefix("*.") {
        // Must have at least 2 domain labels after "*." (e.g., "*.vpanel.test", NOT "*.test")
        if !rest.contains('.') {
            return false;
        }
        let suffix = format!(".{rest}");
        if let Some(prefix) = d.strip_suffix(&suffix) {
            // Wildcard matches exactly one leftmost label (no dots in prefix)
            return !prefix.is_empty() && !prefix.contains('.');
        }
    }
    false
}

fn parse_openssl_not_after_days(not_after_raw: &str) -> Option<i64> {
    // OpenSSL outputs e.g. "Mar 29 10:21:39 2029 GMT" or "Mar  2 10:21:39 2029 GMT"
    let normalized = not_after_raw
        .trim()
        .trim_end_matches("GMT")
        .trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let parsed = NaiveDateTime::parse_from_str(&normalized, "%b %e %H:%M:%S %Y").ok()?;
    let diff = parsed.and_utc().signed_duration_since(Utc::now());
    Some(diff.num_days())
}

fn extract_issuer_label(issuer_line: &str) -> String {
    let body = issuer_line.trim_start_matches("issuer=").trim();
    for key in ["CN = ", "CN=", "O = ", "O="] {
        if let Some(idx) = body.find(key) {
            let after = &body[idx + key.len()..];
            let end = after.find(',').unwrap_or(after.len());
            let val = after[..end].trim();
            if !val.is_empty() {
                return val.to_string();
            }
        }
    }
    body.to_string()
}

pub fn inspect_site_tls(certs_dir: &Path, site: &mut NginxSite) {
    let checked_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    site.ssl.checked_at = Some(checked_at);

    if !site.ssl.enabled {
        site.ssl.tls_status = Some("disabled".to_string());
        site.ssl.tls_error = None;
        site.ssl.matched_san = None;
        site.ssl.cert_path = None;
        site.ssl.issuer = None;
        return;
    }

    let resolved_pair = site
        .ssl
        .cert_path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .map(|p| (p.clone(), p))
        .or_else(|| resolve_ssl_cert_pair(certs_dir, &site.domain));

    let Some((crt_path, _key_path)) = resolved_pair else {
        site.ssl.tls_status = Some("missing-cert".to_string());
        site.ssl.expires_days = 0;
        site.ssl.issuer = None;
        site.ssl.matched_san = None;
        site.ssl.cert_path = None;
        site.ssl.tls_error = Some(format!(
            "No TLS certificate found for '{}' in {} — serving HTTP only.",
            site.domain,
            certs_dir.display()
        ));
        return;
    };

    site.ssl.cert_path = Some(crt_path.display().to_string());

    let output = std::process::Command::new("openssl")
        .args([
            "x509",
            "-in",
            crt_path.to_string_lossy().as_ref(),
            "-noout",
            "-issuer",
            "-enddate",
            "-ext",
            "subjectAltName",
        ])
        .output();

    let Ok(out) = output else {
        site.ssl.tls_status = Some("missing-cert".to_string());
        site.ssl.tls_error = Some("openssl binary unavailable to inspect certificate".to_string());
        return;
    };

    if !out.status.success() {
        site.ssl.tls_status = Some("missing-cert".to_string());
        site.ssl.expires_days = 0;
        site.ssl.tls_error = Some(format!(
            "Invalid or unreadable X.509 certificate at {}",
            crt_path.display()
        ));
        return;
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let mut issuer = None;
    let mut days_left: Option<i64> = None;
    let mut dns_sans: Vec<String> = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("issuer=") {
            issuer = Some(extract_issuer_label(trimmed));
        } else if let Some(val) = trimmed.strip_prefix("notAfter=") {
            days_left = parse_openssl_not_after_days(val);
        } else if trimmed.contains("DNS:") {
            for part in trimmed.split(',') {
                if let Some(dns) = part.trim().strip_prefix("DNS:") {
                    let clean = dns.trim();
                    if !clean.is_empty() {
                        dns_sans.push(clean.to_string());
                    }
                }
            }
        }
    }

    site.ssl.issuer = issuer;
    if let Some(d) = days_left {
        site.ssl.expires_days = d.max(0) as u32;
    }

    let matched = dns_sans
        .iter()
        .find(|san| san_matches_domain(san, &site.domain))
        .cloned();

    if matched.is_none() {
        let has_tld_wildcard = dns_sans.iter().any(|s| {
            s.starts_with("*.") && !s[2..].contains('.') && site.domain.ends_with(&s[1..])
        });
        site.ssl.tls_status = Some("san-mismatch".to_string());
        site.ssl.matched_san = None;
        site.ssl.tls_error = Some(if has_tld_wildcard {
            format!(
                "SAN mismatch for '{}': browsers reject 1-level TLD wildcards (RFC 6125). Use a 2-level wildcard (e.g. '*.example.com') or add '{}' to your certificate SAN.",
                site.domain, site.domain
            )
        } else {
            format!(
                "Certificate SAN ({}) does not cover '{}'.",
                if dns_sans.is_empty() {
                    "none".to_string()
                } else {
                    dns_sans.join(", ")
                },
                site.domain
            )
        });
        return;
    }

    site.ssl.matched_san = matched;

    match days_left {
        Some(d) if d <= 0 => {
            site.ssl.tls_status = Some("expired".to_string());
            site.ssl.tls_error = Some("TLS certificate has expired — renew immediately.".to_string());
        }
        Some(d) if d <= 21 => {
            site.ssl.tls_status = Some("expiring".to_string());
            site.ssl.tls_error = Some(format!("TLS certificate expires in {d} day(s)."));
        }
        _ => {
            site.ssl.tls_status = Some("valid".to_string());
            site.ssl.tls_error = None;
        }
    }
}

fn push_site_locations(out: &mut String, site: &NginxSite, sites_root: &Path, slug: &str) {
    if site.security.security_headers {
        out.push_str("    add_header X-Frame-Options \"SAMEORIGIN\" always;\n");
        out.push_str("    add_header X-Content-Type-Options \"nosniff\" always;\n");
        out.push_str("    add_header Referrer-Policy \"strict-origin-when-cross-origin\" always;\n");
        out.push_str("    add_header X-Powered-By \"vPanel Nginx Sidecar\" always;\n\n");
    }

    if site.security.block_bad_bots || site.security.waf_enabled {
        out.push_str("    if ($http_user_agent ~* (sqlmap|nikto|acunetix|masscan)) {\n");
        out.push_str("        return 403;\n");
        out.push_str("    }\n\n");
    }

    if site.status == "paused" {
        out.push_str("    location / {\n");
        out.push_str("        return 503 \"Site paused via vPanel\";\n");
        out.push_str("    }\n");
    } else {
        // Redirect / Rewrite rules (rendered before generic location /)
        for red in &site.redirects {
            let suffix = if red.preserve_query { "$is_args$args" } else { "" };
            out.push_str(&format!(
                "    location = {} {{\n        return {} {}{};\n    }}\n\n",
                red.from_path, red.status_code, red.to_url, suffix
            ));
        }

        // Per-path HTTP Basic Auth protected locations
        for ba in &site.basic_auth {
            let safe_realm = ba.realm.replace('"', "").replace('\n', " ");
            out.push_str(&format!("    location {} {{\n", ba.path));
            out.push_str(&format!("        auth_basic \"{safe_realm}\";\n"));
            out.push_str(&format!("        auth_basic_user_file {};\n", ba.htpasswd_path));
            if site.site_type == "static" {
                out.push_str("        try_files $uri $uri/ =404;\n");
            } else {
                let proxy_target = if site.site_type == "load-balancer" {
                    format!("http://vp_{slug}")
                } else if site.upstream.starts_with("http://") || site.upstream.starts_with("https://") {
                    site.upstream.clone()
                } else {
                    format!("http://{}", site.upstream)
                };
                out.push_str(&format!("        proxy_pass {proxy_target};\n"));
                out.push_str("        proxy_set_header Host $host;\n");
                out.push_str("        proxy_set_header X-Real-IP $remote_addr;\n");
            }
            out.push_str("    }\n\n");
        }

        if site.site_type == "static" {
            let doc_root = if site.upstream.starts_with('/') {
                PathBuf::from(&site.upstream)
            } else {
                sites_root.join(&site.domain)
            };
            out.push_str(&format!("    root {};\n", doc_root.display()));
            out.push_str("    index index.html index.htm;\n");
            out.push_str("    location / {\n");
            out.push_str("        try_files $uri $uri/ =404;\n");
            out.push_str("    }\n");
        } else {
            let proxy_target = if site.site_type == "load-balancer" {
                format!("http://vp_{slug}")
            } else if site.upstream.starts_with("http://") || site.upstream.starts_with("https://") {
                site.upstream.clone()
            } else {
                format!("http://{}", site.upstream)
            };
            out.push_str("    location / {\n");
            out.push_str(&format!("        proxy_pass {proxy_target};\n"));
            out.push_str("        proxy_http_version 1.1;\n");
            out.push_str("        proxy_set_header Host $host;\n");
            out.push_str("        proxy_set_header X-Real-IP $remote_addr;\n");
            out.push_str("        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n");
            out.push_str("        proxy_set_header X-Forwarded-Proto $scheme;\n");
            out.push_str("        proxy_set_header Upgrade $http_upgrade;\n");
            out.push_str("        proxy_set_header Connection \"upgrade\";\n");
            out.push_str("    }\n");
        }
    }

    if !site.custom_directives.trim().is_empty() {
        out.push_str("\n    # Custom directives\n");
        for line in site.custom_directives.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with("include ") {
                out.push_str(&format!("    {trimmed}\n"));
            }
        }
    }
}

pub fn render_site_conf(
    site: &NginxSite,
    sites_root: &Path,
    global_sec: &NginxGlobalSecurity,
    certs_dir: &Path,
    acme_webroot: &Path,
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Managed by vPanel Official Plugin (vpanel-plugin-nginx)\n# Site ID: {} | Type: {}\n",
        site.id, site.site_type
    ));

    let slug: String = site
        .domain
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();

    if site.site_type == "load-balancer" {
        out.push_str(&format!("upstream vp_{slug} {{\n"));
        for target in site.upstream.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let clean_addr = target
                .trim_start_matches("http://")
                .trim_start_matches("https://");
            out.push_str(&format!("    server {clean_addr};\n"));
        }
        out.push_str("}\n\n");
    }

    let cert_pair = if site.ssl.enabled {
        resolve_ssl_cert_pair(certs_dir, &site.domain)
    } else {
        None
    };

    let acme_block = format!(
        "    # Let's Encrypt / ACME v2 HTTP-01 challenge webroot\n    location ^~ /.well-known/acme-challenge/ {{\n        root {};\n        default_type text/plain;\n        try_files $uri =404;\n    }}\n\n",
        acme_webroot.display()
    );

    if let Some((crt_path, key_path)) = cert_pair {
        // Port 80 block: ALWAYS serve ACME HTTP-01 challenges even when force_https redirects all other traffic
        out.push_str("server {\n");
        out.push_str("    listen 80;\n");
        out.push_str(&format!("    server_name {};\n\n", site.domain));
        out.push_str(&acme_block);
        if site.ssl.force_https {
            out.push_str("    location / {\n        return 301 https://$host$request_uri;\n    }\n");
        } else {
            push_site_locations(&mut out, site, sites_root, &slug);
        }
        out.push_str("}\n\n");

        // Port 443 TLS 1.3 / HTTP/2 block
        let tls_protocols = if global_sec.tls_min_version == "1.3" {
            "TLSv1.3"
        } else {
            "TLSv1.2 TLSv1.3"
        };
        out.push_str("server {\n");
        out.push_str("    listen 443 ssl http2;\n");
        out.push_str(&format!("    server_name {};\n\n", site.domain));
        out.push_str(&format!("    ssl_certificate {};\n", crt_path.display()));
        out.push_str(&format!("    ssl_certificate_key {};\n", key_path.display()));
        out.push_str(&format!("    ssl_protocols {tls_protocols};\n"));
        out.push_str("    ssl_prefer_server_ciphers on;\n");
        out.push_str("    ssl_session_cache shared:SSL:10m;\n");
        out.push_str("    ssl_session_timeout 10m;\n\n");
        if site.ssl.hsts {
            out.push_str("    add_header Strict-Transport-Security \"max-age=31536000; includeSubDomains\" always;\n");
        }
        push_site_locations(&mut out, site, sites_root, &slug);
        out.push_str("}\n");
    } else {
        out.push_str("server {\n");
        out.push_str("    listen 80;\n");
        out.push_str(&format!("    server_name {};\n\n", site.domain));
        out.push_str(&acme_block);
        push_site_locations(&mut out, site, sites_root, &slug);
        out.push_str("}\n");
    }

    out
}

fn scaffold_static_dir(dir: &Path, domain: &str) {
    let _ = fs::create_dir_all(dir);
    let index = dir.join("index.html");
    let index_htm = dir.join("index.htm");
    if !index.exists() && !index_htm.exists() {
        let html = format!(
            r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{domain} — Powered by vPanel Nginx Plugin</title>
  <style>
    :root {{ color-scheme: light dark; }}
    body {{ font-family: system-ui, -apple-system, sans-serif; display: grid; place-items: center; min-height: 100dvh; margin: 0; background: light-dark(#f8fafc, #09090b); color: light-dark(#0f172a, #fafafa); }}
    .card {{ max-width: 520px; padding: 2rem; border-radius: 16px; border: 1px solid light-dark(#e2e8f0, #27272a); background: light-dark(#ffffff, #111113); box-shadow: 0 10px 30px rgba(0,0,0,.08); }}
    .badge {{ display: inline-block; padding: 4px 10px; border-radius: 999px; font-size: 12px; font-weight: 600; background: rgba(16,185,129,.15); color: #10b981; }}
    code {{ font-family: ui-monospace, monospace; background: light-dark(#f1f5f9, #18181b); padding: 2px 6px; border-radius: 6px; }}
  </style>
</head>
<body>
  <main class="card">
    <span class="badge">LIVE · vPanel Nginx Sidecar v0.4.0</span>
    <h1>{domain}</h1>
    <p>Virtual host ini dibuat dan di-reload secara nyata oleh plugin resmi <code>vpanel-plugin-nginx</code> melalui Unix Domain Socket IPC.</p>
    <p style="font-size: 13px; opacity: .75;">Document root: <code>{}</code></p>
  </main>
</body>
</html>
"#,
            dir.display()
        );
        let _ = fs::write(&index, html);
    }
}

fn scaffold_static_site(sites_root: &Path, domain: &str) -> PathBuf {
    let dir = sites_root.join(domain);
    scaffold_static_dir(&dir, domain);
    dir
}

// ---------- Axum Router over Unix Domain Socket ----------

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/sites", get(list_sites_handler).post(create_site_handler))
        .route(
            "/sites/{id}",
            patch(update_site_handler).delete(delete_site_handler),
        )
        .route(
            "/sites/{id}/config",
            get(site_config_handler).put(update_site_config_handler),
        )
        .route("/sites/{id}/logs", get(site_logs_handler))
        .route("/sites/{id}/basic-auth", post(add_basic_auth_handler))
        .route(
            "/sites/{id}/basic-auth/{rule_id}",
            delete(delete_basic_auth_handler),
        )
        .route("/sites/{id}/redirects", post(add_redirect_handler))
        .route(
            "/sites/{id}/redirects/{rule_id}",
            delete(delete_redirect_handler),
        )
        .route("/security", put(update_security_handler))
        .route("/tls/check", post(check_tls_handler))
        .route("/tls/acme-wildcard", post(issue_acme_wildcard_handler))
        .route(
            "/acme/config",
            get(get_acme_config_handler).put(update_acme_config_handler),
        )
        .route("/acme/issue", post(acme_issue_handler))
        .route("/acme/renew-due", post(acme_renew_due_handler))
        .route("/reload", post(reload_handler))
        .with_state(state)
}

fn discover_external_plugin_vhosts(
    conf_dir: &Path,
    certs_dir: &Path,
    existing: &[NginxSite],
) -> Vec<NginxSite> {
    let Ok(entries) = fs::read_dir(conf_dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let (domain, managed_by) = if let Some(d) = name
            .strip_prefix("vpanel-php-")
            .and_then(|s| s.strip_suffix(".conf"))
            .map(str::trim)
            .filter(|d| !d.is_empty())
        {
            (d, "php-wordpress")
        } else if let Some(d) = name
            .strip_prefix("vpanel-tenant-")
            .and_then(|s| s.strip_suffix(".conf"))
            .map(str::trim)
            .filter(|d| !d.is_empty())
        {
            (d, "hosting-tenants")
        } else if let Some(d) = name
            .strip_prefix("vpanel-app-")
            .and_then(|s| s.strip_suffix(".conf"))
            .map(str::trim)
            .filter(|d| !d.is_empty())
        {
            (d, "git-apps")
        } else {
            continue;
        };
        if existing.iter().any(|s| s.domain.eq_ignore_ascii_case(domain)) {
            continue;
        }
        let body = fs::read_to_string(entry.path()).unwrap_or_default();
        let ssl_enabled = body.contains("listen 443 ssl");
        let hsts = body.contains("Strict-Transport-Security");
        let waf_enabled = body.contains("location = /xmlrpc.php") || body.contains("deny all;");
        let is_suspended = body.contains("return 503");
        let fpm_sock = body.lines().find_map(|l| {
            let t = l.trim();
            t.strip_prefix("fastcgi_pass ")
                .map(|rest| rest.trim_end_matches(';').trim().to_string())
        });
        let doc_root = body.lines().find_map(|l| {
            let t = l.trim();
            t.strip_prefix("root ")
                .map(|rest| rest.trim_end_matches(';').trim().to_string())
        });
        let (site_type, upstream) = match (fpm_sock, doc_root) {
            (Some(sock), Some(r)) => ("php-fpm".to_string(), format!("{sock} ({r})")),
            (Some(sock), None) => ("php-fpm".to_string(), sock),
            (None, Some(r)) => ("static".to_string(), r),
            (None, None) => ("static".to_string(), format!("/var/www/{domain}")),
        };
        let id_prefix = if managed_by == "php-wordpress" {
            "php-vhost"
        } else if managed_by == "git-apps" {
            "git-app-vhost"
        } else {
            "tenant-vhost"
        };

        let mut site = NginxSite {
            id: format!("{id_prefix}-{domain}"),
            domain: domain.to_string(),
            site_type,
            upstream,
            ssl: NginxSslConfig {
                enabled: ssl_enabled,
                provider: if ssl_enabled {
                    "custom".to_string()
                } else {
                    "none".to_string()
                },
                expires_days: if ssl_enabled { 90 } else { 0 },
                force_https: ssl_enabled,
                hsts,
                http3: false,
                issuer: None,
                tls_status: None,
                tls_error: None,
                matched_san: None,
                cert_path: None,
                checked_at: None,
            },
            security: NginxSiteSecurity {
                waf_enabled,
                rate_limit_rps: 60,
                security_headers: body.contains("X-Content-Type-Options"),
                block_bad_bots: waf_enabled,
            },
            status: if is_suspended {
                "paused".to_string()
            } else {
                "active".to_string()
            },
            traffic24h: if managed_by == "php-wordpress" {
                "PHP-FPM".to_string()
            } else {
                "Tenant".to_string()
            },
            custom_directives: String::new(),
            basic_auth: Vec::new(),
            redirects: Vec::new(),
            managed_by: Some(managed_by.to_string()),
        };
        inspect_site_tls(certs_dir, &mut site);
        found.push(site);
    }

    // Discover protected vPanel system reverse proxies (vpanel.conf, vpanel-caldav.conf,
    // vpanel-admin.conf, vpanel-portal.conf) AND external/manual Nginx vhosts in conf_dir,
    // /etc/nginx/sites-enabled, and /etc/nginx/conf.d so non-vPanel sites & Let's Encrypt certs
    // appear read-only in Sites & SSL tabs without ever overwriting manual configs.
    let mut scan_dirs = vec![conf_dir.to_path_buf()];
    if !cfg!(test) {
        for extra_dir in ["/etc/nginx/sites-enabled", "/etc/nginx/conf.d"] {
            let p = PathBuf::from(extra_dir);
            if p != conf_dir && p.is_dir() && !scan_dirs.contains(&p) {
                scan_dirs.push(p);
            }
        }
    }

    #[derive(Default)]
    struct DiscoveredVhostAgg {
        file_name: String,
        is_vpanel_core: bool,
        ssl_enabled: bool,
        hsts: bool,
        http3: bool,
        sec_headers: bool,
        proxy_pass: Option<String>,
        fastcgi_pass: Option<String>,
        doc_root: Option<String>,
        cert_path: Option<String>,
    }

    let mut external_map: std::collections::BTreeMap<String, DiscoveredVhostAgg> =
        std::collections::BTreeMap::new();

    for dir in scan_dirs {
        let Ok(dir_entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in dir_entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.starts_with('.')
                || file_name.ends_with(".bak")
                || file_name.ends_with(".disabled")
                || file_name == "default"
                || file_name == "00-vpanel-global.conf"
                || file_name.starts_with("vpanel-site-")
                || file_name.starts_with("vpanel-php-")
                || file_name.starts_with("vpanel-tenant-")
                || file_name.starts_with("vpanel-git-")
                || file_name.starts_with("vpanel-autoconfig")
                || file_name.starts_with("vpanel-mail-acme")
            {
                continue;
            }
            let Ok(body) = fs::read_to_string(&path) else {
                continue;
            };
            let is_vpanel_core = file_name.starts_with("vpanel");
            for block in extract_nginx_server_blocks(&body) {
                let Some(domain) = extract_primary_server_name(&block) else {
                    continue;
                };
                if existing.iter().any(|s| s.domain.eq_ignore_ascii_case(&domain))
                    || found.iter().any(|s| s.domain.eq_ignore_ascii_case(&domain))
                {
                    continue;
                }
                let agg = external_map.entry(domain.clone()).or_insert_with(|| {
                    DiscoveredVhostAgg {
                        file_name: file_name.clone(),
                        is_vpanel_core,
                        ..Default::default()
                    }
                });
                if is_vpanel_core {
                    agg.is_vpanel_core = true;
                }
                if block.contains("listen 443")
                    || block.contains("listen [::]:443")
                    || block.contains("ssl_certificate ")
                {
                    agg.ssl_enabled = true;
                }
                if block.contains("Strict-Transport-Security") {
                    agg.hsts = true;
                }
                if block.contains("http3") {
                    agg.http3 = true;
                }
                if block.contains("X-Content-Type-Options") || agg.hsts {
                    agg.sec_headers = true;
                }
                if agg.proxy_pass.is_none() {
                    agg.proxy_pass = extract_nginx_directive(&block, "proxy_pass");
                }
                if agg.fastcgi_pass.is_none() {
                    agg.fastcgi_pass = extract_nginx_directive(&block, "fastcgi_pass");
                }
                if agg.doc_root.is_none() {
                    agg.doc_root = extract_nginx_directive(&block, "root")
                        .filter(|r| !r.contains("vpanel-acme"));
                }
                if agg.cert_path.is_none() {
                    agg.cert_path = extract_nginx_directive(&block, "ssl_certificate");
                }
            }
        }
    }

    for (domain, agg) in external_map {
        let (site_type, upstream) = if let Some(proxy) = agg.proxy_pass {
            ("proxy".to_string(), proxy)
        } else if let Some(fpm) = agg.fastcgi_pass {
            (
                "php-fpm".to_string(),
                match agg.doc_root {
                    Some(r) => format!("{fpm} ({r})"),
                    None => fpm,
                },
            )
        } else {
            (
                "static".to_string(),
                agg.doc_root.unwrap_or_else(|| format!("/var/www/{domain}")),
            )
        };
        let is_letsencrypt = agg
            .cert_path
            .as_deref()
            .map(|p| p.contains("letsencrypt"))
            .unwrap_or(false);
        let (id_prefix, managed_by, traffic_label) = if agg.is_vpanel_core {
            let label = if domain.starts_with("panel.") {
                "vPanel Admin"
            } else if domain.starts_with("portal.") {
                "Customer Portal"
            } else if domain.starts_with("mail.") {
                "Mail / CalDAV"
            } else {
                "vPanel System"
            };
            ("vpanel-sys", "vpanel-core", label.to_string())
        } else {
            ("ext-vhost", "external", format!("External ({})", agg.file_name))
        };

        let mut site = NginxSite {
            id: format!("{id_prefix}-{domain}"),
            domain: domain.clone(),
            site_type,
            upstream,
            ssl: NginxSslConfig {
                enabled: agg.ssl_enabled,
                provider: if !agg.ssl_enabled {
                    "none".to_string()
                } else if is_letsencrypt {
                    "letsencrypt".to_string()
                } else {
                    "custom".to_string()
                },
                expires_days: if agg.ssl_enabled { 90 } else { 0 },
                force_https: agg.ssl_enabled,
                hsts: agg.hsts,
                http3: agg.http3,
                issuer: None,
                tls_status: None,
                tls_error: None,
                matched_san: None,
                cert_path: agg.cert_path,
                checked_at: None,
            },
            security: NginxSiteSecurity {
                waf_enabled: false,
                rate_limit_rps: 0,
                security_headers: agg.sec_headers,
                block_bad_bots: false,
            },
            status: "active".to_string(),
            traffic24h: traffic_label,
            custom_directives: String::new(),
            basic_auth: Vec::new(),
            redirects: Vec::new(),
            managed_by: Some(managed_by.to_string()),
        };
        inspect_site_tls(certs_dir, &mut site);
        found.push(site);
    }

    found.sort_by(|a, b| a.domain.cmp(&b.domain));
    found
}

fn extract_nginx_server_blocks(body: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut in_block = false;
    let mut depth: i32 = 0;
    let mut current = String::new();

    for raw_line in body.lines() {
        let code = raw_line.split('#').next().unwrap_or("");
        let trimmed = code.trim();
        if !in_block {
            if (trimmed == "server{" || trimmed.starts_with("server ") || trimmed == "server")
                && trimmed.contains('{')
            {
                in_block = true;
                depth = 0;
                current.clear();
            } else {
                continue;
            }
        }
        if in_block {
            current.push_str(raw_line);
            current.push('\n');
            for ch in code.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                }
            }
            if depth <= 0 {
                in_block = false;
                blocks.push(current.clone());
                current.clear();
            }
        }
    }
    blocks
}

fn extract_primary_server_name(block: &str) -> Option<String> {
    for raw in block.lines() {
        let t = raw.split('#').next().unwrap_or("").trim();
        if let Some(rest) = t.strip_prefix("server_name ") {
            for token in rest.trim_end_matches(';').split_whitespace() {
                let d = token.trim().trim_end_matches(';').to_lowercase();
                if d.is_empty()
                    || d == "_"
                    || d == "localhost"
                    || d.starts_with('~')
                    || d.starts_with('*')
                    || !d.contains('.')
                {
                    continue;
                }
                return Some(d);
            }
        }
    }
    None
}

fn extract_nginx_directive(block: &str, key: &str) -> Option<String> {
    let prefix = format!("{key} ");
    for raw in block.lines() {
        let t = raw.split('#').next().unwrap_or("").trim();
        if let Some(rest) = t.strip_prefix(&prefix) {
            let val = rest
                .trim_end_matches(';')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

async fn health_handler(State(state): State<AppState>) -> Json<HealthReply> {
    let owned = state.inner.read().map(|g| g.sites.clone()).unwrap_or_default();
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &owned);
    let count = owned.len() + extra.len();
    let nginx_installed = if state.skip_nginx_exec {
        false
    } else {
        nginx_binary_exists().await
    };
    Json(HealthReply {
        ok: true,
        plugin: "nginx-proxy".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        nginx_installed,
        sites_count: count,
        conf_dir: state.conf_dir.display().to_string(),
    })
}

async fn state_handler(State(state): State<AppState>) -> Json<NginxStateData> {
    let mut data = state
        .inner
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    for site in &mut data.sites {
        inspect_site_tls(&state.certs_dir, site);
    }
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &data.sites);
    data.sites.extend(extra);
    Json(data)
}

async fn list_sites_handler(State(state): State<AppState>) -> Json<Vec<NginxSite>> {
    let mut sites = state
        .inner
        .read()
        .map(|g| g.sites.clone())
        .unwrap_or_default();
    for site in &mut sites {
        inspect_site_tls(&state.certs_dir, site);
    }
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &sites);
    sites.extend(extra);
    Json(sites)
}

async fn check_tls_handler(State(state): State<AppState>) -> Json<NginxStateData> {
    let mut data = state
        .inner
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    for site in &mut data.sites {
        inspect_site_tls(&state.certs_dir, site);
    }
    if let Ok(mut guard) = state.inner.write() {
        guard.sites = data.sites.clone();
    }
    state.persist();
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &data.sites);
    data.sites.extend(extra);
    Json(data)
}

async fn create_site_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateSiteRequest>,
) -> Response {
    let domain = match validate_domain(&req.domain) {
        Ok(d) => d,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiError {
                    ok: false,
                    message: msg.to_string(),
                }),
            )
                .into_response();
        }
    };

    let site_type = match req.site_type.as_str() {
        "static" | "reverse-proxy" | "load-balancer" => req.site_type.clone(),
        _ => "reverse-proxy".to_string(),
    };

    let upstream = if site_type == "static" {
        let provided = req.upstream.as_deref().unwrap_or("").trim();
        if provided.starts_with('/') && validate_upstream(provided).is_ok() {
            scaffold_static_dir(Path::new(provided), &domain);
            provided.to_string()
        } else {
            scaffold_static_site(&state.sites_root, &domain)
                .display()
                .to_string()
        }
    } else {
        match validate_upstream(req.upstream.as_deref().unwrap_or("127.0.0.1:3000")) {
            Ok(u) => u,
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ApiError {
                        ok: false,
                        message: msg.to_string(),
                    }),
                )
                    .into_response();
            }
        }
    };

    let default_rps = state
        .inner
        .read()
        .map(|g| g.global_security.default_rate_limit_rps)
        .unwrap_or(60);

    // Reject duplicate domain
    if state
        .inner
        .read()
        .map(|g| g.sites.iter().any(|s| s.domain == domain))
        .unwrap_or(false)
    {
        return (
            StatusCode::CONFLICT,
            Json(ApiError {
                ok: false,
                message: format!("Virtual host '{domain}' already exists"),
            }),
        )
            .into_response();
    }

    let mut site = NginxSite {
        id: format!("nx-{}", Utc::now().timestamp_millis()),
        domain: domain.clone(),
        site_type,
        upstream,
        ssl: NginxSslConfig {
            enabled: req.auto_ssl,
            provider: if req.auto_ssl {
                "letsencrypt".to_string()
            } else {
                "none".to_string()
            },
            expires_days: if req.auto_ssl { 90 } else { 0 },
            force_https: req.auto_ssl,
            hsts: req.auto_ssl,
            http3: req.auto_ssl,
            issuer: None,
            tls_status: None,
            tls_error: None,
            matched_san: None,
            cert_path: None,
            checked_at: None,
        },
        security: NginxSiteSecurity {
            waf_enabled: req.waf_enabled,
            rate_limit_rps: default_rps,
            security_headers: true,
            block_bad_bots: true,
        },
        status: "active".to_string(),
        traffic24h: "0 B".to_string(),
        custom_directives: String::new(),
        basic_auth: Vec::new(),
        redirects: Vec::new(),
        managed_by: None,
    };
    inspect_site_tls(&state.certs_dir, &mut site);

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&domain);
    let conf_body = render_site_conf(
        &site,
        &state.sites_root,
        &global_sec,
        &state.certs_dir,
        &state.acme_webroot,
    );
    if let Err(err) = fs::write(&conf_path, &conf_body) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                ok: false,
                message: format!("Failed writing {}: {err}", conf_path.display()),
            }),
        )
            .into_response();
    }

    if let Err(err) = state.test_and_reload_nginx().await {
        let _ = fs::remove_file(&conf_path);
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError {
                ok: false,
                message: err,
            }),
        )
            .into_response();
    }

    if let Ok(mut guard) = state.inner.write() {
        guard.sites.insert(0, site.clone());
    }
    state.append_log(&domain, "DEPLOY", "/", 200, "access", "Virtual host deployed & nginx reloaded");
    state.persist();

    (StatusCode::CREATED, Json(site)).into_response()
}

async fn update_site_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateSiteRequest>,
) -> Response {
    let existing = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());

    let Some(mut updated) = existing else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Nginx site '{id}' not found"),
            }),
        )
            .into_response();
    };

    if let Some(t) = req.site_type {
        updated.site_type = t;
    }
    if let Some(u) = req.upstream {
        match validate_upstream(&u) {
            Ok(valid) => updated.upstream = valid,
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ApiError {
                        ok: false,
                        message: msg.to_string(),
                    }),
                )
                    .into_response();
            }
        }
    }
    if let Some(ssl) = req.ssl {
        updated.ssl = ssl;
    }
    if let Some(sec) = req.security {
        updated.security = sec;
    }
    if let Some(st) = req.status {
        updated.status = st;
    }
    if let Some(cd) = req.custom_directives {
        updated.custom_directives = cd;
    }

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&updated.domain);
    let backup = fs::read_to_string(&conf_path).ok();
    let conf_body = render_site_conf(
        &updated,
        &state.sites_root,
        &global_sec,
        &state.certs_dir,
        &state.acme_webroot,
    );
    if let Err(err) = fs::write(&conf_path, &conf_body) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                ok: false,
                message: format!("Failed updating config: {err}"),
            }),
        )
            .into_response();
    }

    if let Err(err) = state.test_and_reload_nginx().await {
        if let Some(prev) = backup {
            let _ = fs::write(&conf_path, prev);
        }
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError {
                ok: false,
                message: err,
            }),
        )
            .into_response();
    }

    if let Ok(mut guard) = state.inner.write() {
        for s in &mut guard.sites {
            if s.id == updated.id {
                *s = updated.clone();
            }
        }
    }
    state.append_log(
        &updated.domain,
        "UPDATE",
        "/",
        200,
        "access",
        "Site configuration updated & nginx reloaded",
    );
    state.persist();

    (StatusCode::OK, Json(updated)).into_response()
}

async fn delete_site_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if id.starts_with("php-vhost-") {
        return (
            StatusCode::CONFLICT,
            Json(ApiError {
                ok: false,
                message: "This vhost is managed by PHP & WordPress Toolkit — remove it from /plugins/php-wordpress.".to_string(),
            }),
        )
            .into_response();
    }
    if id.starts_with("tenant-vhost-") {
        return (
            StatusCode::CONFLICT,
            Json(ApiError {
                ok: false,
                message: "This vhost is managed by Multi-Tenant Hosting — manage or remove it from /plugins/hosting-tenants.".to_string(),
            }),
        )
            .into_response();
    }
    let removed = state.inner.write().ok().and_then(|mut g| {
        let pos = g.sites.iter().position(|s| s.id == id || s.domain == id)?;
        Some(g.sites.remove(pos))
    });

    let Some(site) = removed else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Nginx site '{id}' not found"),
            }),
        )
            .into_response();
    };

    let conf_path = state.conf_file_for(&site.domain);
    let _ = fs::remove_file(&conf_path);
    let msg = match state.test_and_reload_nginx().await {
        Ok(m) => m,
        Err(e) => e,
    };
    state.append_log(&site.domain, "DELETE", "/", 200, "access", &msg);
    state.persist();

    Json(serde_json::json!({
        "ok": true,
        "domain": site.domain,
        "message": format!("Removed {} ({})", site.domain, msg)
    }))
    .into_response()
}

async fn site_config_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let site = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(site) = site else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Site '{id}' not found"),
            }),
        )
            .into_response();
    };

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&site.domain);
    let config = fs::read_to_string(&conf_path).unwrap_or_else(|_| {
        render_site_conf(
            &site,
            &state.sites_root,
            &global_sec,
            &state.certs_dir,
            &state.acme_webroot,
        )
    });
    Json(serde_json::json!({
        "domain": site.domain,
        "path": conf_path.display().to_string(),
        "config": config
    }))
    .into_response()
}

#[derive(Deserialize)]
struct UpdateRawConfigRequest {
    config: String,
}

async fn update_site_config_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateRawConfigRequest>,
) -> Response {
    let site = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(site) = site else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Site '{id}' not found"),
            }),
        )
            .into_response();
    };

    if req.config.trim().is_empty() || req.config.len() > 131_072 || req.config.contains('\0') {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "Nginx vhost config must be non-empty UTF-8 under 128 KB".to_string(),
            }),
        )
            .into_response();
    }

    let conf_path = state.conf_file_for(&site.domain);
    let backup = fs::read_to_string(&conf_path).ok();
    if let Err(err) = fs::write(&conf_path, &req.config) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                ok: false,
                message: format!("Failed writing vhost config: {err}"),
            }),
        )
            .into_response();
    }

    if let Err(err) = state.test_and_reload_nginx().await {
        if let Some(prev) = backup {
            let _ = fs::write(&conf_path, prev);
        }
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError {
                ok: false,
                message: format!("nginx -t failed (rolled back): {err}"),
            }),
        )
            .into_response();
    }

    state.append_log(
        &site.domain,
        "CONFIG",
        "/",
        200,
        "access",
        "Saved raw Nginx vhost config (nginx -t passed & reloaded)",
    );
    state.persist();

    Json(serde_json::json!({
        "ok": true,
        "domain": site.domain,
        "path": conf_path.display().to_string(),
        "message": format!("Saved raw vhost config for {} (nginx -t passed & reloaded)", site.domain)
    }))
    .into_response()
}

fn read_tail_matching(path: &str, needle: &str, limit: usize) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lower = needle.to_lowercase();
    let matched: Vec<String> = raw
        .lines()
        .rev()
        .filter(|l| !l.trim().is_empty() && l.to_lowercase().contains(&lower))
        .take(limit)
        .map(|s| s.to_string())
        .collect();
    if !matched.is_empty() {
        return matched;
    }
    raw.lines()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(limit.min(20))
        .map(|s| s.to_string())
        .collect()
}

async fn site_logs_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let site = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(site) = site else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Site '{id}' not found"),
            }),
        )
            .into_response();
    };

    let access_lines = read_tail_matching("/var/log/nginx/access.log", &site.domain, 80);
    let error_lines = read_tail_matching("/var/log/nginx/error.log", &site.domain, 80);

    Json(serde_json::json!({
        "ok": true,
        "domain": site.domain,
        "accessLines": access_lines,
        "errorLines": error_lines
    }))
    .into_response()
}

fn validate_nginx_path(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('/')
        || trimmed.len() > 200
        || trimmed.contains("..")
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, ';' | '{' | '}' | '"' | '\'' | '\\' | '\0'))
    {
        return Err("Path must start with '/' and contain no whitespace or Nginx metacharacters");
    }
    Ok(trimmed.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddBasicAuthRequest {
    path: String,
    realm: Option<String>,
    username: String,
    password: String,
}

async fn add_basic_auth_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<AddBasicAuthRequest>,
) -> Response {
    let path = match validate_nginx_path(&req.path) {
        Ok(p) => p,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: msg.into() }))
                .into_response()
        }
    };
    let username = req.username.trim().to_string();
    if username.is_empty()
        || username.len() > 64
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError { ok: false, message: "Username must be alphanumeric (._-)".into() }),
        )
            .into_response();
    }
    if req.password.len() < 6 || req.password.contains('\n') || req.password.contains('\0') {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError { ok: false, message: "Password must be at least 6 characters".into() }),
        )
            .into_response();
    }

    let existing = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(mut updated) = existing else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError { ok: false, message: format!("Site '{id}' not found") }),
        )
            .into_response();
    };

    // Hash password with OpenSSL SHA-512 crypt (`openssl passwd -6`) — natively accepted by Nginx
    let hash_out = Command::new("openssl")
        .args(["passwd", "-6", &req.password])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await;
    let hashed = match hash_out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiError { ok: false, message: "openssl passwd -6 unavailable".into() }),
            )
                .into_response()
        }
    };

    let rule_id = format!("ba-{}", Utc::now().timestamp_millis());
    let htpasswd_dir = state.data_dir.join("htpasswd");
    let _ = fs::create_dir_all(&htpasswd_dir);
    let _ = fs::set_permissions(&htpasswd_dir, fs::Permissions::from_mode(0o755));
    let htpasswd_file = htpasswd_dir.join(format!("{}-{rule_id}.htpasswd", updated.domain));
    if let Err(e) = fs::write(&htpasswd_file, format!("{username}:{hashed}\n")) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError { ok: false, message: format!("Failed writing htpasswd: {e}") }),
        )
            .into_response();
    }
    let _ = fs::set_permissions(&htpasswd_file, fs::Permissions::from_mode(0o644));

    let rule = NginxBasicAuthRule {
        id: rule_id,
        path,
        realm: req
            .realm
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Restricted Area")
            .to_string(),
        username,
        htpasswd_path: htpasswd_file.display().to_string(),
    };
    updated.basic_auth.push(rule.clone());

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&updated.domain);
    let backup = fs::read_to_string(&conf_path).ok();
    let conf_body = render_site_conf(
        &updated,
        &state.sites_root,
        &global_sec,
        &state.certs_dir,
        &state.acme_webroot,
    );
    let _ = fs::write(&conf_path, &conf_body);
    if let Err(err) = state.test_and_reload_nginx().await {
        if let Some(prev) = backup {
            let _ = fs::write(&conf_path, prev);
        }
        let _ = fs::remove_file(&htpasswd_file);
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError { ok: false, message: err }),
        )
            .into_response();
    }

    if let Ok(mut guard) = state.inner.write() {
        for s in &mut guard.sites {
            if s.id == updated.id {
                *s = updated.clone();
            }
        }
    }
    state.append_log(
        &updated.domain,
        "AUTH",
        &rule.path,
        200,
        "waf",
        &format!("Added HTTP Basic Auth for '{}' (user {})", rule.path, rule.username),
    );
    state.persist();

    (StatusCode::CREATED, Json(serde_json::json!({ "ok": true, "rule": rule, "site": updated }))).into_response()
}

async fn delete_basic_auth_handler(
    State(state): State<AppState>,
    AxumPath((id, rule_id)): AxumPath<(String, String)>,
) -> Response {
    let existing = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(mut updated) = existing else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError { ok: false, message: format!("Site '{id}' not found") }),
        )
            .into_response();
    };
    let removed = updated
        .basic_auth
        .iter()
        .find(|r| r.id == rule_id)
        .cloned();
    updated.basic_auth.retain(|r| r.id != rule_id);
    if let Some(r) = removed {
        let _ = fs::remove_file(&r.htpasswd_path);
    }

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&updated.domain);
    let _ = fs::write(
        &conf_path,
        render_site_conf(
            &updated,
            &state.sites_root,
            &global_sec,
            &state.certs_dir,
            &state.acme_webroot,
        ),
    );
    let _ = state.test_and_reload_nginx().await;
    if let Ok(mut guard) = state.inner.write() {
        for s in &mut guard.sites {
            if s.id == updated.id {
                *s = updated.clone();
            }
        }
    }
    state.persist();
    Json(serde_json::json!({ "ok": true, "site": updated })).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddRedirectRequest {
    from_path: String,
    to_url: String,
    status_code: Option<u16>,
    #[serde(default = "default_true")]
    preserve_query: bool,
}

async fn add_redirect_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<AddRedirectRequest>,
) -> Response {
    let from_path = match validate_nginx_path(&req.from_path) {
        Ok(p) => p,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: msg.into() }))
                .into_response()
        }
    };
    let to_url = req.to_url.trim().to_string();
    let valid_target = (to_url.starts_with('/')
        || to_url.starts_with("http://")
        || to_url.starts_with("https://"))
        && to_url.len() <= 512
        && !to_url
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, ';' | '{' | '}' | '"' | '\'' | '\0'));
    if !valid_target {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "Redirect target must start with '/', 'http://', or 'https://'".into(),
            }),
        )
            .into_response();
    }
    let code = req.status_code.unwrap_or(301);
    if !matches!(code, 301 | 302 | 307 | 308) {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError { ok: false, message: "Status code must be 301, 302, 307, or 308".into() }),
        )
            .into_response();
    }

    let existing = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(mut updated) = existing else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError { ok: false, message: format!("Site '{id}' not found") }),
        )
            .into_response();
    };

    let rule = NginxRedirectRule {
        id: format!("rd-{}", Utc::now().timestamp_millis()),
        from_path,
        to_url,
        status_code: code,
        preserve_query: req.preserve_query,
    };
    updated.redirects.push(rule.clone());

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&updated.domain);
    let backup = fs::read_to_string(&conf_path).ok();
    let _ = fs::write(
        &conf_path,
        render_site_conf(
            &updated,
            &state.sites_root,
            &global_sec,
            &state.certs_dir,
            &state.acme_webroot,
        ),
    );
    if let Err(err) = state.test_and_reload_nginx().await {
        if let Some(prev) = backup {
            let _ = fs::write(&conf_path, prev);
        }
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError { ok: false, message: err }),
        )
            .into_response();
    }

    if let Ok(mut guard) = state.inner.write() {
        for s in &mut guard.sites {
            if s.id == updated.id {
                *s = updated.clone();
            }
        }
    }
    state.append_log(
        &updated.domain,
        "REDIRECT",
        &rule.from_path,
        code,
        "access",
        &format!("Added HTTP {code} redirect {} -> {}", rule.from_path, rule.to_url),
    );
    state.persist();
    (StatusCode::CREATED, Json(serde_json::json!({ "ok": true, "rule": rule, "site": updated }))).into_response()
}

async fn delete_redirect_handler(
    State(state): State<AppState>,
    AxumPath((id, rule_id)): AxumPath<(String, String)>,
) -> Response {
    let existing = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.sites.iter().find(|s| s.id == id || s.domain == id).cloned());
    let Some(mut updated) = existing else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError { ok: false, message: format!("Site '{id}' not found") }),
        )
            .into_response();
    };
    updated.redirects.retain(|r| r.id != rule_id);
    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&updated.domain);
    let _ = fs::write(
        &conf_path,
        render_site_conf(
            &updated,
            &state.sites_root,
            &global_sec,
            &state.certs_dir,
            &state.acme_webroot,
        ),
    );
    let _ = state.test_and_reload_nginx().await;
    if let Ok(mut guard) = state.inner.write() {
        for s in &mut guard.sites {
            if s.id == updated.id {
                *s = updated.clone();
            }
        }
    }
    state.persist();
    Json(serde_json::json!({ "ok": true, "site": updated })).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IssueAcmeWildcardRequest {
    domain: String,
    provider: String, // "cloudflare" | "powerdns-local" | "manual"
    email: Option<String>,
    api_token: Option<String>,
    #[serde(default)]
    staging: bool,
}

async fn issue_acme_wildcard_handler(
    State(state): State<AppState>,
    Json(req): Json<IssueAcmeWildcardRequest>,
) -> Response {
    let base_domain = match validate_domain(&req.domain.trim_start_matches("*.")) {
        Ok(d) => d,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiError { ok: false, message: msg.into() }))
                .into_response()
        }
    };
    let provider = req.provider.trim().to_lowercase();
    if !matches!(provider.as_str(), "cloudflare" | "powerdns-local" | "manual") {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "provider must be cloudflare, powerdns-local, or manual".into(),
            }),
        )
            .into_response();
    }

    let acme_dir = state.data_dir.join("acme");
    let _ = fs::create_dir_all(&acme_dir);
    let _ = fs::set_permissions(&acme_dir, fs::Permissions::from_mode(0o700));

    if let Some(tok) = req.api_token.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let cred_path = acme_dir.join(format!("{base_domain}.ini"));
        let _ = fs::write(&cred_path, format!("dns_cloudflare_api_token = {tok}\n"));
        let _ = fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o600));
    }

    // Target writable certs directory (prefer certs_dir if writable, else data_dir/certs)
    let local_certs_dir = state.data_dir.join("certs");
    let _ = fs::create_dir_all(&local_certs_dir);
    let target_dir = if fs::write(state.certs_dir.join(".vpanel-rw-test"), b"").is_ok() {
        let _ = fs::remove_file(state.certs_dir.join(".vpanel-rw-test"));
        state.certs_dir.clone()
    } else {
        local_certs_dir.clone()
    };

    let crt_path = target_dir.join(format!("{base_domain}.crt"));
    let key_path = target_dir.join(format!("{base_domain}.key"));

    let certbot_available = Command::new("certbot")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);

    let mode = if certbot_available
        && provider == "cloudflare"
        && !base_domain.ends_with(".test")
        && !base_domain.ends_with(".local")
        && acme_dir.join(format!("{base_domain}.ini")).is_file()
    {
        let email = req
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| s.contains('@'))
            .unwrap_or("admin@localhost");
        let mut args = vec![
            "certonly".to_string(),
            "--dns-cloudflare".to_string(),
            "--dns-cloudflare-credentials".to_string(),
            acme_dir.join(format!("{base_domain}.ini")).display().to_string(),
            "-d".to_string(),
            base_domain.clone(),
            "-d".to_string(),
            format!("*.{base_domain}"),
            "--non-interactive".to_string(),
            "--agree-tos".to_string(),
            "-m".to_string(),
            email.to_string(),
        ];
        if req.staging {
            args.push("--staging".to_string());
        }
        let out = Command::new("certbot").args(&args).output().await;
        match out {
            Ok(o) if o.status.success() => {
                let le_dir = PathBuf::from("/etc/letsencrypt/live").join(&base_domain);
                let _ = fs::copy(le_dir.join("fullchain.pem"), &crt_path);
                let _ = fs::copy(le_dir.join("privkey.pem"), &key_path);
                let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
                "certbot-acme-dns01"
            }
            Ok(o) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(ApiError {
                        ok: false,
                        message: format!(
                            "certbot DNS-01 failed: {}",
                            String::from_utf8_lossy(&o.stderr).trim()
                        ),
                    }),
                )
                    .into_response();
            }
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiError { ok: false, message: format!("certbot spawn error: {e}") }),
                )
                    .into_response();
            }
        }
    } else {
        // Real OpenSSL ECDSA P-256 Wildcard Certificate (`DNS:domain,DNS:*.domain`) for local/sandbox/private PKI
        let san_ext = format!("subjectAltName=DNS:{base_domain},DNS:*.{base_domain}");
        let out = Command::new("openssl")
            .args([
                "req",
                "-x509",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:prime256v1",
                "-nodes",
                "-keyout",
                key_path.to_str().unwrap_or_default(),
                "-out",
                crt_path.to_str().unwrap_or_default(),
                "-days",
                "90",
                "-subj",
                &format!("/CN=*.{base_domain}/O=vPanel ACME DNS-01 ({provider})"),
                "-addext",
                &san_ext,
            ])
            .output()
            .await;
        match out {
            Ok(o) if o.status.success() => {
                let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
                "openssl-ecdsa-wildcard"
            }
            Ok(o) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiError {
                        ok: false,
                        message: format!("openssl wildcard failed: {}", String::from_utf8_lossy(&o.stderr)),
                    }),
                )
                    .into_response();
            }
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiError { ok: false, message: format!("openssl failed: {e}") }),
                )
                    .into_response();
            }
        }
    };

    // Re-render any site matching base_domain or *.base_domain & reload Nginx
    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let matching_sites: Vec<NginxSite> = state
        .inner
        .read()
        .map(|g| {
            g.sites
                .iter()
                .filter(|s| s.domain == base_domain || s.domain.ends_with(&format!(".{base_domain}")))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for s in &matching_sites {
        let mut copy = s.clone();
        copy.ssl.enabled = true;
        let conf_body = render_site_conf(
            &copy,
            &state.sites_root,
            &global_sec,
            &target_dir,
            &state.acme_webroot,
        );
        let _ = fs::write(state.conf_file_for(&copy.domain), conf_body);
    }
    let _ = state.test_and_reload_nginx().await;

    // Refresh X.509 TLS inspector for matching sites
    let mut updated_sites = Vec::new();
    for mut s in matching_sites {
        s.ssl.enabled = true;
        inspect_site_tls(&target_dir, &mut s);
        updated_sites.push(s);
    }
    if let Ok(mut guard) = state.inner.write() {
        for u in &updated_sites {
            if let Some(slot) = guard.sites.iter_mut().find(|s| s.id == u.id) {
                *slot = u.clone();
            }
        }
    }
    state.append_log(
        &format!("*.{base_domain}"),
        "ACME",
        "/tls/acme-wildcard",
        200,
        "access",
        &format!("Issued wildcard TLS cert for *.{base_domain} ({mode})"),
    );
    state.persist();

    let dns_challenge_name = format!("_acme-challenge.{base_domain}");
    Json(serde_json::json!({
        "ok": true,
        "domain": base_domain,
        "wildcard": format!("*.{base_domain}"),
        "provider": provider,
        "mode": mode,
        "certPath": crt_path.display().to_string(),
        "dnsChallengeTxt": dns_challenge_name,
        "message": format!("Issued wildcard TLS certificate for {base_domain} & *.{base_domain} ({mode})")
    }))
    .into_response()
}

// ---------- Batch 3: Production ACME v2 Auto-SSL Engine (HTTP-01 Webroot + Cloudflare DNS-01 + Auto-Renew) ----------

fn is_local_sandbox_domain(domain: &str) -> bool {
    let lower = domain.trim().to_ascii_lowercase();
    lower.ends_with(".test")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower.ends_with(".localhost")
        || lower == "localhost"
}

async fn binary_available(bin: &str, arg: &str) -> bool {
    Command::new(bin)
        .arg(arg)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
}

async fn sync_mail_daemons_if_enabled(state: &AppState) {
    if state.skip_nginx_exec {
        return;
    }
    let sync_mail = state
        .inner
        .read()
        .map(|g| g.acme.sync_mail_tls)
        .unwrap_or(false);
    if !sync_mail {
        return;
    }
    let _ = Command::new("postfix")
        .arg("reload")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
    let _ = Command::new("doveadm")
        .arg("reload")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

fn collect_due_domains(state: &AppState, renew_before_days: u32) -> Vec<String> {
    let mut sites = state
        .inner
        .read()
        .map(|g| g.sites.clone())
        .unwrap_or_default();
    for s in &mut sites {
        inspect_site_tls(&state.certs_dir, s);
    }
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &sites);
    sites.extend(extra);
    sites
        .into_iter()
        .filter(|s| {
            s.ssl.enabled
                && (s.ssl.expires_days <= renew_before_days
                    || matches!(
                        s.ssl.tls_status.as_deref(),
                        Some("expired" | "expiring" | "san-mismatch" | "missing-cert")
                    ))
        })
        .map(|s| s.domain)
        .collect()
}

async fn build_acme_config_view(state: &AppState) -> AcmeConfigView {
    let config = state
        .inner
        .read()
        .map(|g| g.acme.clone())
        .unwrap_or_default();
    let due_domains = collect_due_domains(state, config.renew_before_days);
    let (certbot_available, acme_sh_available) = if state.skip_nginx_exec {
        (false, false)
    } else {
        (
            binary_available("certbot", "--version").await,
            binary_available("acme.sh", "--version").await,
        )
    };
    AcmeConfigView {
        config,
        has_cloudflare_token: state.has_cloudflare_token(),
        acme_webroot: state.acme_webroot.display().to_string(),
        certbot_available,
        acme_sh_available,
        due_domains,
    }
}

async fn get_acme_config_handler(State(state): State<AppState>) -> Json<AcmeConfigView> {
    Json(build_acme_config_view(&state).await)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateAcmeConfigRequest {
    email: Option<String>,
    staging: Option<bool>,
    preferred_challenge: Option<String>,
    auto_renew_enabled: Option<bool>,
    renew_before_days: Option<u32>,
    sync_mail_tls: Option<bool>,
    cloudflare_api_token: Option<String>,
    #[serde(default)]
    clear_cloudflare_token: bool,
}

async fn update_acme_config_handler(
    State(state): State<AppState>,
    Json(req): Json<UpdateAcmeConfigRequest>,
) -> Response {
    if let Some(ref email) = req.email {
        let trimmed = email.trim();
        if !trimmed.is_empty() && (!trimmed.contains('@') || trimmed.len() > 160) {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiError {
                    ok: false,
                    message: "Invalid ACME contact email address".into(),
                }),
            )
                .into_response();
        }
    }
    if let Some(ref ch) = req.preferred_challenge {
        if !matches!(ch.as_str(), "http-01" | "dns-01-cloudflare") {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiError {
                    ok: false,
                    message: "preferredChallenge must be 'http-01' or 'dns-01-cloudflare'".into(),
                }),
            )
                .into_response();
        }
    }

    let acme_dir = state.data_dir.join("acme");
    let _ = fs::create_dir_all(&acme_dir);
    let _ = fs::set_permissions(&acme_dir, fs::Permissions::from_mode(0o700));
    let cf_cred = state.cloudflare_cred_file();

    if req.clear_cloudflare_token {
        let _ = fs::remove_file(&cf_cred);
    } else if let Some(tok) = req
        .cloudflare_api_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if tok.contains('\n') || tok.contains('\r') || tok.len() > 256 {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiError {
                    ok: false,
                    message: "Invalid Cloudflare API token format".into(),
                }),
            )
                .into_response();
        }
        if let Err(e) = fs::write(&cf_cred, format!("dns_cloudflare_api_token = {tok}\n")) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiError {
                    ok: false,
                    message: format!("Failed saving Cloudflare credentials: {e}"),
                }),
            )
                .into_response();
        }
        let _ = fs::set_permissions(&cf_cred, fs::Permissions::from_mode(0o600));
    }

    if let Ok(mut guard) = state.inner.write() {
        if let Some(email) = req.email {
            guard.acme.email = email.trim().to_string();
        }
        if let Some(staging) = req.staging {
            guard.acme.staging = staging;
        }
        if let Some(ch) = req.preferred_challenge {
            guard.acme.preferred_challenge = ch;
        }
        if let Some(auto) = req.auto_renew_enabled {
            guard.acme.auto_renew_enabled = auto;
        }
        if let Some(days) = req.renew_before_days {
            guard.acme.renew_before_days = days.clamp(7, 60);
        }
        if let Some(sync) = req.sync_mail_tls {
            guard.acme.sync_mail_tls = sync;
        }
    }
    state.append_log(
        "*",
        "ACME",
        "/acme/config",
        200,
        "access",
        "Updated ACME v2 Auto-SSL policy",
    );
    state.persist();
    let view = build_acme_config_view(&state).await;
    Json(serde_json::json!({
        "ok": true,
        "message": "ACME v2 Auto-SSL policy saved",
        "config": view
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcmeIssueRequest {
    domain: String,
    /// "http-01" | "dns-01-cloudflare" | "local-pki"
    challenge: Option<String>,
    #[serde(default)]
    wildcard: bool,
    staging: Option<bool>,
    email: Option<String>,
    cloudflare_api_token: Option<String>,
}

async fn issue_cert_for_domain(
    state: &AppState,
    raw_domain: &str,
    challenge_override: Option<&str>,
    wildcard: bool,
    staging_override: Option<bool>,
    email_override: Option<&str>,
    token_override: Option<&str>,
) -> Result<(String, String, PathBuf), (StatusCode, String)> {
    let base_domain = validate_domain(raw_domain.trim_start_matches("*."))
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let acme_cfg = state
        .inner
        .read()
        .map(|g| g.acme.clone())
        .unwrap_or_default();
    let challenge = challenge_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&acme_cfg.preferred_challenge)
        .to_ascii_lowercase();
    let staging = staging_override.unwrap_or(acme_cfg.staging);
    let email = email_override
        .map(str::trim)
        .filter(|s| s.contains('@'))
        .or_else(|| {
            if acme_cfg.email.contains('@') {
                Some(acme_cfg.email.as_str())
            } else {
                None
            }
        })
        .unwrap_or("admin@localhost")
        .to_string();

    let acme_dir = state.data_dir.join("acme");
    let _ = fs::create_dir_all(&acme_dir);
    let _ = fs::set_permissions(&acme_dir, fs::Permissions::from_mode(0o700));
    let _ = fs::create_dir_all(state.acme_webroot.join(".well-known/acme-challenge"));

    let target_dir = if fs::write(state.certs_dir.join(".vpanel-rw-test"), b"").is_ok() {
        let _ = fs::remove_file(state.certs_dir.join(".vpanel-rw-test"));
        state.certs_dir.clone()
    } else {
        let fallback = state.data_dir.join("certs");
        let _ = fs::create_dir_all(&fallback);
        fallback
    };

    let crt_path = target_dir.join(format!("{base_domain}.crt"));
    let key_path = target_dir.join(format!("{base_domain}.key"));

    let mode: String = if challenge == "local-pki" || is_local_sandbox_domain(&base_domain) {
        let san_ext = if wildcard {
            format!("subjectAltName=DNS:{base_domain},DNS:*.{base_domain}")
        } else {
            format!("subjectAltName=DNS:{base_domain}")
        };
        let cn = if wildcard {
            format!("*.{base_domain}")
        } else {
            base_domain.clone()
        };
        let out = Command::new("openssl")
            .args([
                "req",
                "-x509",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:prime256v1",
                "-nodes",
                "-keyout",
                key_path.to_str().unwrap_or_default(),
                "-out",
                crt_path.to_str().unwrap_or_default(),
                "-days",
                "90",
                "-subj",
                &format!("/CN={cn}/O=vPanel Local ECDSA PKI"),
                "-addext",
                &san_ext,
            ])
            .output()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("openssl failed: {e}")))?;
        if !out.status.success() {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                format!(
                    "openssl cert generation failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
            ));
        }
        let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
        if wildcard {
            "local-ecdsa-wildcard".to_string()
        } else {
            "local-ecdsa-pki".to_string()
        }
    } else if challenge == "dns-01-cloudflare" {
        let cred_file = if let Some(tok) = token_override.map(str::trim).filter(|s| !s.is_empty()) {
            let p = acme_dir.join(format!("{base_domain}.ini"));
            let _ = fs::write(&p, format!("dns_cloudflare_api_token = {tok}\n"));
            let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o600));
            p
        } else if state.cloudflare_cred_file().is_file() {
            state.cloudflare_cred_file()
        } else {
            return Err((
                StatusCode::BAD_REQUEST,
                "Cloudflare DNS-01 requires an API token (save in ACME Policy or pass cloudflareApiToken)".into(),
            ));
        };
        if !binary_available("certbot", "--version").await {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                "certbot is not installed on host. Run: apt-get install -y certbot python3-certbot-dns-cloudflare".into(),
            ));
        }
        let mut args = vec![
            "certonly".to_string(),
            "--dns-cloudflare".to_string(),
            "--dns-cloudflare-credentials".to_string(),
            cred_file.display().to_string(),
            "--key-type".to_string(),
            "ecdsa".to_string(),
            "--non-interactive".to_string(),
            "--agree-tos".to_string(),
            "-m".to_string(),
            email,
            "-d".to_string(),
            base_domain.clone(),
        ];
        if wildcard {
            args.push("-d".to_string());
            args.push(format!("*.{base_domain}"));
        }
        if staging {
            args.push("--staging".to_string());
        }
        let out = Command::new("certbot")
            .args(&args)
            .output()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("certbot spawn error: {e}")))?;
        if !out.status.success() {
            return Err((
                StatusCode::BAD_GATEWAY,
                format!(
                    "ACME DNS-01 failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
            ));
        }
        let le_dir = PathBuf::from("/etc/letsencrypt/live").join(&base_domain);
        let _ = fs::copy(le_dir.join("fullchain.pem"), &crt_path);
        let _ = fs::copy(le_dir.join("privkey.pem"), &key_path);
        let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
        if staging {
            "letsencrypt-staging-dns01".to_string()
        } else {
            "letsencrypt-prod-dns01".to_string()
        }
    } else {
        // Real Let's Encrypt HTTP-01 via shared ACME webroot (`/.well-known/acme-challenge/`)
        if wildcard {
            return Err((
                StatusCode::BAD_REQUEST,
                "Wildcard certificates (*.domain) require DNS-01 (Cloudflare) challenge, not HTTP-01".into(),
            ));
        }
        let has_certbot = binary_available("certbot", "--version").await;
        let has_acme_sh = binary_available("acme.sh", "--version").await;
        if has_certbot {
            let mut args = vec![
                "certonly".to_string(),
                "--webroot".to_string(),
                "-w".to_string(),
                state.acme_webroot.display().to_string(),
                "-d".to_string(),
                base_domain.clone(),
                "--key-type".to_string(),
                "ecdsa".to_string(),
                "--non-interactive".to_string(),
                "--agree-tos".to_string(),
                "-m".to_string(),
                email,
            ];
            if staging {
                args.push("--staging".to_string());
            }
            let out = Command::new("certbot")
                .args(&args)
                .output()
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("certbot spawn error: {e}")))?;
            if !out.status.success() {
                return Err((
                    StatusCode::BAD_GATEWAY,
                    format!(
                        "Let's Encrypt HTTP-01 failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    ),
                ));
            }
            let le_dir = PathBuf::from("/etc/letsencrypt/live").join(&base_domain);
            let _ = fs::copy(le_dir.join("fullchain.pem"), &crt_path);
            let _ = fs::copy(le_dir.join("privkey.pem"), &key_path);
            let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
            if staging {
                "letsencrypt-staging-http01".to_string()
            } else {
                "letsencrypt-prod-http01".to_string()
            }
        } else if has_acme_sh {
            let mut args = vec![
                "--issue".to_string(),
                "-d".to_string(),
                base_domain.clone(),
                "-w".to_string(),
                state.acme_webroot.display().to_string(),
                "--keylength".to_string(),
                "ec-256".to_string(),
            ];
            if staging {
                args.push("--staging".to_string());
            }
            let out = Command::new("acme.sh")
                .args(&args)
                .output()
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("acme.sh spawn error: {e}")))?;
            if !out.status.success() {
                return Err((
                    StatusCode::BAD_GATEWAY,
                    format!(
                        "acme.sh HTTP-01 failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    ),
                ));
            }
            let _ = Command::new("acme.sh")
                .args([
                    "--install-cert",
                    "-d",
                    &base_domain,
                    "--ecc",
                    "--fullchain-file",
                    crt_path.to_str().unwrap_or_default(),
                    "--key-file",
                    key_path.to_str().unwrap_or_default(),
                ])
                .output()
                .await;
            let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
            if staging {
                "acme.sh-staging-http01".to_string()
            } else {
                "acme.sh-prod-http01".to_string()
            }
        } else {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                "Neither certbot nor acme.sh is installed for public Let's Encrypt issuance. Install certbot on the VPS (`apt install certbot python3-certbot-dns-cloudflare`) or use local-pki for private/sandbox domains.".into(),
            ));
        }
    };

    // Re-render matching Nginx managed sites & inspect updated X.509 certificate
    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let matching_sites: Vec<NginxSite> = state
        .inner
        .read()
        .map(|g| {
            g.sites
                .iter()
                .filter(|s| {
                    s.domain == base_domain
                        || (wildcard && s.domain.ends_with(&format!(".{base_domain}")))
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    for s in &matching_sites {
        let mut copy = s.clone();
        copy.ssl.enabled = true;
        let conf_body = render_site_conf(
            &copy,
            &state.sites_root,
            &global_sec,
            &target_dir,
            &state.acme_webroot,
        );
        let _ = fs::write(state.conf_file_for(&copy.domain), conf_body);
    }
    let _ = state.test_and_reload_nginx().await;
    sync_mail_daemons_if_enabled(state).await;

    let mut refreshed = Vec::new();
    for mut s in matching_sites {
        s.ssl.enabled = true;
        inspect_site_tls(&target_dir, &mut s);
        refreshed.push(s);
    }
    if let Ok(mut guard) = state.inner.write() {
        for u in &refreshed {
            if let Some(slot) = guard.sites.iter_mut().find(|s| s.id == u.id) {
                *slot = u.clone();
            }
        }
    }
    state.append_log(
        &base_domain,
        "ACME",
        "/acme/issue",
        200,
        "access",
        &format!("Issued/renewed TLS cert for {base_domain} ({mode})"),
    );
    state.persist();

    Ok((base_domain, mode, crt_path))
}

async fn acme_issue_handler(
    State(state): State<AppState>,
    Json(req): Json<AcmeIssueRequest>,
) -> Response {
    match issue_cert_for_domain(
        &state,
        &req.domain,
        req.challenge.as_deref(),
        req.wildcard,
        req.staging,
        req.email.as_deref(),
        req.cloudflare_api_token.as_deref(),
    )
    .await
    {
        Ok((domain, mode, crt_path)) => Json(serde_json::json!({
            "ok": true,
            "domain": domain,
            "wildcard": req.wildcard,
            "mode": mode,
            "certPath": crt_path.display().to_string(),
            "message": format!("Issued TLS certificate for {domain} via {mode} & reloaded Nginx")
        }))
        .into_response(),
        Err((status, message)) => (status, Json(ApiError { ok: false, message })).into_response(),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AcmeRenewDueRequest {
    domain: Option<String>,
    #[serde(default)]
    force: bool,
}

async fn run_auto_renew_due(
    state: &AppState,
    target_domain: Option<&str>,
    force: bool,
) -> (Vec<String>, Vec<String>, Vec<String>, String) {
    let renew_before_days = state
        .inner
        .read()
        .map(|g| g.acme.renew_before_days)
        .unwrap_or(30);

    let mut all_sites = state
        .inner
        .read()
        .map(|g| g.sites.clone())
        .unwrap_or_default();
    for s in &mut all_sites {
        inspect_site_tls(&state.certs_dir, s);
    }
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &all_sites);
    all_sites.extend(extra);

    let mut renewed = Vec::new();
    let mut skipped = Vec::new();
    let mut failed = Vec::new();

    for site in &all_sites {
        if let Some(target) = target_domain {
            if !site.domain.eq_ignore_ascii_case(target) && site.id != target {
                continue;
            }
        }
        if !site.ssl.enabled && !force {
            continue;
        }
        let is_due = force
            || site.ssl.expires_days <= renew_before_days
            || matches!(
                site.ssl.tls_status.as_deref(),
                Some("expired" | "expiring" | "san-mismatch" | "missing-cert")
            );
        if !is_due {
            skipped.push(site.domain.clone());
            continue;
        }
        match issue_cert_for_domain(state, &site.domain, None, false, None, None, None).await {
            Ok((dom, mode, _)) => renewed.push(format!("{dom} ({mode})")),
            Err((_, err)) => failed.push(format!("{}: {err}", site.domain)),
        }
    }

    let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let summary = format!(
        "Renewed {}, skipped {} healthy, failed {}",
        renewed.len(),
        skipped.len(),
        failed.len()
    );
    if let Ok(mut guard) = state.inner.write() {
        guard.acme.last_renew_run_at = Some(now);
        guard.acme.last_renew_summary = Some(summary.clone());
    }
    state.persist();
    (renewed, skipped, failed, summary)
}

async fn acme_renew_due_handler(
    State(state): State<AppState>,
    body: Option<Json<AcmeRenewDueRequest>>,
) -> Response {
    let req = body.map(|Json(v)| v).unwrap_or_default();
    let (renewed, skipped, failed, summary) =
        run_auto_renew_due(&state, req.domain.as_deref(), req.force).await;

    let mut data = state
        .inner
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    for s in &mut data.sites {
        inspect_site_tls(&state.certs_dir, s);
    }
    let extra = discover_external_plugin_vhosts(&state.conf_dir, &state.certs_dir, &data.sites);
    data.sites.extend(extra);

    Json(serde_json::json!({
        "ok": failed.is_empty(),
        "renewed": renewed,
        "skipped": skipped,
        "failed": failed,
        "summary": summary,
        "message": if failed.is_empty() { summary } else { format!("{summary} — {}", failed.join("; ")) },
        "state": data
    }))
    .into_response()
}

async fn update_security_handler(
    State(state): State<AppState>,
    Json(sec): Json<NginxGlobalSecurity>,
) -> Response {
    if let Err(err) = state.write_global_conf(&sec) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiError {
                ok: false,
                message: err,
            }),
        )
            .into_response();
    }
    let current_sites = state
        .inner
        .read()
        .map(|g| g.sites.clone())
        .unwrap_or_default();
    for s in &current_sites {
        let body = render_site_conf(
            s,
            &state.sites_root,
            &sec,
            &state.certs_dir,
            &state.acme_webroot,
        );
        let _ = fs::write(state.conf_file_for(&s.domain), body);
    }
    if let Err(err) = state.test_and_reload_nginx().await {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError {
                ok: false,
                message: err,
            }),
        )
            .into_response();
    }
    if let Ok(mut guard) = state.inner.write() {
        guard.global_security = sec.clone();
    }
    state.append_log("*", "SECURITY", "/security", 200, "waf", "Updated global Nginx hardening & reloaded");
    state.persist();
    Json(sec).into_response()
}

async fn reload_handler(State(state): State<AppState>) -> Response {
    match state.test_and_reload_nginx().await {
        Ok(message) => Json(serde_json::json!({ "ok": true, "message": message })).into_response(),
        Err(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiError { ok: false, message }),
        )
            .into_response(),
    }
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
            .unwrap_or_else(|| "/tmp/vpanel-plugin-nginx.sock".to_string()),
    );
    let data_dir = PathBuf::from(
        parse_arg("--data-dir")
            .or_else(|| std::env::var("VPANEL_PLUGIN_DATA_DIR").ok())
            .unwrap_or_else(|| "/tmp/vpanel-plugin-nginx-data".to_string()),
    );
    let conf_dir = PathBuf::from(
        parse_arg("--nginx-conf-dir")
            .or_else(|| std::env::var("VPANEL_NGINX_CONF_DIR").ok())
            .unwrap_or_else(|| "/etc/nginx/conf.d".to_string()),
    );
    let sites_root = PathBuf::from(
        parse_arg("--sites-root")
            .or_else(|| std::env::var("VPANEL_NGINX_SITES_ROOT").ok())
            .unwrap_or_else(|| "/var/www".to_string()),
    );
    let certs_dir = PathBuf::from(
        parse_arg("--certs-dir")
            .or_else(|| std::env::var("VPANEL_NGINX_CERTS_DIR").ok())
            .unwrap_or_else(|| "/etc/vpanel/certs".to_string()),
    );
    let acme_webroot = PathBuf::from(
        parse_arg("--acme-webroot")
            .or_else(|| std::env::var("VPANEL_ACME_WEBROOT").ok())
            .unwrap_or_else(|| "/var/www/vpanel-acme".to_string()),
    );

    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir, conf_dir, sites_root, certs_dir, acme_webroot, false);
    if let Ok(guard) = state.inner.read() {
        let _ = state.write_global_conf(&guard.global_security);
    }

    // Background Auto-Renew Scheduler (checks every 12h for certs within renew_before_days)
    let renew_state = state.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        loop {
            let enabled = renew_state
                .inner
                .read()
                .map(|g| g.acme.auto_renew_enabled)
                .unwrap_or(false);
            if enabled {
                let (renewed, _skipped, failed, summary) =
                    run_auto_renew_due(&renew_state, None, false).await;
                if !renewed.is_empty() || !failed.is_empty() {
                    info!(summary = %summary, "ACME v2 background auto-renew pass finished");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(12 * 3600)).await;
        }
    });

    let listener = UnixListener::bind(&socket_path)
        .unwrap_or_else(|e| panic!("failed to bind Unix socket {}: {e}", socket_path.display()));
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));

    info!(
        socket = %socket_path.display(),
        conf_dir = %state.conf_dir.display(),
        sites_root = %state.sites_root.display(),
        version = env!("CARGO_PKG_VERSION"),
        "vpanel-plugin-nginx sidecar listening on Unix Domain Socket"
    );

    let app = build_router(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-nginx server error");

    let _ = fs::remove_file(&socket_path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Method, Request},
    };
    use std::time::{SystemTime, UNIX_EPOCH};
    use tower::ServiceExt;

    #[test]
    fn rejects_invalid_domains_and_injected_upstreams() {
        assert_eq!(validate_domain("tokobagus.test").unwrap(), "tokobagus.test");
        assert!(validate_domain("bad; rm -rf /").is_err());
        assert!(validate_domain("../etc/passwd").is_err());
        assert!(validate_upstream("127.0.0.1:3000").is_ok());
        assert!(validate_upstream("127.0.0.1:3000; return 200;").is_err());
    }

    #[test]
    fn rfc6125_san_matching_rejects_tld_wildcards() {
        assert!(san_matches_domain("supardi.test", "supardi.test"));
        assert!(san_matches_domain("*.vpanel.test", "panel.vpanel.test"));
        assert!(san_matches_domain("*.vpanel.test", "supardi.vpanel.test"));
        // RFC 6125 rejects multi-level match and 1-level TLD wildcard (*.test)
        assert!(!san_matches_domain("*.vpanel.test", "a.b.vpanel.test"));
        assert!(!san_matches_domain("*.vpanel.test", "vpanel.test"));
        assert!(!san_matches_domain("*.test", "supardi.test"));
    }

    #[tokio::test]
    async fn full_nginx_vhost_lifecycle_writes_and_cleans_real_conf_files() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vpanel-nginx-sidecar-test-{nanos}"));
        let certs_dir = root.join("certs");
        fs::create_dir_all(&certs_dir).unwrap();
        fs::write(certs_dir.join("wildcard.crt"), "DUMMY CERT").unwrap();
        fs::write(certs_dir.join("wildcard.key"), "DUMMY KEY").unwrap();

        let state = AppState::new(
            root.join("data"),
            root.join("conf.d"),
            root.join("sites"),
            certs_dir,
            root.join("acme-webroot"),
            true,
        );
        let app = build_router(state.clone());

        // Create static site tokobagus.test with Auto-SSL enabled -> verifies real TLS 1.3 + HSTS + 301 redirect + ACME HTTP-01 webroot!
        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/sites")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"domain":"tokobagus.test","type":"static","autoSsl":true,"wafEnabled":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::CREATED);

        // Verify generated Nginx .conf has ACME HTTP-01 challenge location, HTTP->HTTPS 301, listen 443 ssl http2, TLSv1.3, HSTS, and scaffolded index.html
        let conf_file = root.join("conf.d/vpanel-tokobagus.test.conf");
        let conf_text = fs::read_to_string(&conf_file).expect("generated conf file");
        assert!(conf_text.contains("server_name tokobagus.test;"));
        assert!(conf_text.contains("location ^~ /.well-known/acme-challenge/"));
        assert!(conf_text.contains("return 301 https://$host$request_uri;"));
        assert!(conf_text.contains("listen 443 ssl http2;"));
        assert!(conf_text.contains("ssl_protocols TLSv1.3;"));
        assert!(conf_text.contains("Strict-Transport-Security"));
        assert!(conf_text.contains("X-Frame-Options"));
        assert!(root.join("sites/tokobagus.test/index.html").is_file());

        // Test ACME v2 config persistence (token stored chmod 0600 and never leaked) + issuance + auto-renew due
        let cfg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/acme/config")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"email":"ssl@tokobagus.test","staging":true,"preferredChallenge":"http-01","autoRenewEnabled":true,"renewBeforeDays":30,"cloudflareApiToken":"cf_secret_token_test"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);
        let cred_meta = fs::metadata(state.cloudflare_cred_file()).unwrap();
        assert_eq!(cred_meta.permissions().mode() & 0o777, 0o600);

        let issue_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/acme/issue")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"domain":"tokobagus.test","challenge":"http-01","wildcard":false}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(issue_res.status(), StatusCode::OK);
        assert!(root.join("certs/tokobagus.test.crt").is_file());
        assert!(root.join("certs/tokobagus.test.key").is_file());

        let renew_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/acme/renew-due")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"force":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(renew_res.status(), StatusCode::OK);

        // Delete site removes .conf cleanly
        let del_res = app
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/sites/tokobagus.test")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);
        assert!(!conf_file.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
