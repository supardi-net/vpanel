use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, RwLock};

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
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
pub struct NginxStateData {
    pub sites: Vec<NginxSite>,
    pub global_security: NginxGlobalSecurity,
    pub logs: Vec<NginxLogEntry>,
}

impl Default for NginxStateData {
    fn default() -> Self {
        Self {
            sites: Vec::new(),
            global_security: NginxGlobalSecurity::default(),
            logs: Vec::new(),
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
    skip_nginx_exec: bool,
    inner: Arc<RwLock<NginxStateData>>,
}

impl AppState {
    fn new(
        data_dir: PathBuf,
        conf_dir: PathBuf,
        sites_root: PathBuf,
        certs_dir: PathBuf,
        skip_nginx_exec: bool,
    ) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::create_dir_all(&conf_dir);
        let _ = fs::create_dir_all(&sites_root);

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
            skip_nginx_exec,
            inner: Arc::new(RwLock::new(loaded)),
        }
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
        let content = format!(
            "# Managed by vPanel Official Plugin (vpanel-plugin-nginx)\n\
             server_tokens {};\n\
             client_max_body_size {}m;\n",
            if sec.server_tokens_off { "off" } else { "on" },
            sec.client_max_body_mb.clamp(1, 2048)
        );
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
    let wildcard_crt = certs_dir.join("wildcard.crt");
    let wildcard_key = certs_dir.join("wildcard.key");
    if wildcard_crt.is_file() && wildcard_key.is_file() {
        return Some((wildcard_crt, wildcard_key));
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

    let Some((crt_path, _key_path)) = resolve_ssl_cert_pair(certs_dir, &site.domain) else {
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
                "SAN mismatch for '{}': browsers reject 1-level TLD wildcards (RFC 6125). Use '*.vpanel.test' or add '{}' to your certificate SAN.",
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
    } else if site.site_type == "static" {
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

    if let Some((crt_path, key_path)) = cert_pair {
        // Port 80 block: redirect to HTTPS when force_https is enabled, otherwise serve both HTTP & HTTPS
        out.push_str("server {\n");
        out.push_str("    listen 80;\n");
        out.push_str(&format!("    server_name {};\n\n", site.domain));
        if site.ssl.force_https {
            out.push_str("    return 301 https://$host$request_uri;\n");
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
        .route("/security", put(update_security_handler))
        .route("/tls/check", post(check_tls_handler))
        .route("/reload", post(reload_handler))
        .with_state(state)
}

async fn health_handler(State(state): State<AppState>) -> Json<HealthReply> {
    let count = state.inner.read().map(|g| g.sites.len()).unwrap_or(0);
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
    };
    inspect_site_tls(&state.certs_dir, &mut site);

    let global_sec = state
        .inner
        .read()
        .map(|g| g.global_security.clone())
        .unwrap_or_default();
    let conf_path = state.conf_file_for(&domain);
    let conf_body = render_site_conf(&site, &state.sites_root, &global_sec, &state.certs_dir);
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
    let conf_body = render_site_conf(&updated, &state.sites_root, &global_sec, &state.certs_dir);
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
    let config = fs::read_to_string(&conf_path)
        .unwrap_or_else(|_| render_site_conf(&site, &state.sites_root, &global_sec, &state.certs_dir));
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
        let body = render_site_conf(s, &state.sites_root, &sec, &state.certs_dir);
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

    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir, conf_dir, sites_root, certs_dir, false);
    if let Ok(guard) = state.inner.read() {
        let _ = state.write_global_conf(&guard.global_security);
    }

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
            true,
        );
        let app = build_router(state.clone());

        // Create static site tokobagus.test with Auto-SSL enabled -> verifies real TLS 1.3 + HSTS + 301 redirect!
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

        // Verify generated Nginx .conf has HTTP->HTTPS 301, listen 443 ssl http2, TLSv1.3, HSTS, and scaffolded index.html
        let conf_file = root.join("conf.d/vpanel-tokobagus.test.conf");
        let conf_text = fs::read_to_string(&conf_file).expect("generated conf file");
        assert!(conf_text.contains("server_name tokobagus.test;"));
        assert!(conf_text.contains("return 301 https://$host$request_uri;"));
        assert!(conf_text.contains("listen 443 ssl http2;"));
        assert!(conf_text.contains("ssl_protocols TLSv1.3;"));
        assert!(conf_text.contains("Strict-Transport-Security"));
        assert!(conf_text.contains("X-Frame-Options"));
        assert!(root.join("sites/tokobagus.test/index.html").is_file());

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
