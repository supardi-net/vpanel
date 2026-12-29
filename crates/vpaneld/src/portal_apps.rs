use std::fs;
use std::path::{Path as StdPath, PathBuf};
use std::process::Command as StdCommand;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::Engine;
use rand::{rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use vpanel_core::ApiMessage;

use crate::db::HostingTenantRecord;
use crate::portal::{
    chown_tenant_path, command_exists, is_safe_tenant_domain, is_safe_tenant_linux_user,
    linux_user_exists, list_tenant_mariadb_databases, provision_tenant_mariadb_db,
    random_portal_password, sync_tenant_nginx_vhost, tenant_home_dir, tenant_owns_domain,
    tenant_site_dir, PortalState,
};

// ---------- 1. Per-Tenant 1-Click WordPress / Laravel App Installer ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalAppEntry {
    pub domain: String,
    pub app_type: String,
    pub version: Option<String>,
    pub doc_root: String,
    pub url: String,
    pub database_name: Option<String>,
    pub staging_available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalAppsResponse {
    ok: bool,
    apps: Vec<PortalAppEntry>,
    domains: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalInstallAppRequest {
    pub domain: String,
    pub app_type: String,
    pub db_suffix: Option<String>,
}

fn data_cache_dir() -> PathBuf {
    let base = std::env::var("VPANEL_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/var/lib/vpanel"));
    base.join("cache")
}

fn detect_wp_version(site_dir: &StdPath) -> Option<String> {
    let raw = fs::read_to_string(site_dir.join("wp-includes/version.php")).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("$wp_version = '") {
            if let Some(ver) = rest.split('\'').next() {
                if !ver.is_empty() {
                    return Some(ver.to_string());
                }
            }
        }
    }
    None
}

fn detect_wp_db_name(site_dir: &StdPath) -> Option<String> {
    let raw = fs::read_to_string(site_dir.join("wp-config.php")).ok()?;
    for line in raw.lines() {
        if line.contains("DB_NAME") {
            let parts: Vec<&str> = line.split('\'').collect();
            if parts.len() >= 4 {
                return Some(parts[3].to_string());
            }
        }
    }
    None
}

fn detect_laravel_db_name(site_dir: &StdPath) -> Option<String> {
    let raw = fs::read_to_string(site_dir.join(".env")).ok()?;
    for line in raw.lines() {
        if let Some(val) = line.trim().strip_prefix("DB_DATABASE=") {
            let clean = val.trim().trim_matches('"').trim_matches('\'');
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

pub fn detect_site_app(
    files_root: &StdPath,
    username: &str,
    domain: &str,
    staging_available: bool,
) -> PortalAppEntry {
    let site_dir = tenant_site_dir(files_root, username, domain);
    let (app_type, version, doc_root, database_name) =
        if site_dir.join("wp-config.php").is_file() || site_dir.join("wp-includes/version.php").is_file() {
            (
                "wordpress".to_string(),
                detect_wp_version(&site_dir),
                site_dir.to_string_lossy().to_string(),
                detect_wp_db_name(&site_dir),
            )
        } else if site_dir.join("artisan").is_file() && site_dir.join("public/index.php").is_file() {
            (
                "laravel".to_string(),
                Some("11.x".to_string()),
                site_dir.join("public").to_string_lossy().to_string(),
                detect_laravel_db_name(&site_dir),
            )
        } else if site_dir.join("index.php").is_file() {
            (
                "php".to_string(),
                None,
                site_dir.to_string_lossy().to_string(),
                None,
            )
        } else {
            (
                "static".to_string(),
                None,
                site_dir.to_string_lossy().to_string(),
                None,
            )
        };
    PortalAppEntry {
        domain: domain.to_string(),
        app_type,
        version,
        doc_root,
        url: format!("https://{domain}"),
        database_name,
        staging_available,
    }
}

fn random_wp_salt(len: usize) -> String {
    const CHARS: &[u8] =
        b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()-_=+[]{}";
    let mut rng = OsRng;
    (0..len)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

pub fn render_tenant_wp_config(db_name: &str, db_user: &str, db_password: &str) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('\'', "\\'");
    format!(
        "<?php\n\
         // Managed by vPanel Multi-Tenant 1-Click WordPress Installer\n\
         define('DB_NAME', '{}');\n\
         define('DB_USER', '{}');\n\
         define('DB_PASSWORD', '{}');\n\
         define('DB_HOST', '127.0.0.1');\n\
         define('DB_CHARSET', 'utf8mb4');\n\
         define('DB_COLLATE', '');\n\
         \n\
         define('AUTH_KEY',         '{}');\n\
         define('SECURE_AUTH_KEY',  '{}');\n\
         define('LOGGED_IN_KEY',    '{}');\n\
         define('NONCE_KEY',        '{}');\n\
         define('AUTH_SALT',        '{}');\n\
         define('SECURE_AUTH_SALT', '{}');\n\
         define('LOGGED_IN_SALT',   '{}');\n\
         define('NONCE_SALT',       '{}');\n\
         \n\
         $table_prefix = 'wp_';\n\
         define('WP_DEBUG', false);\n\
         define('DISALLOW_FILE_EDIT', true);\n\
         define('FORCE_SSL_ADMIN', true);\n\
         if (!defined('ABSPATH')) {{\n\
             define('ABSPATH', __DIR__ . '/');\n\
         }}\n\
         require_once ABSPATH . 'wp-settings.php';\n",
        esc(db_name),
        esc(db_user),
        esc(db_password),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
        esc(&random_wp_salt(64)),
    )
}

pub fn render_tenant_laravel_env(
    domain: &str,
    db_name: &str,
    db_user: &str,
    db_password: &str,
) -> String {
    let mut key_bytes = [0u8; 32];
    OsRng.fill(&mut key_bytes);
    let app_key = format!(
        "base64:{}",
        base64::engine::general_purpose::STANDARD.encode(key_bytes)
    );
    format!(
        "APP_NAME=\"vPanel Laravel\"\n\
         APP_ENV=production\n\
         APP_KEY={app_key}\n\
         APP_DEBUG=false\n\
         APP_URL=https://{domain}\n\
         \n\
         LOG_CHANNEL=stack\n\
         DB_CONNECTION=mysql\n\
         DB_HOST=127.0.0.1\n\
         DB_PORT=3306\n\
         DB_DATABASE={db_name}\n\
         DB_USERNAME={db_user}\n\
         DB_PASSWORD=\"{db_password}\"\n\
         \n\
         SESSION_DRIVER=file\n\
         CACHE_STORE=file\n"
    )
}

fn download_and_extract_wordpress(site_dir: &StdPath) -> Result<(), String> {
    if cfg!(test) {
        return Err("network disabled in unit tests".to_string());
    }
    let cache_dir = data_cache_dir();
    fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    let tarball = cache_dir.join("wordpress-latest.tar.gz");
    let need_download = fs::metadata(&tarball)
        .map(|m| m.len() < 1_000_000)
        .unwrap_or(true);
    if need_download {
        let tmp = cache_dir.join(format!(
            "wp-dl-{}.tar.gz",
            chrono::Utc::now().timestamp_millis()
        ));
        let out = StdCommand::new("curl")
            .args([
                "-fsSL",
                "--connect-timeout",
                "10",
                "--max-time",
                "90",
                "https://wordpress.org/latest.tar.gz",
                "-o",
            ])
            .arg(&tmp)
            .output()
            .map_err(|e| format!("curl failed: {e}"))?;
        if !out.status.success() {
            let _ = fs::remove_file(&tmp);
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        fs::rename(&tmp, &tarball).map_err(|e| format!("cache rename failed: {e}"))?;
    }
    fs::create_dir_all(site_dir).map_err(|e| e.to_string())?;
    // Remove placeholder index.html so index.php serves immediately
    let _ = fs::remove_file(site_dir.join("index.html"));
    let extract = StdCommand::new("tar")
        .args(["-xzf"])
        .arg(&tarball)
        .args(["--strip-components=1", "-C"])
        .arg(site_dir)
        .output()
        .map_err(|e| format!("tar extract failed: {e}"))?;
    if !extract.status.success() {
        return Err(String::from_utf8_lossy(&extract.stderr).trim().to_string());
    }
    Ok(())
}

fn install_laravel_in_tenant_dir(
    site_dir: &StdPath,
    domain: &str,
    db_name: &str,
    db_user: &str,
    db_password: &str,
) -> (String, Option<String>) {
    let mut mode = "laravel-scaffold".to_string();
    let mut note: Option<String> = None;

    if !cfg!(test) && command_exists("composer") {
        // Remove placeholder index.html if it is the only file in site_dir
        let _ = fs::remove_file(site_dir.join("index.html"));
        let is_empty = fs::read_dir(site_dir)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true);
        if is_empty {
            let _ = fs::remove_dir(site_dir);
            let composer_cache = data_cache_dir().join("composer");
            let _ = fs::create_dir_all(&composer_cache);
            let out = StdCommand::new("composer")
                .env("COMPOSER_ALLOW_SUPERUSER", "1")
                .env("COMPOSER_CACHE_DIR", &composer_cache)
                .args([
                    "create-project",
                    "--no-interaction",
                    "--prefer-dist",
                    "--no-progress",
                    "laravel/laravel",
                ])
                .arg(site_dir)
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    mode = "laravel-composer".to_string();
                }
                Ok(o) => {
                    let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    note = Some(format!(
                        "Composer fallback ({}); clean Laravel scaffold created",
                        err.chars().take(160).collect::<String>()
                    ));
                }
                Err(e) => {
                    note = Some(format!("Composer error ({e}); clean Laravel scaffold created"));
                }
            }
        }
    }

    let public_dir = site_dir.join("public");
    let _ = fs::create_dir_all(&public_dir);
    let _ = fs::create_dir_all(site_dir.join("storage/framework/views"));
    let _ = fs::create_dir_all(site_dir.join("storage/logs"));
    let _ = fs::create_dir_all(site_dir.join("bootstrap/cache"));

    let env_path = site_dir.join(".env");
    let _ = fs::write(
        &env_path,
        render_tenant_laravel_env(domain, db_name, db_user, db_password),
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&env_path, fs::Permissions::from_mode(0o640));
    }

    if !site_dir.join("artisan").is_file() {
        let _ = fs::write(
            site_dir.join("artisan"),
            "#!/usr/bin/env php\n<?php\necho \"vPanel Laravel Tenant CLI Ready\\n\";\n",
        );
    }
    if !public_dir.join("index.php").is_file() {
        let _ = fs::write(
            public_dir.join("index.php"),
            format!(
                "<?php\n\
                 header('Content-Type: text/html; charset=utf-8');\n\
                 echo '<!doctype html><html><head><meta charset=\"utf-8\"><title>Laravel — {domain}</title></head>';\n\
                 echo '<body style=\"font-family:system-ui;max-width:640px;margin:48px auto;padding:0 16px;\">';\n\
                 echo '<h1>Laravel Ready on {domain}</h1>';\n\
                 echo '<p>Database: <code>{db_name}</code> · PHP ' . PHP_VERSION . ' · Worker UID: ' . getmyuid() . '</p>';\n\
                 echo '</body></html>';\n"
            ),
        );
    } else if mode == "laravel-composer" && command_exists("php") {
        let _ = StdCommand::new("php")
            .current_dir(site_dir)
            .args(["artisan", "migrate", "--force"])
            .output();
    }

    (mode, note)
}

pub async fn portal_list_apps_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let staging_available = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.features.wp_staging)
        .unwrap_or(false);
    let mut domains = vec![tenant.primary_domain.clone()];
    domains.extend(tenant.addon_domains.clone());
    let apps = domains
        .iter()
        .map(|d| detect_site_app(&state.files_root, &tenant.username, d, staging_available))
        .collect();
    Json(PortalAppsResponse {
        ok: true,
        apps,
        domains,
    })
    .into_response()
}

pub async fn portal_install_app_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalInstallAppRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if tenant.status.eq_ignore_ascii_case("suspended") {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Account is suspended; cannot install applications".to_string(),
            }),
        )
            .into_response();
    }
    let domain = body.domain.trim().to_ascii_lowercase();
    if !is_safe_tenant_domain(&domain) || !tenant_owns_domain(&tenant, &domain) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!(
                    "Domain '{}' does not belong to account '{}'",
                    body.domain, tenant.username
                ),
            }),
        )
            .into_response();
    }
    let app_type = body.app_type.trim().to_ascii_lowercase();
    if !matches!(app_type.as_str(), "wordpress" | "laravel") {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Supported appType values: 'wordpress' or 'laravel'".to_string(),
            }),
        )
            .into_response();
    }

    // Enforce plan database quota & hard disk quota
    let pkg = state.db.get_hosting_package(&tenant.package_id);
    if let Some(p) = pkg.as_ref() {
        if let Err((status, message)) = crate::billing::enforce_tenant_disk_quota(
            &state.files_root,
            &tenant,
            p,
            40 * 1024 * 1024,
        ) {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    }
    let max_dbs = pkg.as_ref().map(|p| p.max_databases).unwrap_or(5);
    let existing_dbs = list_tenant_mariadb_databases(&tenant.username);
    if existing_dbs.len() as u32 >= max_dbs {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!(
                    "Database limit reached ({}/{}). Drop an unused database or upgrade plan.",
                    existing_dbs.len(),
                    max_dbs
                ),
            }),
        )
            .into_response();
    }

    let suffix = body
        .db_suffix
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| {
            let prefix = if app_type == "wordpress" { "wp" } else { "lv" };
            let slug: String = domain
                .split('.')
                .next()
                .unwrap_or("site")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(10)
                .collect();
            format!("{prefix}_{slug}")
        });

    let (db_entry, db_password) = match provision_tenant_mariadb_db(&tenant.username, &suffix) {
        Ok(pair) => pair,
        Err(msg) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response();
        }
    };

    let site_dir = tenant_site_dir(&state.files_root, &tenant.username, &domain);
    let _ = fs::create_dir_all(&site_dir);

    let (installer_mode, installer_note) = if app_type == "wordpress" {
        let (mode, note) = match download_and_extract_wordpress(&site_dir) {
            Ok(()) => ("wordpress-core".to_string(), None),
            Err(err) => {
                let _ = fs::remove_file(site_dir.join("index.html"));
                let _ = fs::write(
                    site_dir.join("index.php"),
                    format!(
                        "<?php\nrequire_once __DIR__ . '/wp-config.php';\n\
                         echo '<!doctype html><html><body><h1>WordPress Ready on {domain}</h1></body></html>';\n"
                    ),
                );
                (
                    "wordpress-scaffold".to_string(),
                    Some(format!("Offline fallback ({err})")),
                )
            }
        };
        let _ = fs::create_dir_all(site_dir.join("wp-content/uploads"));
        let wp_cfg_path = site_dir.join("wp-config.php");
        let _ = fs::write(
            &wp_cfg_path,
            render_tenant_wp_config(&db_entry.name, &db_entry.username, &db_password),
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&wp_cfg_path, fs::Permissions::from_mode(0o640));
        }
        (mode, note)
    } else {
        install_laravel_in_tenant_dir(
            &site_dir,
            &domain,
            &db_entry.name,
            &db_entry.username,
            &db_password,
        )
    };

    // Keep strict kernel UID ownership across all installed files
    chown_tenant_path(&tenant.username, &site_dir, true);
    // Sync Nginx vhost (auto-detects Laravel /public & WordPress hardening!)
    sync_tenant_nginx_vhost(&domain, &tenant.username, &site_dir, false);

    let staging_available = pkg.as_ref().map(|p| p.features.wp_staging).unwrap_or(false);
    let app = detect_site_app(&state.files_root, &tenant.username, &domain, staging_available);
    state.db.append_audit(
        &tenant.username,
        "customer",
        "hosting",
        &format!(
            "Installed {app_type} ({installer_mode}) on {domain} with DB {}",
            db_entry.name
        ),
        &domain,
        "ok",
    );

    Json(json!({
        "ok": true,
        "app": app,
        "installerMode": installer_mode,
        "installerNote": installer_note,
        "database": {
            "name": db_entry.name,
            "username": db_entry.username,
            "password": db_password,
            "host": "127.0.0.1"
        },
        "message": format!(
            "Installed {} ({}) on https://{domain} (DB: {})",
            if app_type == "wordpress" { "WordPress" } else { "Laravel" },
            installer_mode,
            db_entry.name
        )
    }))
    .into_response()
}

// ---------- 2. Tenant-Scoped Mailbox Management (via mail-server sidecar UDS) ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalCreateMailboxRequest {
    pub local_part: String,
    pub domain: String,
    pub quota_gb: Option<u32>,
    pub password: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalMailboxPasswordRequest {
    pub password: Option<String>,
}

async fn fetch_mail_sidecar_state(state: &PortalState) -> Result<Value, String> {
    let (status, _ct, bytes) = state
        .plugins
        .proxy_sidecar_request("mail-suite", "GET", "/state", None, &[])
        .await
        .map_err(|e| format!("{e}"))?;
    if status >= 400 {
        return Err(format!("mail-server returned HTTP {status}"));
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("Invalid mail-server JSON: {e}"))
}

fn filter_tenant_mailboxes(mail_state: &Value, tenant: &HostingTenantRecord) -> Vec<Value> {
    mail_state
        .get("mailboxes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|mb| {
                    mb.get("domain")
                        .and_then(|d| d.as_str())
                        .map(|d| tenant_owns_domain(tenant, d))
                        .unwrap_or(false)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

pub async fn portal_list_mailboxes_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let max_mailboxes = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.max_mailboxes)
        .unwrap_or(10);
    let mut domains = vec![tenant.primary_domain.clone()];
    domains.extend(tenant.addon_domains.clone());

    match fetch_mail_sidecar_state(&state).await {
        Ok(mail_state) => {
            let mailboxes = filter_tenant_mailboxes(&mail_state, &tenant);
            Json(json!({
                "ok": true,
                "mailServerAvailable": true,
                "mailboxes": mailboxes,
                "domains": domains,
                "limit": max_mailboxes,
                "webmailUrl": "/webmail"
            }))
            .into_response()
        }
        Err(reason) => Json(json!({
            "ok": true,
            "mailServerAvailable": false,
            "mailboxes": [],
            "domains": domains,
            "limit": max_mailboxes,
            "webmailUrl": "/webmail",
            "message": format!("Mail Server plugin not active ({reason})")
        }))
        .into_response(),
    }
}

pub async fn portal_create_mailbox_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalCreateMailboxRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let domain = body.domain.trim().to_ascii_lowercase();
    if !is_safe_tenant_domain(&domain) || !tenant_owns_domain(&tenant, &domain) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!(
                    "Domain '{}' does not belong to account '{}'",
                    body.domain, tenant.username
                ),
            }),
        )
            .into_response();
    }
    let local_part = body.local_part.trim().to_ascii_lowercase();
    if local_part.is_empty()
        || local_part.len() > 64
        || !local_part
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Mailbox local part must use lowercase letters, digits, '.', '_' or '-'".to_string(),
            }),
        )
            .into_response();
    }

    let mail_state = match fetch_mail_sidecar_state(&state).await {
        Ok(s) => s,
        Err(reason) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Mail Server plugin is unavailable: {reason}"),
                }),
            )
                .into_response();
        }
    };

    let max_mailboxes = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.max_mailboxes)
        .unwrap_or(10);
    let existing = filter_tenant_mailboxes(&mail_state, &tenant);
    if existing.len() as u32 >= max_mailboxes {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!("Mailbox limit reached ({}/{max_mailboxes})", existing.len()),
            }),
        )
            .into_response();
    }

    // Ensure domain is registered in mail-server before creating the mailbox
    let domain_registered = mail_state
        .get("domains")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter().any(|d| {
                d.get("domain")
                    .and_then(|s| s.as_str())
                    .map(|s| s.eq_ignore_ascii_case(&domain))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);

    if !domain_registered {
        let dom_payload = serde_json::to_vec(&json!({
            "domain": domain,
            "defaultQuotaGb": body.quota_gb.unwrap_or(2).clamp(1, 25),
            "maxMailboxes": max_mailboxes,
            "catchAll": false
        }))
        .unwrap_or_default();
        let _ = state
            .plugins
            .proxy_sidecar_request(
                "mail-suite",
                "POST",
                "/domains",
                Some("application/json"),
                &dom_payload,
            )
            .await;
    }

    let password = body
        .password
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .unwrap_or_else(|| random_portal_password(16));
    let mb_payload = serde_json::to_vec(&json!({
        "localPart": local_part,
        "domain": domain,
        "quotaGb": body.quota_gb.unwrap_or(2).clamp(1, 25),
        "password": password
    }))
    .unwrap_or_default();

    match state
        .plugins
        .proxy_sidecar_request(
            "mail-suite",
            "POST",
            "/mailboxes",
            Some("application/json"),
            &mb_payload,
        )
        .await
    {
        Ok((status, _ct, bytes)) => {
            let mut val: Value =
                serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "ok": status < 400 }));
            if status < 400 {
                if let Some(obj) = val.as_object_mut() {
                    obj.entry("password".to_string())
                        .or_insert_with(|| Value::String(password));
                }
                state.db.append_audit(
                    &tenant.username,
                    "customer",
                    "mail",
                    &format!("Created mailbox {local_part}@{domain}"),
                    &format!("{local_part}@{domain}"),
                    "ok",
                );
            }
            (
                StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
                Json(val),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Mail sidecar error: {e}"),
            }),
        )
            .into_response(),
    }
}

pub async fn portal_change_mailbox_password_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<PortalMailboxPasswordRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mail_state = match fetch_mail_sidecar_state(&state).await {
        Ok(s) => s,
        Err(reason) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Mail Server unavailable: {reason}"),
                }),
            )
                .into_response();
        }
    };
    let owned = filter_tenant_mailboxes(&mail_state, &tenant)
        .iter()
        .any(|mb| mb.get("id").and_then(|v| v.as_str()) == Some(id.as_str()));
    if !owned {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Mailbox does not belong to this hosting account".to_string(),
            }),
        )
            .into_response();
    }
    let payload = serde_json::to_vec(&json!({ "password": body.password })).unwrap_or_default();
    match state
        .plugins
        .proxy_sidecar_request(
            "mail-suite",
            "PUT",
            &format!("/mailboxes/{id}/password"),
            Some("application/json"),
            &payload,
        )
        .await
    {
        Ok((status, _ct, bytes)) => {
            let val: Value =
                serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "ok": status < 400 }));
            (
                StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
                Json(val),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Mail sidecar error: {e}"),
            }),
        )
            .into_response(),
    }
}

pub async fn portal_delete_mailbox_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mail_state = match fetch_mail_sidecar_state(&state).await {
        Ok(s) => s,
        Err(reason) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Mail Server unavailable: {reason}"),
                }),
            )
                .into_response();
        }
    };
    let owned = filter_tenant_mailboxes(&mail_state, &tenant)
        .iter()
        .any(|mb| mb.get("id").and_then(|v| v.as_str()) == Some(id.as_str()));
    if !owned {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Mailbox does not belong to this hosting account".to_string(),
            }),
        )
            .into_response();
    }
    match state
        .plugins
        .proxy_sidecar_request("mail-suite", "DELETE", &format!("/mailboxes/{id}"), None, &[])
        .await
    {
        Ok((status, _ct, bytes)) => {
            let val: Value =
                serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "ok": status < 400 }));
            (
                StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
                Json(val),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Mail sidecar error: {e}"),
            }),
        )
            .into_response(),
    }
}

// ---------- 3. SFTP Chroot Jail & SSH Public Keys per Tenant ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalSshKeyEntry {
    pub id: String,
    pub key_type: String,
    pub comment: String,
    pub fingerprint: String,
    pub preview: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalSftpToggleRequest {
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalAddSshKeyRequest {
    pub public_key: String,
    pub label: Option<String>,
}

fn sshd_conf_dir() -> PathBuf {
    std::env::var("VPANEL_SSHD_CONF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/ssh/sshd_config.d"))
}

pub fn tenant_sftp_conf_path(username: &str) -> PathBuf {
    sshd_conf_dir().join(format!("vpanel-tenant-{username}.conf"))
}

pub fn render_tenant_sftp_chroot_config(username: &str) -> String {
    let home = tenant_home_dir(username);
    format!(
        "# Managed by vPanel Multi-Tenant SFTP Chroot Jail\n\
         Match User {username}\n\
             ChrootDirectory {}\n\
             ForceCommand internal-sftp -d /sites\n\
             PasswordAuthentication no\n\
             PubkeyAuthentication yes\n\
             PermitTunnel no\n\
             AllowAgentForwarding no\n\
             AllowTcpForwarding no\n\
             X11Forwarding no\n",
        home.display()
    )
}

fn tenant_authorized_keys_path(files_root: &StdPath, username: &str) -> PathBuf {
    if !cfg!(test) && linux_user_exists(username) {
        tenant_home_dir(username).join(".ssh/authorized_keys")
    } else {
        files_root
            .join("tenants")
            .join(username)
            .join(".ssh/authorized_keys")
    }
}

pub fn validate_ssh_public_key(raw: &str) -> Result<String, String> {
    let clean = raw.trim();
    if clean.is_empty() || clean.len() > 8192 {
        return Err("SSH public key must be between 1 and 8192 characters".to_string());
    }
    if clean.contains('\n') || clean.contains('\r') || clean.chars().any(|c| c.is_control()) {
        return Err("SSH public key must be a single line without control characters".to_string());
    }
    let allowed = [
        "ssh-ed25519 ",
        "ssh-rsa ",
        "ecdsa-sha2-nistp256 ",
        "ecdsa-sha2-nistp384 ",
        "ecdsa-sha2-nistp521 ",
        "sk-ssh-ed25519@openssh.com ",
    ];
    if !allowed.iter().any(|prefix| clean.starts_with(prefix)) {
        return Err("Unsupported key type (allowed: ssh-ed25519, ssh-rsa, ecdsa-sha2-*, sk-ssh-ed25519)".to_string());
    }
    let parts: Vec<&str> = clean.split_whitespace().collect();
    if parts.len() < 2 || parts[1].len() < 32 {
        return Err("Malformed OpenSSH public key body".to_string());
    }
    Ok(clean.to_string())
}

fn fingerprint_ssh_key(line: &str) -> (String, PortalSshKeyEntry) {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let key_type = parts.first().copied().unwrap_or("ssh-ed25519").to_string();
    let body = parts.get(1).copied().unwrap_or("");
    let comment = if parts.len() > 2 {
        parts[2..].join(" ")
    } else {
        "unnamed-key".to_string()
    };
    let digest = Sha256::digest(body.as_bytes());
    let fp_b64 = base64::engine::general_purpose::STANDARD_NO_PAD.encode(digest);
    let id = hex::encode(&digest[..8]);
    let preview = if body.len() > 24 {
        format!("{}…{}", &body[..12], &body[body.len() - 8..])
    } else {
        body.to_string()
    };
    (
        id.clone(),
        PortalSshKeyEntry {
            id,
            key_type,
            comment,
            fingerprint: format!("SHA256:{fp_b64}"),
            preview,
        },
    )
}

fn read_tenant_ssh_keys(files_root: &StdPath, username: &str) -> Vec<(String, PortalSshKeyEntry)> {
    let path = tenant_authorized_keys_path(files_root, username);
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (_id, entry) = fingerprint_ssh_key(l);
            (l.to_string(), entry)
        })
        .collect()
}

fn write_tenant_ssh_keys(
    files_root: &StdPath,
    username: &str,
    lines: &[String],
) -> Result<(), String> {
    let path = tenant_authorized_keys_path(files_root, username);
    if let Some(ssh_dir) = path.parent() {
        fs::create_dir_all(ssh_dir).map_err(|e| format!("Failed creating .ssh dir: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(ssh_dir, fs::Permissions::from_mode(0o700));
        }
        if !cfg!(test) && linux_user_exists(username) {
            let _ = StdCommand::new("chown")
                .arg(format!("{username}:{username}"))
                .arg(ssh_dir)
                .output();
        }
    }
    let body = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    fs::write(&path, body).map_err(|e| format!("Failed writing authorized_keys: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    if !cfg!(test) && linux_user_exists(username) {
        let _ = StdCommand::new("chown")
            .arg(format!("{username}:{username}"))
            .arg(&path)
            .output();
    }
    Ok(())
}

/// Applies or removes a real OpenSSH SFTP Chroot Jail for a hosting tenant while preserving
/// strict kernel-level `0750` isolation against every other tenant UID.
pub fn apply_tenant_sftp_chroot(username: &str, enabled: bool) -> Result<(), String> {
    if !is_safe_tenant_linux_user(username) {
        return Err("Invalid tenant username for SFTP chroot".to_string());
    }
    let conf_path = tenant_sftp_conf_path(username);
    if let Some(parent) = conf_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if enabled {
        let prev = fs::read_to_string(&conf_path).ok();
        fs::write(&conf_path, render_tenant_sftp_chroot_config(username))
            .map_err(|e| format!("Failed writing SFTP chroot config: {e}"))?;
        if !cfg!(test) && linux_user_exists(username) {
            let home = tenant_home_dir(username);
            // OpenSSH ChrootDirectory requires root ownership & no group/other write bits.
            // Add www-data to <username> group so Nginx keeps traversing /home/<username> (0750 root:<username>),
            // while other tenants remain 100% blocked (other=0 -> EACCES).
            if command_exists("usermod") {
                let _ = StdCommand::new("usermod")
                    .args(["-aG", username, "www-data"])
                    .output();
            }
            let _ = StdCommand::new("chown")
                .arg(format!("root:{username}"))
                .arg(&home)
                .output();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&home, fs::Permissions::from_mode(0o750));
            }
            if command_exists("sshd") {
                let ok = StdCommand::new("sshd")
                    .arg("-t")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(true);
                if !ok {
                    if let Some(old) = prev {
                        let _ = fs::write(&conf_path, old);
                    } else {
                        let _ = fs::remove_file(&conf_path);
                    }
                    return Err("sshd -t rejected SFTP chroot configuration".to_string());
                }
                let _ = StdCommand::new("pkill").args(["-HUP", "sshd"]).output();
            }
        }
    } else {
        if conf_path.exists() {
            let _ = fs::remove_file(&conf_path);
        }
        if !cfg!(test) && linux_user_exists(username) {
            let home = tenant_home_dir(username);
            chown_tenant_path(username, &home, false);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&home, fs::Permissions::from_mode(0o750));
            }
            if command_exists("sshd") {
                let _ = StdCommand::new("pkill").args(["-HUP", "sshd"]).output();
            }
        }
    }
    Ok(())
}

pub fn cleanup_tenant_sftp_config(username: &str) {
    if !is_safe_tenant_linux_user(username) {
        return;
    }
    let conf_path = tenant_sftp_conf_path(username);
    if conf_path.exists() {
        let _ = fs::remove_file(&conf_path);
        if !cfg!(test) && command_exists("sshd") {
            let _ = StdCommand::new("pkill").args(["-HUP", "sshd"]).output();
        }
    }
}

pub async fn portal_get_sftp_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let ssh_allowed = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.features.ssh_access)
        .unwrap_or(false);
    let conf_path = tenant_sftp_conf_path(&tenant.username);
    let enabled = conf_path.is_file();
    let keys: Vec<PortalSshKeyEntry> = read_tenant_ssh_keys(&state.files_root, &tenant.username)
        .into_iter()
        .map(|(_line, entry)| entry)
        .collect();
    let summary = state.collector.summary();
    Json(json!({
        "ok": true,
        "sshAllowed": ssh_allowed,
        "enabled": enabled,
        "username": tenant.username,
        "host": summary.ipv4,
        "port": 22,
        "chrootDir": tenant_home_dir(&tenant.username).to_string_lossy(),
        "sshdAvailable": command_exists("sshd"),
        "configPath": conf_path.to_string_lossy(),
        "keys": keys
    }))
    .into_response()
}

pub async fn portal_toggle_sftp_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalSftpToggleRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let ssh_allowed = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.features.ssh_access)
        .unwrap_or(false);
    if body.enabled && !ssh_allowed {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "SFTP/SSH Chroot is not included in your current hosting package".to_string(),
            }),
        )
            .into_response();
    }
    match apply_tenant_sftp_chroot(&tenant.username, body.enabled) {
        Ok(()) => {
            state.db.append_audit(
                &tenant.username,
                "customer",
                "security",
                &format!(
                    "{} SFTP Chroot Jail for {}",
                    if body.enabled { "Enabled" } else { "Disabled" },
                    tenant.username
                ),
                &tenant.username,
                "ok",
            );
            Json(json!({
                "ok": true,
                "enabled": body.enabled,
                "message": if body.enabled {
                    format!("SFTP Chroot Jail enabled for {} (root-jailed /home/{})", tenant.username, tenant.username)
                } else {
                    format!("SFTP Chroot Jail disabled for {}", tenant.username)
                }
            }))
            .into_response()
        }
        Err(msg) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message: msg }),
        )
            .into_response(),
    }
}

pub async fn portal_add_ssh_key_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalAddSshKeyRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let validated = match validate_ssh_public_key(&body.public_key) {
        Ok(k) => k,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response();
        }
    };
    let key_line = match body.label.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(lbl) => {
            let parts: Vec<&str> = validated.split_whitespace().collect();
            let clean_lbl: String = lbl
                .chars()
                .filter(|c| !c.is_control() && !c.is_whitespace())
                .take(48)
                .collect();
            format!("{} {} {}", parts[0], parts[1], clean_lbl)
        }
        None => validated,
    };

    let existing = read_tenant_ssh_keys(&state.files_root, &tenant.username);
    let (new_id, entry) = fingerprint_ssh_key(&key_line);
    if existing.iter().any(|(_l, e)| e.id == new_id) {
        return (
            StatusCode::CONFLICT,
            Json(ApiMessage {
                ok: false,
                message: "This SSH public key is already authorized".to_string(),
            }),
        )
            .into_response();
    }
    let mut lines: Vec<String> = existing.into_iter().map(|(l, _)| l).collect();
    lines.push(key_line);
    if let Err(msg) = write_tenant_ssh_keys(&state.files_root, &tenant.username, &lines) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message: msg }),
        )
            .into_response();
    }
    state.db.append_audit(
        &tenant.username,
        "customer",
        "security",
        &format!("Added SFTP SSH key {} ({})", entry.comment, entry.fingerprint),
        &tenant.username,
        "ok",
    );
    Json(json!({
        "ok": true,
        "key": entry,
        "message": "Authorized SSH public key for SFTP Chroot"
    }))
    .into_response()
}

pub async fn portal_delete_ssh_key_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(key_id): Path<String>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let existing = read_tenant_ssh_keys(&state.files_root, &tenant.username);
    let before = existing.len();
    let remaining: Vec<String> = existing
        .into_iter()
        .filter(|(_l, e)| e.id != key_id)
        .map(|(l, _)| l)
        .collect();
    if remaining.len() == before {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "SSH public key not found".to_string(),
            }),
        )
            .into_response();
    }
    if let Err(msg) = write_tenant_ssh_keys(&state.files_root, &tenant.username, &remaining) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message: msg }),
        )
            .into_response();
    }
    Json(ApiMessage {
        ok: true,
        message: "Removed SSH public key from authorized_keys".to_string(),
    })
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wp_config_laravel_env_and_sftp_chroot_render_safely() {
        let wp = render_tenant_wp_config("tn_alice_wp", "tn_alice_wp_u", "Secr'et\\123");
        assert!(wp.contains("define('DB_NAME', 'tn_alice_wp');"));
        assert!(wp.contains("define('DISALLOW_FILE_EDIT', true);"));
        assert!(wp.contains("Secr\\'et\\\\123"));

        let env = render_tenant_laravel_env("alice.vpanel.test", "tn_alice_lv", "tn_alice_lv_u", "Pass123!");
        assert!(env.contains("APP_URL=https://alice.vpanel.test"));
        assert!(env.contains("APP_KEY=base64:"));
        assert!(env.contains("DB_DATABASE=tn_alice_lv"));

        let chroot = render_tenant_sftp_chroot_config("alice");
        assert!(chroot.contains("Match User alice"));
        assert!(chroot.contains("ChrootDirectory /home/alice"));
        assert!(chroot.contains("ForceCommand internal-sftp -d /sites"));
        assert!(chroot.contains("AllowTcpForwarding no"));

        assert!(validate_ssh_public_key("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIG3xV2V5VGVzdEtleUZvclZQYW5lbFNmdHBKb2I= alice@laptop").is_ok());
        assert!(validate_ssh_public_key("ssh-ed25519 AAAABBBB\nInjectedLine").is_err());
        assert!(validate_ssh_public_key("bad-proto AAAABBBBCCCCCCCCDDDDDDDDDDDDDDDDDDDDDDDD").is_err());
    }
}
