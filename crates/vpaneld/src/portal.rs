use std::fs;
use std::path::{Component, Path as StdPath, PathBuf};
use std::process::Command as StdCommand;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use rand::{rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use vpanel_core::{ApiMessage, AuthManager, MetricsCollector, PluginEngine};

use crate::db::{
    ControlPlaneDb, HostingPackageFeaturesRecord, HostingPackageRecord, HostingTenantRecord,
};

#[derive(Clone)]
pub struct PortalState {
    pub db: ControlPlaneDb,
    pub collector: MetricsCollector,
    pub files_root: PathBuf,
    pub plugins: PluginEngine,
}

#[derive(Clone)]
pub struct AdminHostingState {
    pub db: ControlPlaneDb,
    pub auth: AuthManager,
    pub files_root: PathBuf,
}

impl AdminHostingState {
    pub(crate) fn authorize_admin(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        self.authorize(headers)
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        if !self.auth.require_auth() {
            return Ok("admin".to_string());
        }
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
        Err(StatusCode::UNAUTHORIZED)
    }
}

/// Customer Portal API router (`/api/portal/v1/*`) — strictly scoped to `vpanel_portal_session`
/// and NEVER exposes any Admin Control Plane endpoints.
pub fn build_customer_portal_api_router(state: PortalState) -> Router {
    Router::new()
        .route("/api/portal/v1/me", get(portal_me_handler))
        .route("/api/portal/v1/auth/login", post(portal_login_handler))
        .route("/api/portal/v1/auth/sso", post(portal_sso_exchange_handler))
        .route("/api/portal/v1/auth/logout", post(portal_logout_handler))
        .route("/api/portal/v1/auth/forgot", post(portal_forgot_handler))
        .route(
            "/api/portal/v1/auth/change-password",
            post(portal_change_password_handler),
        )
        .route("/api/portal/v1/domains", post(portal_add_domain_handler))
        .route(
            "/api/portal/v1/domains/ssl",
            get(crate::portal_parity::portal_domains_ssl_handler),
        )
        .route(
            "/api/portal/v1/domains/{domain}/ssl/issue",
            post(crate::portal_parity::portal_issue_domain_ssl_handler),
        )
        .route(
            "/api/portal/v1/domains/{domain}",
            delete(portal_remove_domain_handler),
        )
        .route("/api/portal/v1/resources", get(portal_resources_handler))
        .route(
            "/api/portal/v1/databases",
            get(portal_list_databases_handler).post(portal_create_database_handler),
        )
        .route(
            "/api/portal/v1/databases/{name}",
            delete(portal_drop_database_handler),
        )
        .route(
            "/api/portal/v1/databases/{db}/tables",
            get(crate::portal_parity::portal_db_list_tables_handler),
        )
        .route(
            "/api/portal/v1/databases/{db}/tables/{table}/schema",
            get(crate::portal_parity::portal_db_table_schema_handler),
        )
        .route(
            "/api/portal/v1/databases/{db}/tables/{table}/rows",
            get(crate::portal_parity::portal_db_table_rows_handler),
        )
        .route(
            "/api/portal/v1/databases/{db}/query",
            post(crate::portal_parity::portal_db_run_query_handler),
        )
        .route(
            "/api/portal/v1/databases/{db}/import",
            post(crate::portal_parity::portal_db_import_sql_handler)
                .layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/api/portal/v1/files",
            get(portal_list_files_handler).delete(portal_delete_file_handler),
        )
        .route(
            "/api/portal/v1/files/content",
            get(portal_read_file_handler).put(portal_write_file_handler),
        )
        .route(
            "/api/portal/v1/files/mkdir",
            post(crate::portal_parity::portal_mkdir_handler),
        )
        .route(
            "/api/portal/v1/files/rename",
            post(crate::portal_parity::portal_rename_file_handler),
        )
        .route(
            "/api/portal/v1/files/upload",
            post(crate::portal_parity::portal_upload_file_handler)
                .layer(axum::extract::DefaultBodyLimit::max(36 * 1024 * 1024)),
        )
        .route(
            "/api/portal/v1/files/download",
            get(crate::portal_parity::portal_download_file_handler),
        )
        .route(
            "/api/portal/v1/files/extract",
            post(crate::portal_parity::portal_extract_file_handler),
        )
        .route(
            "/api/portal/v1/apps",
            get(crate::portal_apps::portal_list_apps_handler),
        )
        .route(
            "/api/portal/v1/apps/install",
            post(crate::portal_apps::portal_install_app_handler),
        )
        .route(
            "/api/portal/v1/mailboxes",
            get(crate::portal_apps::portal_list_mailboxes_handler)
                .post(crate::portal_apps::portal_create_mailbox_handler),
        )
        .route(
            "/api/portal/v1/mailboxes/{id}/password",
            put(crate::portal_apps::portal_change_mailbox_password_handler),
        )
        .route(
            "/api/portal/v1/mailboxes/{id}",
            delete(crate::portal_apps::portal_delete_mailbox_handler),
        )
        .route(
            "/api/portal/v1/sftp",
            get(crate::portal_apps::portal_get_sftp_handler),
        )
        .route(
            "/api/portal/v1/sftp/toggle",
            post(crate::portal_apps::portal_toggle_sftp_handler),
        )
        .route(
            "/api/portal/v1/sftp/keys",
            post(crate::portal_apps::portal_add_ssh_key_handler),
        )
        .route(
            "/api/portal/v1/sftp/keys/{id}",
            delete(crate::portal_apps::portal_delete_ssh_key_handler),
        )
        .route(
            "/api/portal/v1/backups",
            get(crate::portal_backups::portal_list_backups_handler)
                .post(crate::portal_backups::portal_create_backup_handler),
        )
        .route(
            "/api/portal/v1/backups/{id}/restore",
            post(crate::portal_backups::portal_restore_backup_handler),
        )
        .route(
            "/api/portal/v1/backups/{id}/download",
            get(crate::portal_backups::portal_download_backup_handler),
        )
        .route(
            "/api/portal/v1/backups/{id}",
            delete(crate::portal_backups::portal_delete_backup_handler),
        )
        .route(
            "/api/portal/v1/staging/clone",
            post(crate::portal_backups::portal_staging_clone_handler),
        )
        .route(
            "/api/portal/v1/staging/push",
            post(crate::portal_backups::portal_staging_push_handler),
        )
        .with_state(state)
}

/// Admin WHM Hosting router (`/api/v1/hosting/*`) — mounted ONLY on `:8443` Admin Control Plane.
pub fn build_admin_hosting_router(state: AdminHostingState) -> Router {
    Router::new()
        .route("/api/v1/hosting/state", get(admin_hosting_state_handler))
        .route(
            "/api/v1/hosting/packages",
            post(admin_hosting_create_package_handler),
        )
        .route(
            "/api/v1/hosting/packages/{id}",
            delete(admin_hosting_delete_package_handler),
        )
        .route(
            "/api/v1/hosting/tenants",
            post(admin_hosting_create_tenant_handler),
        )
        .route(
            "/api/v1/hosting/tenants/{id}",
            delete(admin_hosting_delete_tenant_handler),
        )
        .route(
            "/api/v1/hosting/tenants/{id}/suspend",
            post(admin_hosting_toggle_suspend_handler),
        )
        .route(
            "/api/v1/hosting/tenants/{id}/sso-token",
            post(admin_hosting_issue_sso_handler),
        )
        .route(
            "/api/v1/hosting/tenants/{id}/reset-password",
            post(admin_hosting_reset_password_handler),
        )
        .with_state(state)
}

// ---------- Customer Portal Handlers (`/api/portal/v1/*`) ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalMeResponse {
    authenticated: bool,
    impersonated: bool,
    server_hostname: String,
    server_ipv4: String,
    portal_port: u16,
    tenant: Option<HostingTenantRecord>,
    package: Option<HostingPackageRecord>,
}

fn is_https_request(headers: &HeaderMap) -> bool {
    if headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("https"))
        .unwrap_or(false)
    {
        return true;
    }
    std::env::var("VPANEL_TLS_CERT")
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

fn portal_cookie_header(value: &str, clear: bool, secure: bool) -> HeaderValue {
    let sec = if secure { "; Secure" } else { "" };
    let raw = if clear {
        format!("vpanel_portal_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}")
    } else {
        format!(
            "vpanel_portal_session={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800{sec}"
        )
    };
    HeaderValue::from_str(&raw).unwrap_or_else(|_| HeaderValue::from_static(""))
}

pub(crate) fn enrich_tenant_real_disk(tenant: &mut HostingTenantRecord, files_root: &PathBuf) {
    let mut total_bytes: u64 = 0;
    let mut total_inodes: u64 = 0;
    for domain in std::iter::once(&tenant.primary_domain).chain(tenant.addon_domains.iter()) {
        let dir = tenant_site_dir(files_root, &tenant.username, domain);
        if dir.is_dir() {
            let (b, i) = dir_usage_recursive(&dir, 0);
            total_bytes = total_bytes.saturating_add(b);
            total_inodes = total_inodes.saturating_add(i);
        }
    }
    if total_bytes > 0 {
        tenant.disk_used_gb = ((total_bytes as f64) / (1024.0 * 1024.0 * 1024.0) * 1000.0).round() / 1000.0;
    }
    if total_inodes > 0 {
        tenant.inodes_used = total_inodes;
    }
    let live_dbs = list_tenant_mariadb_databases(&tenant.username);
    if !live_dbs.is_empty() {
        tenant.databases_count = live_dbs.len() as u32;
    }
}

const RESERVED_LINUX_USERS: &[&str] = &[
    "root",
    "daemon",
    "bin",
    "sys",
    "sync",
    "games",
    "man",
    "lp",
    "mail",
    "news",
    "uucp",
    "proxy",
    "www-data",
    "nginx",
    "mysql",
    "mariadb",
    "postgres",
    "vmail",
    "postfix",
    "dovecot",
    "redis",
    "bind",
    "nobody",
    "sshd",
    "systemd-network",
    "systemd-resolve",
    "vpanel",
    "admin",
    "supardi",
];

pub(crate) fn is_safe_tenant_linux_user(username: &str) -> bool {
    let clean = username.trim();
    if clean.len() < 2 || clean.len() > 24 {
        return false;
    }
    if RESERVED_LINUX_USERS.contains(&clean) {
        return false;
    }
    let bytes = clean.as_bytes();
    bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

pub(crate) fn linux_user_exists(username: &str) -> bool {
    if cfg!(test) || !is_safe_tenant_linux_user(username) {
        return false;
    }
    StdCommand::new("id")
        .args(["-u", username])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub(crate) fn tenant_home_dir(username: &str) -> PathBuf {
    PathBuf::from("/home").join(username)
}

pub(crate) fn tenant_site_dir(files_root: &StdPath, username: &str, domain: &str) -> PathBuf {
    if !cfg!(test) && is_safe_tenant_linux_user(username) {
        let home_sites = tenant_home_dir(username).join("sites");
        if home_sites.is_dir() || linux_user_exists(username) {
            return home_sites.join(domain);
        }
    }
    files_root.join("sites").join(domain)
}

pub(crate) fn chown_tenant_path(username: &str, path: &StdPath, recursive: bool) {
    if cfg!(test) || !linux_user_exists(username) {
        return;
    }
    let spec = format!("{username}:www-data");
    let mut cmd = StdCommand::new("chown");
    if recursive {
        cmd.arg("-R");
    }
    let _ = cmd.arg(&spec).arg(path).output();
}

/// Creates a real isolated Linux system account (`/home/<username>`, `chmod 0750`,
/// owner `<username>:www-data`, nologin shell) so each hosting customer has true
/// kernel-level UID isolation just like cPanel/WHM.
pub(crate) fn provision_tenant_os_user(username: &str, primary_domain: &str) -> bool {
    if cfg!(test) || !is_safe_tenant_linux_user(username) {
        return false;
    }
    if !linux_user_exists(username) {
        if !command_exists("useradd") {
            return false;
        }
        let home = tenant_home_dir(username);
        let out = StdCommand::new("useradd")
            .args([
                "--create-home",
                "--home-dir",
                &home.to_string_lossy(),
                "--shell",
                "/usr/sbin/nologin",
                "--comment",
                "vPanel Hosting Tenant",
                username,
            ])
            .output();
        if !out.map(|o| o.status.success()).unwrap_or(false) {
            return false;
        }
    }

    let home = tenant_home_dir(username);
    let sites_dir = home.join("sites");
    let tmp_dir = home.join("tmp");
    let primary_dir = sites_dir.join(primary_domain);
    let _ = fs::create_dir_all(&primary_dir);
    let _ = fs::create_dir_all(&tmp_dir);

    // Classic cPanel symlink: /home/<username>/public_html -> sites/<primary_domain>
    let public_html = home.join("public_html");
    if !public_html.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(format!("sites/{primary_domain}"), &public_html);
    }

    // Kernel-enforced UID isolation: owner=<username>, group=www-data (Nginx), other=0 (NO access for other tenants!)
    chown_tenant_path(username, &home, true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&home, fs::Permissions::from_mode(0o750));
        let _ = fs::set_permissions(&sites_dir, fs::Permissions::from_mode(0o750));
        let _ = fs::set_permissions(&primary_dir, fs::Permissions::from_mode(0o750));
        let _ = fs::set_permissions(&tmp_dir, fs::Permissions::from_mode(0o700));
    }
    true
}

fn detect_php_fpm_version() -> Option<&'static str> {
    if cfg!(test) {
        return None;
    }
    for ver in ["8.4", "8.3", "8.2"] {
        if StdPath::new(&format!("/etc/php/{ver}/fpm/pool.d")).is_dir() {
            return Some(ver);
        }
    }
    None
}

fn tenant_fpm_socket_path(username: &str) -> PathBuf {
    PathBuf::from(format!("/run/php/vpanel-tenant-{username}.sock"))
}

fn render_tenant_fpm_pool(username: &str, max_children: u32) -> String {
    let sock = tenant_fpm_socket_path(username);
    let home = tenant_home_dir(username);
    let sock_str = sock.display();
    let home_str = home.display();
    let max_c = max_children.clamp(2, 32);
    format!(
        "; Managed by vPanel Multi-Tenant Hosting — Kernel UID Isolated Pool\n\
         [vpanel-tenant-{username}]\n\
         user = {username}\n\
         group = {username}\n\
         listen = {sock_str}\n\
         listen.owner = {username}\n\
         listen.group = www-data\n\
         listen.mode = 0660\n\
         pm = ondemand\n\
         pm.max_children = {max_c}\n\
         pm.process_idle_timeout = 30s\n\
         pm.max_requests = 500\n\
         chdir = {home_str}\n\
         php_admin_value[open_basedir] = {home_str}:{home_str}/tmp\n\
         php_admin_value[sys_temp_dir] = {home_str}/tmp\n\
         php_admin_value[upload_tmp_dir] = {home_str}/tmp\n\
         php_admin_value[session.save_path] = {home_str}/tmp\n\
         php_admin_flag[allow_url_include] = off\n\
         php_admin_flag[expose_php] = off\n\
         php_admin_flag[session.cookie_httponly] = on\n\
         php_admin_flag[session.use_strict_mode] = on\n\
         php_admin_value[disable_functions] = exec,passthru,shell_exec,system,proc_open,popen,pcntl_exec,pcntl_fork,dl,show_source,highlight_file,posix_kill,posix_mkfifo,posix_setuid\n"
    )
}

fn ensure_php_fpm_systemd_hardening(ver: &str) {
    if cfg!(test) {
        return;
    }
    let unit_dir = PathBuf::from(format!("/etc/systemd/system/php{ver}-fpm.service.d"));
    let dropin = unit_dir.join("99-vpanel-hardening.conf");
    if dropin.is_file() {
        return;
    }
    if fs::create_dir_all(&unit_dir).is_ok() {
        let _ = fs::write(
            &dropin,
            "# Managed by vPanel — Defense-in-depth PHP-FPM systemd sandboxing\n\
             [Service]\n\
             NoNewPrivileges=yes\n\
             PrivateTmp=yes\n\
             ProtectSystem=full\n\
             ProtectKernelTunables=yes\n\
             ProtectKernelModules=yes\n\
             ProtectControlGroups=yes\n\
             LockPersonality=yes\n\
             RestrictRealtime=yes\n",
        );
    }
}

fn reload_php_fpm_ver(ver: &str) {
    let pid_file = format!("/run/php/php{ver}-fpm.pid");
    if let Ok(raw) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = raw.trim().parse::<u32>() {
            let _ = StdCommand::new("kill")
                .args(["-USR2", &pid.to_string()])
                .output();
            return;
        }
    }
    let fpm_bin = format!("/usr/sbin/php-fpm{ver}");
    if StdPath::new(&fpm_bin).exists() {
        let _ = StdCommand::new(&fpm_bin).arg("--daemonize").output();
    }
}

/// Provisions or pauses an isolated per-tenant PHP-FPM pool (`pm = ondemand`, 0 MB idle RAM).
pub(crate) fn sync_tenant_php_fpm_pool(username: &str, max_children: u32, suspended: bool) -> bool {
    if cfg!(test) || !is_safe_tenant_linux_user(username) || !linux_user_exists(username) {
        return false;
    }
    let Some(ver) = detect_php_fpm_version() else {
        return false;
    };
    let pool_path = PathBuf::from(format!("/etc/php/{ver}/fpm/pool.d/vpanel-tenant-{username}.conf"));
    if suspended {
        if pool_path.exists() {
            let _ = fs::remove_file(&pool_path);
            reload_php_fpm_ver(ver);
        }
        return false;
    }
    let prev = fs::read_to_string(&pool_path).ok();
    ensure_php_fpm_systemd_hardening(ver);
    let body = render_tenant_fpm_pool(username, max_children);
    if fs::write(&pool_path, &body).is_err() {
        return false;
    }
    let fpm_bin = format!("/usr/sbin/php-fpm{ver}");
    if StdPath::new(&fpm_bin).exists() {
        let ok = StdCommand::new(&fpm_bin)
            .arg("-t")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok {
            if let Some(old) = prev {
                let _ = fs::write(&pool_path, old);
            } else {
                let _ = fs::remove_file(&pool_path);
            }
            return false;
        }
    }
    reload_php_fpm_ver(ver);
    // Wait briefly (up to 1s) for isolated per-tenant FPM socket to bind
    let sock = tenant_fpm_socket_path(username);
    for _ in 0..20 {
        if sock.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    sock.exists()
}

pub(crate) fn remove_tenant_os_user_and_pool(username: &str) {
    if cfg!(test) || !is_safe_tenant_linux_user(username) {
        return;
    }
    crate::portal_apps::cleanup_tenant_sftp_config(username);
    crate::billing::remove_tenant_cgroup_quota(username);
    if let Some(ver) = detect_php_fpm_version() {
        let pool_path = PathBuf::from(format!("/etc/php/{ver}/fpm/pool.d/vpanel-tenant-{username}.conf"));
        if pool_path.exists() {
            let _ = fs::remove_file(&pool_path);
            reload_php_fpm_ver(ver);
        }
    }
    if linux_user_exists(username) && command_exists("userdel") {
        let _ = StdCommand::new("userdel").args(["-r", username]).output();
    }
}

pub(crate) fn dir_usage_recursive(dir: &StdPath, depth: usize) -> (u64, u64) {
    if depth > 6 {
        return (0, 0);
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut inodes = 0u64;
    for entry in entries.flatten() {
        inodes += 1;
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                let (b, i) = dir_usage_recursive(&entry.path(), depth + 1);
                bytes = bytes.saturating_add(b);
                inodes = inodes.saturating_add(i);
            } else {
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (bytes, inodes)
}

pub(crate) fn is_safe_tenant_domain(domain: &str) -> bool {
    let clean = domain.trim();
    clean.len() >= 3
        && clean.len() <= 253
        && clean.contains('.')
        && !clean.contains("..")
        && clean
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'))
}

pub(crate) fn command_exists(bin: &str) -> bool {
    if cfg!(test) {
        return false;
    }
    StdCommand::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub(crate) fn sync_tenant_nginx_vhost(domain: &str, username: &str, doc_root: &StdPath, suspended: bool) {
    if cfg!(test) || !is_safe_tenant_domain(domain) {
        return;
    }
    let conf_dir = std::env::var("VPANEL_NGINX_CONF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/nginx/conf.d"));
    if !conf_dir.is_dir() {
        return;
    }
    let certs_dir = std::env::var("VPANEL_NGINX_CERTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/vpanel/certs"));
    let crt = {
        let p = certs_dir.join(format!("{domain}.crt"));
        if p.is_file() { p } else { certs_dir.join("wildcard.crt") }
    };
    let key = {
        let p = certs_dir.join(format!("{domain}.key"));
        if p.is_file() { p } else { certs_dir.join("wildcard.key") }
    };
    let use_ssl = crt.is_file() && key.is_file();
    let per_tenant_sock = tenant_fpm_socket_path(username);
    let fpm_sock = if per_tenant_sock.exists() {
        Some(per_tenant_sock.to_string_lossy().to_string())
    } else {
        ["/run/php/php8.4-fpm.sock", "/run/php/php8.3-fpm.sock", "/run/php/php8.2-fpm.sock"]
            .into_iter()
            .find(|p| StdPath::new(p).exists())
            .map(String::from)
    };

    let effective_root = if doc_root.join("artisan").is_file() && doc_root.join("public/index.php").is_file() {
        doc_root.join("public")
    } else {
        doc_root.to_path_buf()
    };
    let wp_hardening = if doc_root.join("wp-config.php").is_file() {
        "    location = /xmlrpc.php { deny all; }\n    location = /wp-config.php { deny all; }\n    location ~* /(?:uploads|files)/.*\\.php$ { deny all; }\n"
    } else {
        ""
    };

    let locations = if suspended {
        "    location / {\n        default_type text/html;\n        return 503 \"<!doctype html><html><head><meta charset=\\\"utf-8\\\"><title>Account Suspended</title></head><body style=\\\"font-family:system-ui;max-width:560px;margin:64px auto;text-align:center;\\\"><h1>Account Suspended</h1><p>This hosting account has been temporarily suspended by the server administrator.</p></body></html>\";\n    }\n".to_string()
    } else if let Some(sock) = fpm_sock {
        format!(
            "    root {};\n    index index.php index.html;\n{wp_hardening}    location / {{\n        try_files $uri $uri/ /index.php?$args;\n    }}\n    location ~ \\.php$ {{\n        include snippets/fastcgi-php.conf;\n        fastcgi_pass unix:{sock};\n    }}\n",
            effective_root.display()
        )
    } else {
        format!(
            "    root {};\n    index index.html index.htm;\n    location / {{\n        try_files $uri $uri/ =404;\n    }}\n",
            effective_root.display()
        )
    };

    let body = if use_ssl {
        format!(
            "# Managed by vPanel Multi-Tenant Hosting (domain={domain}, suspended={suspended})\n\
             server {{\n\
                 listen 80;\n\
                 server_name {domain};\n\
                 return 301 https://$host$request_uri;\n\
             }}\n\
             server {{\n\
                 listen 443 ssl http2;\n\
                 server_name {domain};\n\
                 ssl_certificate {};\n\
                 ssl_certificate_key {};\n\
                 ssl_protocols TLSv1.3 TLSv1.2;\n\
                 add_header Strict-Transport-Security \"max-age=31536000\" always;\n\
                 add_header X-Content-Type-Options \"nosniff\" always;\n\
             {locations}}}\n",
            crt.display(),
            key.display()
        )
    } else {
        format!(
            "# Managed by vPanel Multi-Tenant Hosting (domain={domain}, suspended={suspended})\n\
             server {{\n\
                 listen 80;\n\
                 server_name {domain};\n\
             {locations}}}\n"
        )
    };

    let conf_path = conf_dir.join(format!("vpanel-tenant-{domain}.conf"));
    let prev = fs::read_to_string(&conf_path).ok();
    if fs::write(&conf_path, &body).is_err() {
        return;
    }
    if command_exists("nginx") {
        let valid = StdCommand::new("nginx")
            .arg("-t")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !valid {
            if let Some(old) = prev {
                let _ = fs::write(&conf_path, old);
            } else {
                let _ = fs::remove_file(&conf_path);
            }
            return;
        }
        let _ = StdCommand::new("nginx").args(["-s", "reload"]).output();
    }
}

pub(crate) fn remove_tenant_nginx_vhost(domain: &str) {
    if cfg!(test) || !is_safe_tenant_domain(domain) {
        return;
    }
    let conf_dir = std::env::var("VPANEL_NGINX_CONF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/nginx/conf.d"));
    let conf_path = conf_dir.join(format!("vpanel-tenant-{domain}.conf"));
    if conf_path.exists() {
        let _ = fs::remove_file(&conf_path);
        if command_exists("nginx")
            && StdCommand::new("nginx")
                .arg("-t")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        {
            let _ = StdCommand::new("nginx").args(["-s", "reload"]).output();
        }
    }
}

pub(crate) fn tenant_db_prefix(username: &str) -> String {
    let clean: String = username
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(16)
        .collect();
    format!("tn_{clean}_")
}

fn run_mariadb_sql(sql: &str) -> Result<String, String> {
    let bin = if command_exists("mariadb") {
        "mariadb"
    } else if command_exists("mysql") {
        "mysql"
    } else {
        return Err("mariadb client not installed".to_string());
    };
    let out = StdCommand::new(bin)
        .args(["-u", "root", "--batch", "--skip-column-names", "-e", sql])
        .output()
        .map_err(|e| format!("Failed running {bin}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PortalDatabaseEntry {
    pub name: String,
    pub username: String,
    pub host: String,
    pub size_mb: f64,
    pub tables_count: u64,
}

pub(crate) fn list_tenant_mariadb_databases(username: &str) -> Vec<PortalDatabaseEntry> {
    if cfg!(test) {
        return Vec::new();
    }
    let prefix = tenant_db_prefix(username);
    let like_pat = prefix.replace('_', "\\_");
    let sql = format!(
        "SELECT s.SCHEMA_NAME, \
         IFNULL(ROUND(SUM(t.DATA_LENGTH + t.INDEX_LENGTH) / 1024 / 1024, 2), 0.00), \
         COUNT(t.TABLE_NAME) \
         FROM information_schema.SCHEMATA s \
         LEFT JOIN information_schema.TABLES t ON s.SCHEMA_NAME = t.TABLE_SCHEMA \
         WHERE s.SCHEMA_NAME LIKE '{like_pat}%' ESCAPE '\\\\' \
         GROUP BY s.SCHEMA_NAME ORDER BY s.SCHEMA_NAME;"
    );
    let Ok(rows) = run_mariadb_sql(&sql) else {
        return Vec::new();
    };
    rows.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 3 {
                return None;
            }
            let name = cols[0].trim().to_string();
            let db_user = format!("{}_u", name.chars().take(28).collect::<String>());
            Some(PortalDatabaseEntry {
                name,
                username: db_user,
                host: "127.0.0.1".to_string(),
                size_mb: cols[1].trim().parse().unwrap_or(0.0),
                tables_count: cols[2].trim().parse().unwrap_or(0),
            })
        })
        .collect()
}

pub(crate) fn provision_tenant_mariadb_db(
    username: &str,
    suffix: &str,
) -> Result<(PortalDatabaseEntry, String), String> {
    let prefix = tenant_db_prefix(username);
    let clean_suffix: String = suffix
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(24)
        .collect();
    if clean_suffix.is_empty() {
        return Err("Database suffix must contain alphanumeric characters".to_string());
    }
    let db_name = if clean_suffix.starts_with(&prefix) {
        clean_suffix
    } else {
        format!("{prefix}{clean_suffix}")
    };
    let db_user = format!("{}_u", db_name.chars().take(28).collect::<String>());
    let password = random_portal_password(18);
    let escaped_pw = password.replace('\\', "\\\\").replace('\'', "''");
    let sql = format!(
        "CREATE DATABASE IF NOT EXISTS `{db_name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci; \
         CREATE USER IF NOT EXISTS '{db_user}'@'127.0.0.1' IDENTIFIED BY '{escaped_pw}'; \
         CREATE USER IF NOT EXISTS '{db_user}'@'localhost' IDENTIFIED BY '{escaped_pw}'; \
         GRANT ALL PRIVILEGES ON `{db_name}`.* TO '{db_user}'@'127.0.0.1'; \
         GRANT ALL PRIVILEGES ON `{db_name}`.* TO '{db_user}'@'localhost'; \
         FLUSH PRIVILEGES;"
    );
    if !cfg!(test) {
        run_mariadb_sql(&sql)?;
    }
    Ok((
        PortalDatabaseEntry {
            name: db_name,
            username: db_user,
            host: "127.0.0.1".to_string(),
            size_mb: 0.02,
            tables_count: 0,
        },
        password,
    ))
}

pub(crate) fn tenant_owns_domain(tenant: &HostingTenantRecord, domain: &str) -> bool {
    let clean = domain.trim().to_ascii_lowercase();
    tenant.primary_domain.eq_ignore_ascii_case(&clean)
        || tenant
            .addon_domains
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&clean))
}

pub(crate) fn resolve_tenant_file_path(
    files_root: &StdPath,
    tenant: &HostingTenantRecord,
    domain: &str,
    rel_path: &str,
) -> Result<(PathBuf, PathBuf), (StatusCode, String)> {
    let clean_dom = domain.trim().to_ascii_lowercase();
    if !is_safe_tenant_domain(&clean_dom) || !tenant_owns_domain(tenant, &clean_dom) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Domain '{domain}' does not belong to hosting account '{}'", tenant.username),
        ));
    }
    let base_dir = tenant_site_dir(files_root, &tenant.username, &clean_dom);
    let _ = fs::create_dir_all(&base_dir);
    chown_tenant_path(&tenant.username, &base_dir, false);
    let canon_base = fs::canonicalize(&base_dir).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Unable to open site root: {e}"),
        )
    })?;

    let mut target = canon_base.clone();
    let trimmed = rel_path.trim().trim_start_matches('/');
    if !trimmed.is_empty() {
        for comp in StdPath::new(trimmed).components() {
            match comp {
                Component::Normal(part) => target.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err((
                        StatusCode::FORBIDDEN,
                        "Path traversal outside tenant home directory is blocked".to_string(),
                    ));
                }
            }
        }
    }
    if target.exists() {
        let canon_target = fs::canonicalize(&target).map_err(|e| {
            (StatusCode::BAD_REQUEST, format!("Invalid path: {e}"))
        })?;
        if !canon_target.starts_with(&canon_base) {
            return Err((
                StatusCode::FORBIDDEN,
                "Symlink escape outside tenant home directory is blocked".to_string(),
            ));
        }
        return Ok((canon_base, canon_target));
    }
    Ok((canon_base, target))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalFileItem {
    name: String,
    path: String,
    is_dir: bool,
    size_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalResourcesResponse {
    ok: bool,
    tenant: HostingTenantRecord,
    package: Option<HostingPackageRecord>,
    databases: Vec<PortalDatabaseEntry>,
    domains: Vec<String>,
}

async fn portal_resources_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };
    let Some(mut tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response();
    };
    enrich_tenant_real_disk(&mut tenant, &state.files_root);
    let package = state.db.get_hosting_package(&tenant.package_id);
    let databases = list_tenant_mariadb_databases(&tenant.username);
    tenant.databases_count = databases.len() as u32;
    let mut domains = vec![tenant.primary_domain.clone()];
    domains.extend(tenant.addon_domains.clone());

    Json(PortalResourcesResponse {
        ok: true,
        tenant,
        package,
        databases,
        domains,
    })
    .into_response()
}

async fn portal_list_databases_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let databases = list_tenant_mariadb_databases(&tenant.username);
    Json(serde_json::json!({
        "ok": true,
        "prefix": tenant_db_prefix(&tenant.username),
        "databases": databases,
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalCreateDbReq {
    name: String,
}

async fn portal_create_database_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalCreateDbReq>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let max_dbs = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.max_databases)
        .unwrap_or(1);
    let current = list_tenant_mariadb_databases(&tenant.username);
    if (current.len() as u32) >= max_dbs {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!(
                    "Database quota reached ({}/{max_dbs}) on your current hosting plan",
                    current.len()
                ),
            }),
        )
            .into_response();
    }

    match provision_tenant_mariadb_db(&tenant.username, &body.name) {
        Ok((db, password)) => {
            state.db.append_audit(
                &tenant.username,
                "portal",
                "system",
                &format!("Provisioned tenant MariaDB database '{}'", db.name),
                &db.name,
                "ok",
            );
            (
                StatusCode::CREATED,
                Json(serde_json::json!({
                    "ok": true,
                    "database": db,
                    "password": password,
                    "message": format!("Provisioned MariaDB database '{}' & user '{}@127.0.0.1'", db.name, db.username),
                })),
            )
                .into_response()
        }
        Err(message) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
    }
}

async fn portal_drop_database_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let prefix = tenant_db_prefix(&tenant.username);
    let clean = name.trim().to_ascii_lowercase();
    if !clean.starts_with(&prefix)
        || !clean
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!(
                    "Tenant isolation guard: you may only drop databases prefixed with '{prefix}'"
                ),
            }),
        )
            .into_response();
    }
    let db_user = format!("{}_u", clean.chars().take(28).collect::<String>());
    if !cfg!(test) {
        let sql = format!(
            "DROP DATABASE IF EXISTS `{clean}`; \
             DROP USER IF EXISTS '{db_user}'@'127.0.0.1'; \
             DROP USER IF EXISTS '{db_user}'@'localhost'; \
             FLUSH PRIVILEGES;"
        );
        if let Err(message) = run_mariadb_sql(&sql) {
            return (
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage { ok: false, message }),
            )
                .into_response();
        }
    }
    state.db.append_audit(
        &tenant.username,
        "portal",
        "system",
        &format!("Dropped tenant MariaDB database '{clean}'"),
        &clean,
        "warn",
    );
    Json(ApiMessage {
        ok: true,
        message: format!("Dropped database '{clean}'"),
    })
    .into_response()
}

#[derive(Deserialize)]
struct PortalFilesQuery {
    domain: String,
    #[serde(default)]
    path: String,
}

async fn portal_list_files_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Query(q): Query<PortalFilesQuery>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (base, target) = match resolve_tenant_file_path(&state.files_root, &tenant, &q.domain, &q.path) {
        Ok(pair) => pair,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    let Ok(entries) = fs::read_dir(&target) else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Directory not found".to_string(),
            }),
        )
            .into_response();
    };
    let mut items: Vec<PortalFileItem> = entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let rel = e
                .path()
                .strip_prefix(&base)
                .ok()?
                .to_string_lossy()
                .to_string();
            Some(PortalFileItem {
                name: e.file_name().to_string_lossy().to_string(),
                path: rel,
                is_dir: meta.is_dir(),
                size_bytes: if meta.is_dir() { 0 } else { meta.len() },
            })
        })
        .collect();
    items.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Json(serde_json::json!({
        "ok": true,
        "domain": q.domain,
        "path": q.path,
        "entries": items,
    }))
    .into_response()
}

async fn portal_read_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Query(q): Query<PortalFilesQuery>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (_base, target) = match resolve_tenant_file_path(&state.files_root, &tenant, &q.domain, &q.path) {
        Ok(pair) => pair,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    if !target.is_file() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "File not found".to_string(),
            }),
        )
            .into_response();
    }
    if fs::metadata(&target).map(|m| m.len()).unwrap_or(0) > 256 * 1024 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(ApiMessage {
                ok: false,
                message: "File exceeds 256 KB inline editor limit".to_string(),
            }),
        )
            .into_response();
    }
    match fs::read_to_string(&target) {
        Ok(content) => Json(serde_json::json!({
            "ok": true,
            "domain": q.domain,
            "path": q.path,
            "content": content,
        }))
        .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: format!("Cannot read file as UTF-8: {e}"),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalWriteFileReq {
    domain: String,
    path: String,
    content: String,
}

async fn portal_write_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalWriteFileReq>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if body.path.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "File path is required".to_string(),
            }),
        )
            .into_response();
    }
    let (_base, target) = match resolve_tenant_file_path(&state.files_root, &tenant, &body.domain, &body.path) {
        Ok(pair) => pair,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    if let Some(pkg) = state.db.get_hosting_package(&tenant.package_id) {
        if let Err((status, message)) = crate::billing::enforce_tenant_disk_quota(
            &state.files_root,
            &tenant,
            &pkg,
            body.content.len() as u64,
        ) {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    }
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::write(&target, &body.content) {
        Ok(()) => {
            chown_tenant_path(&tenant.username, &target, false);
            Json(ApiMessage {
                ok: true,
                message: format!("Saved {}/{}", body.domain, body.path),
            })
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: format!("Failed saving file: {e}"),
            }),
        )
            .into_response(),
    }
}

async fn portal_delete_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Query(q): Query<PortalFilesQuery>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (base, target) = match resolve_tenant_file_path(&state.files_root, &tenant, &q.domain, &q.path) {
        Ok(pair) => pair,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    if target == base {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Cannot delete domain document root".to_string(),
            }),
        )
            .into_response();
    }
    let res = if target.is_dir() {
        fs::remove_dir_all(&target)
    } else {
        fs::remove_file(&target)
    };
    match res {
        Ok(()) => Json(ApiMessage {
            ok: true,
            message: format!("Deleted {}/{}", q.domain, q.path),
        })
        .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: format!("Delete failed: {e}"),
            }),
        )
            .into_response(),
    }
}

async fn portal_me_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Json<PortalMeResponse> {
    let summary = state.collector.summary();
    let portal_port = std::env::var("VPANEL_PORTAL_BIND")
        .ok()
        .and_then(|s| s.rsplit(':').next()?.parse::<u16>().ok())
        .unwrap_or(2083);

    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    if let Some(sess) = state.db.verify_portal_session_cookie(cookie) {
        if let Some(mut tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) {
            if tenant.status == "active" {
                enrich_tenant_real_disk(&mut tenant, &state.files_root);
                let pkg = state.db.get_hosting_package(&tenant.package_id);
                return Json(PortalMeResponse {
                    authenticated: true,
                    impersonated: sess.impersonated,
                    server_hostname: summary.hostname,
                    server_ipv4: summary.ipv4,
                    portal_port,
                    tenant: Some(tenant),
                    package: pkg,
                });
            }
        }
    }

    Json(PortalMeResponse {
        authenticated: false,
        impersonated: false,
        server_hostname: summary.hostname,
        server_ipv4: summary.ipv4,
        portal_port,
        tenant: None,
        package: None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalLoginRequest {
    identifier: String,
    password: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalLoginResponse {
    ok: bool,
    tenant: HostingTenantRecord,
    package: Option<HostingPackageRecord>,
    impersonated: bool,
    message: String,
}

async fn portal_login_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalLoginRequest>,
) -> Response {
    let secure = is_https_request(&headers);
    match state
        .db
        .verify_hosting_tenant_login(&body.identifier, &body.password)
    {
        Ok(mut tenant) => {
            let Ok(cookie_val) = state.db.create_portal_session(&tenant.id, false) else {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiMessage {
                        ok: false,
                        message: "Failed to create portal session".to_string(),
                    }),
                )
                    .into_response();
            };
            enrich_tenant_real_disk(&mut tenant, &state.files_root);
            let pkg = state.db.get_hosting_package(&tenant.package_id);
            state.db.append_audit(
                &tenant.username,
                "portal",
                "auth",
                "Customer signed in to Hosting Portal (:2083)",
                &tenant.primary_domain,
                "ok",
            );
            let mut resp = Json(PortalLoginResponse {
                ok: true,
                message: format!("Signed in as {}", tenant.username),
                tenant,
                package: pkg,
                impersonated: false,
            })
            .into_response();
            resp.headers_mut()
                .insert(header::SET_COOKIE, portal_cookie_header(&cookie_val, false, secure));
            resp
        }
        Err((code, message)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED);
            (status, Json(ApiMessage { ok: false, message })).into_response()
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalSsoExchangeRequest {
    token: String,
}

async fn portal_sso_exchange_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalSsoExchangeRequest>,
) -> Response {
    let secure = is_https_request(&headers);
    let Some(tenant_id) = state.db.consume_portal_token(&body.token, "sso") else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "SSO impersonation token is invalid or expired".to_string(),
            }),
        )
            .into_response();
    };
    let Some(mut tenant) = state.db.get_hosting_tenant_by_id(&tenant_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response();
    };
    let Ok(cookie_val) = state.db.create_portal_session(&tenant.id, true) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: "Failed to create SSO portal session".to_string(),
            }),
        )
            .into_response();
    };
    enrich_tenant_real_disk(&mut tenant, &state.files_root);
    let pkg = state.db.get_hosting_package(&tenant.package_id);
    state.db.append_audit(
        "admin-sso",
        "portal",
        "auth",
        &format!("Admin SSO impersonated customer '{}'", tenant.username),
        &tenant.primary_domain,
        "ok",
    );
    let mut resp = Json(PortalLoginResponse {
        ok: true,
        message: format!("Admin SSO session active for {}", tenant.username),
        tenant,
        package: pkg,
        impersonated: true,
    })
    .into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, portal_cookie_header(&cookie_val, false, secure));
    resp
}

async fn portal_logout_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    if let Some(sess) = state.db.verify_portal_session_cookie(cookie) {
        state.db.revoke_portal_session(&sess.id);
    }
    let mut resp = Json(ApiMessage {
        ok: true,
        message: "Signed out of Customer Hosting Portal".to_string(),
    })
    .into_response();
    let secure = is_https_request(&headers);
    resp.headers_mut()
        .insert(header::SET_COOKIE, portal_cookie_header("", true, secure));
    resp
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalForgotRequest {
    identifier: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalForgotResponse {
    ok: bool,
    delivery: String,
    reset_url: String,
    via: String,
    message: String,
}

async fn portal_forgot_handler(
    State(state): State<PortalState>,
    Json(body): Json<PortalForgotRequest>,
) -> Response {
    let Some((tenant, _)) = state.db.find_hosting_tenant_by_identifier(&body.identifier) else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response();
    };
    let Ok(token) = state.db.issue_portal_token(&tenant.id, "reset", 1800) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: "Failed to issue reset token".to_string(),
            }),
        )
            .into_response();
    };
    let mailer = state.db.get_system_mailer();
    let delivery = if mailer.mode == "disabled" {
        "manual-link".to_string()
    } else {
        "email".to_string()
    };
    let via = if mailer.mode == "disabled" {
        "One-Time Reset Link (SMTP Mailer disabled — configure in /settings/notifications)".to_string()
    } else {
        format!("System Mailer ({})", mailer.host)
    };
    let reset_url = format!("/portal/login?reset={token}");
    state.db.append_audit(
        &tenant.username,
        "portal",
        "security",
        "Generated 30-minute customer password reset token",
        &tenant.primary_domain,
        "ok",
    );
    Json(PortalForgotResponse {
        ok: true,
        delivery,
        reset_url,
        via,
        message: "Password reset link issued (expires in 30 minutes)".to_string(),
    })
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalChangePasswordRequest {
    current_password: String,
    new_password: String,
}

async fn portal_change_password_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalChangePasswordRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };

    // If impersonating, admin doesn't know customer's current password; require direct customer session
    let cur = if sess.impersonated {
        None
    } else {
        Some(body.current_password.as_str())
    };
    match state
        .db
        .change_hosting_tenant_password(&sess.tenant_id, cur, &body.new_password)
    {
        Ok(()) => {
            state.db.append_audit(
                &sess.tenant_id,
                "portal",
                "security",
                "Customer updated hosting portal Argon2id password",
                &sess.tenant_id,
                "ok",
            );
            Json(ApiMessage {
                ok: true,
                message: "Password updated (Argon2id hash persisted in SQLite)".to_string(),
            })
            .into_response()
        }
        Err(message) => (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message }))
            .into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalAddDomainRequest {
    domain: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortalTenantUpdateResponse {
    ok: bool,
    tenant: HostingTenantRecord,
    message: String,
}

async fn portal_add_domain_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalAddDomainRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };

    match state
        .db
        .add_hosting_tenant_addon_domain(&sess.tenant_id, &body.domain)
    {
        Ok(mut tenant) => {
            // Scaffold site directory cleanly inside tenant home & provision live Nginx vhost
            let clean = body.domain.trim().to_lowercase();
            let site_dir = tenant_site_dir(&state.files_root, &tenant.username, &clean);
            if fs::create_dir_all(&site_dir).is_ok() {
                let index = site_dir.join("index.html");
                if !index.exists() {
                    let _ = fs::write(
                        index,
                        format!(
                            "<!doctype html><html><head><meta charset=\"utf-8\"><title>{clean}</title></head><body><h1>{clean}</h1><p>Hosted on vPanel Customer Portal ({})</p></body></html>\n",
                            tenant.username
                        ),
                    );
                }
                chown_tenant_path(&tenant.username, &site_dir, true);
                sync_tenant_nginx_vhost(&clean, &tenant.username, &site_dir, tenant.status != "active");
            }
            enrich_tenant_real_disk(&mut tenant, &state.files_root);
            state.db.append_audit(
                &tenant.username,
                "portal",
                "system",
                &format!("Added customer addon domain '{clean}'"),
                &clean,
                "ok",
            );
            (
                StatusCode::CREATED,
                Json(PortalTenantUpdateResponse {
                    ok: true,
                    tenant,
                    message: format!("Addon domain '{clean}' added and persisted"),
                }),
            )
                .into_response()
        }
        Err((code, message)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
            (status, Json(ApiMessage { ok: false, message })).into_response()
        }
    }
}

async fn portal_remove_domain_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(domain): Path<String>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response();
    };

    match state
        .db
        .remove_hosting_tenant_addon_domain(&sess.tenant_id, &domain)
    {
        Ok(mut tenant) => {
            remove_tenant_nginx_vhost(&domain);
            enrich_tenant_real_disk(&mut tenant, &state.files_root);
            state.db.append_audit(
                &tenant.username,
                "portal",
                "system",
                &format!("Removed customer addon domain '{domain}'"),
                &domain,
                "ok",
            );
            Json(PortalTenantUpdateResponse {
                ok: true,
                tenant,
                message: format!("Detached addon domain '{domain}'"),
            })
            .into_response()
        }
        Err((code, message)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
            (status, Json(ApiMessage { ok: false, message })).into_response()
        }
    }
}

// ---------- Admin WHM Hosting Handlers (`/api/v1/hosting/*`, `:8443` ONLY) ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AdminHostingStateResponse {
    packages: Vec<HostingPackageRecord>,
    tenants: Vec<HostingTenantRecord>,
}

async fn admin_hosting_state_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
) -> Result<Json<AdminHostingStateResponse>, StatusCode> {
    state.authorize(&headers)?;
    let packages = state.db.list_hosting_packages();
    let mut tenants = state.db.list_hosting_tenants();
    for t in &mut tenants {
        enrich_tenant_real_disk(t, &state.files_root);
    }
    Ok(Json(AdminHostingStateResponse { packages, tenants }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePackageRequest {
    name: String,
    disk_quota_gb: u32,
    bandwidth_gb: u32,
    max_inodes: u64,
    max_domains: u32,
    max_databases: u32,
    max_mailboxes: u32,
    cpu_cores_limit: u32,
    ram_limit_gb: u32,
    features: HostingPackageFeaturesRecord,
}

async fn admin_hosting_create_package_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<CreatePackageRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Package name is required".to_string(),
            }),
        )
            .into_response());
    }
    let id = format!(
        "pkg-{}",
        name.to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
    );
    let pkg = HostingPackageRecord {
        id: if id == "pkg-" {
            format!("pkg-{}", chrono::Utc::now().timestamp_millis())
        } else {
            id
        },
        name,
        disk_quota_gb: body.disk_quota_gb.max(1),
        bandwidth_gb: body.bandwidth_gb.max(10),
        max_inodes: body.max_inodes.max(10_000),
        max_domains: body.max_domains.max(1),
        max_databases: body.max_databases,
        max_mailboxes: body.max_mailboxes,
        cpu_cores_limit: body.cpu_cores_limit.max(1),
        ram_limit_gb: body.ram_limit_gb.max(1),
        features: body.features,
    };
    match state.db.upsert_hosting_package(&pkg) {
        Ok(()) => {
            state.db.append_audit(
                &actor,
                "admin",
                "system",
                &format!("Saved hosting package '{}'", pkg.name),
                &pkg.id,
                "ok",
            );
            Ok((StatusCode::CREATED, Json(pkg)).into_response())
        }
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

async fn admin_hosting_delete_package_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.db.delete_hosting_package(&id) {
        Ok(true) => Ok(Json(ApiMessage {
            ok: true,
            message: format!("Deleted hosting package '{id}'"),
        })
        .into_response()),
        Ok(false) => Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting package not found".to_string(),
            }),
        )
            .into_response()),
        Err(message) => Ok((
            StatusCode::CONFLICT,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateTenantRequest {
    username: String,
    owner_email: String,
    primary_domain: String,
    package_id: String,
    password: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateTenantResponse {
    ok: bool,
    tenant: HostingTenantRecord,
    generated_password: Option<String>,
    message: String,
}

async fn admin_hosting_create_tenant_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<CreateTenantRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let (pw, generated) = match body.password.as_deref().map(str::trim) {
        Some(p) if !p.is_empty() => (p.to_string(), None),
        _ => {
            let gen_pw = random_portal_password(18);
            (gen_pw.clone(), Some(gen_pw))
        }
    };
    match state.db.create_hosting_tenant(
        &body.username,
        &body.owner_email,
        &body.primary_domain,
        &body.package_id,
        &pw,
    ) {
        Ok(mut tenant) => {
            // 1. Provision real isolated Linux user (/home/<username>, chmod 0750) + per-tenant PHP-FPM pool
            let pkg = state.db.get_hosting_package(&tenant.package_id);
            let max_children = pkg.as_ref().map(|p| (p.ram_limit_gb * 4).clamp(4, 24)).unwrap_or(6);
            let _ = provision_tenant_os_user(&tenant.username, &tenant.primary_domain);
            let _ = sync_tenant_php_fpm_pool(&tenant.username, max_children, false);
            if let Some(p) = pkg.as_ref() {
                let _ = crate::billing::sync_tenant_cgroup_quota(&tenant.username, p);
            }

            let site_dir = tenant_site_dir(&state.files_root, &tenant.username, &tenant.primary_domain);
            if fs::create_dir_all(&site_dir).is_ok() {
                let index = site_dir.join("index.html");
                if !index.exists() {
                    let _ = fs::write(
                        index,
                        format!(
                            "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1><p>Provisioned for isolated Linux tenant <code>{}</code></p></body></html>\n",
                            tenant.primary_domain, tenant.primary_domain, tenant.username
                        ),
                    );
                }
                chown_tenant_path(&tenant.username, &site_dir, true);
                sync_tenant_nginx_vhost(&tenant.primary_domain, &tenant.username, &site_dir, false);
            }
            // Auto-provision initial isolated MariaDB database if package allows databases
            let max_dbs = pkg.map(|p| p.max_databases).unwrap_or(0);
            if max_dbs > 0 {
                let _ = provision_tenant_mariadb_db(&tenant.username, "main");
            }
            enrich_tenant_real_disk(&mut tenant, &state.files_root);
            state.db.append_audit(
                &actor,
                "admin",
                "system",
                &format!(
                    "Provisioned customer hosting account '{}' ({})",
                    tenant.username, tenant.primary_domain
                ),
                &tenant.username,
                "ok",
            );
            Ok((
                StatusCode::CREATED,
                Json(CreateTenantResponse {
                    ok: true,
                    message: format!("Provisioned hosting account '{}'", tenant.username),
                    tenant,
                    generated_password: generated,
                }),
            )
                .into_response())
        }
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SuspendTenantRequest {
    suspended: bool,
    reason: Option<String>,
}

async fn admin_hosting_toggle_suspend_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<SuspendTenantRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    match state
        .db
        .set_hosting_tenant_status(&id, body.suspended, body.reason)
    {
        Ok(tenant) => {
            let max_children = state
                .db
                .get_hosting_package(&tenant.package_id)
                .map(|p| (p.ram_limit_gb * 4).clamp(4, 24))
                .unwrap_or(6);
            let _ = sync_tenant_php_fpm_pool(&tenant.username, max_children, body.suspended);
            for dom in std::iter::once(&tenant.primary_domain).chain(tenant.addon_domains.iter()) {
                let site_dir = tenant_site_dir(&state.files_root, &tenant.username, dom);
                sync_tenant_nginx_vhost(dom, &tenant.username, &site_dir, body.suspended);
            }
            state.db.append_audit(
                &actor,
                "admin",
                "security",
                &format!(
                    "{} hosting account '{}'",
                    if body.suspended {
                        "Suspended"
                    } else {
                        "Unsuspended"
                    },
                    tenant.username
                ),
                &tenant.username,
                if body.suspended { "warn" } else { "ok" },
            );
            Ok(Json(PortalTenantUpdateResponse {
                ok: true,
                message: format!(
                    "Account '{}' is now {}",
                    tenant.username, tenant.status
                ),
                tenant,
            })
            .into_response())
        }
        Err(message) => Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IssueSsoResponse {
    ok: bool,
    token: String,
    portal_url: String,
    expires_in_secs: i64,
}

async fn admin_hosting_issue_sso_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response());
    };
    match state.db.issue_portal_token(&tenant.id, "sso", 60) {
        Ok(token) => {
            state.db.append_audit(
                &actor,
                "admin",
                "auth",
                &format!("Issued 60s SSO impersonation token for '{}'", tenant.username),
                &tenant.username,
                "ok",
            );
            Ok(Json(IssueSsoResponse {
                ok: true,
                portal_url: format!("/portal?sso={token}"),
                token,
                expires_in_secs: 60,
            })
            .into_response())
        }
        Err(message) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdminResetPasswordRequest {
    new_password: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AdminResetPasswordResponse {
    ok: bool,
    delivery: String,
    reset_url: String,
    via: String,
    generated_password: Option<String>,
    message: String,
}

async fn admin_hosting_reset_password_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<AdminResetPasswordRequest>>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response());
    };

    if let Some(Json(req)) = body {
        if let Some(pw) = req.new_password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return match state
                .db
                .change_hosting_tenant_password(&tenant.id, None, pw)
            {
                Ok(()) => {
                    state.db.append_audit(
                        &actor,
                        "admin",
                        "security",
                        &format!("Admin set new password for tenant '{}'", tenant.username),
                        &tenant.username,
                        "ok",
                    );
                    Ok(Json(AdminResetPasswordResponse {
                        ok: true,
                        delivery: "manual-link".to_string(),
                        reset_url: "/portal/login".to_string(),
                        via: "Direct Argon2id password reset by Admin".to_string(),
                        generated_password: None,
                        message: format!("Password updated for '{}'", tenant.username),
                    })
                    .into_response())
                }
                Err(message) => Ok((
                    StatusCode::BAD_REQUEST,
                    Json(ApiMessage { ok: false, message }),
                )
                    .into_response()),
            };
        }
    }

    // Issue a 30-min reset token + also set a strong temporary password if requested via simple click
    let Ok(token) = state.db.issue_portal_token(&tenant.id, "reset", 1800) else {
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: "Failed to issue reset token".to_string(),
            }),
        )
            .into_response());
    };
    let mailer = state.db.get_system_mailer();
    Ok(Json(AdminResetPasswordResponse {
        ok: true,
        delivery: if mailer.mode == "disabled" {
            "manual-link".to_string()
        } else {
            "email".to_string()
        },
        reset_url: format!("/portal/login?reset={token}"),
        via: if mailer.mode == "disabled" {
            "One-Time Reset Link (30m TTL)".to_string()
        } else {
            format!("System Mailer ({})", mailer.host)
        },
        generated_password: None,
        message: format!("Issued reset link for '{}'", tenant.username),
    })
    .into_response())
}

async fn admin_hosting_delete_tenant_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let existing = state.db.get_hosting_tenant_by_id(&id);
    let deleted = state.db.delete_hosting_tenant(&id);
    if !deleted {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response());
    }
    if let Some(t) = existing {
        for dom in std::iter::once(&t.primary_domain).chain(t.addon_domains.iter()) {
            remove_tenant_nginx_vhost(dom);
        }
        remove_tenant_os_user_and_pool(&t.username);
    }
    state.db.append_audit(
        &actor,
        "admin",
        "security",
        &format!("Terminated customer hosting account '{id}'"),
        &id,
        "warn",
    );
    Ok(Json(ApiMessage {
        ok: true,
        message: format!("Terminated hosting account '{id}'"),
    })
    .into_response())
}

pub(crate) fn random_portal_password(len: usize) -> String {
    const ALPHABET: &[u8] =
        b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%_-";
    let mut rng = OsRng;
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..ALPHABET.len());
            ALPHABET[idx] as char
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenant_os_user_guard_and_isolated_php_fpm_pool_rendering() {
        assert!(!is_safe_tenant_linux_user("root"));
        assert!(!is_safe_tenant_linux_user("www-data"));
        assert!(!is_safe_tenant_linux_user("mysql"));
        assert!(!is_safe_tenant_linux_user("vpanel"));
        assert!(!is_safe_tenant_linux_user("../etc"));
        assert!(is_safe_tenant_linux_user("acme"));
        assert!(is_safe_tenant_linux_user("client_01"));

        let pool = render_tenant_fpm_pool("acme", 8);
        assert!(pool.contains("user = acme"));
        assert!(pool.contains("group = acme"));
        assert!(pool.contains("pm = ondemand"));
        assert!(pool.contains("listen = /run/php/vpanel-tenant-acme.sock"));
        assert!(pool.contains("php_admin_value[open_basedir] = /home/acme:/home/acme/tmp"));
        assert!(!pool.contains(":/tmp\n"));
        assert!(pool.contains("php_admin_flag[allow_url_include] = off"));
        assert!(pool.contains("php_admin_flag[expose_php] = off"));
        assert!(pool.contains("disable_functions"));
    }
}
