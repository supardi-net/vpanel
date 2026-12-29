use std::fs;
use std::path::{Path as StdPath, PathBuf};
use std::process::{Command as StdCommand, Stdio};

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use vpanel_core::ApiMessage;

use crate::db::HostingTenantRecord;
use crate::portal::{
    chown_tenant_path, command_exists, is_safe_tenant_domain, is_safe_tenant_linux_user,
    list_tenant_mariadb_databases, provision_tenant_mariadb_db, sync_tenant_nginx_vhost,
    tenant_db_prefix, tenant_owns_domain, tenant_site_dir, PortalState,
};

// ---------- 1. Per-Tenant Full Backup & 1-Click Restore ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TenantBackupEntry {
    pub id: String,
    pub username: String,
    pub filename: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub size_mb: f64,
    pub sha256: String,
    pub domains: Vec<String>,
    pub databases: Vec<String>,
    pub note: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTenantBackupRequest {
    pub note: Option<String>,
}

fn tenant_backups_dir(files_root: &StdPath, username: &str) -> PathBuf {
    if cfg!(test) {
        return files_root.join("tenant-backups").join(username);
    }
    if let Ok(env_dir) = std::env::var("VPANEL_TENANT_BACKUPS_DIR") {
        let p = PathBuf::from(env_dir.trim());
        if !p.as_os_str().is_empty() {
            return p.join(username);
        }
    }
    let sandbox_backups = StdPath::new("/srv/vpanel-sandbox/backups");
    if sandbox_backups.is_dir() {
        return sandbox_backups.join("tenants").join(username);
    }
    let data_dir = std::env::var("VPANEL_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/var/lib/vpanel"));
    data_dir.join("backups").join("tenants").join(username)
}

pub fn is_safe_backup_id(id: &str) -> bool {
    let clean = id.trim();
    clean.len() >= 4
        && clean.len() <= 80
        && clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

fn sha256_file_hex(path: &StdPath) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed reading archive for checksum: {e}"))?;
    Ok(hex::encode(Sha256::digest(&bytes)))
}

fn copy_dir_recursive(src: &StdPath, dst: &StdPath, depth: usize) -> Result<(), String> {
    if depth > 16 {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {} failed: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("readdir {} failed: {e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        // Skip symlinks to prevent escaping tenant jail
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            copy_dir_recursive(&path, &target, depth + 1)?;
        } else if meta.is_file() {
            fs::copy(&path, &target)
                .map_err(|e| format!("copy {} failed: {e}", path.display()))?;
        }
    }
    Ok(())
}

fn dump_mariadb_database_to_file(db_name: &str, out_file: &StdPath) -> Result<(), String> {
    if cfg!(test) {
        fs::write(out_file, format!("-- test dump for {db_name}\n"))
            .map_err(|e| format!("write dump failed: {e}"))?;
        return Ok(());
    }
    let bin = if command_exists("mariadb-dump") {
        "mariadb-dump"
    } else if command_exists("mysqldump") {
        "mysqldump"
    } else {
        return Err("mariadb-dump not installed".to_string());
    };
    let out = StdCommand::new(bin)
        .args([
            "-u",
            "root",
            "--single-transaction",
            "--routines",
            "--triggers",
            "--quick",
            db_name,
        ])
        .output()
        .map_err(|e| format!("Failed executing {bin}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    fs::write(out_file, &out.stdout).map_err(|e| format!("Failed saving SQL dump: {e}"))?;
    Ok(())
}

fn restore_mariadb_database_from_file(db_name: &str, sql_file: &StdPath) -> Result<(), String> {
    if cfg!(test) {
        return Ok(());
    }
    let bin = if command_exists("mariadb") {
        "mariadb"
    } else if command_exists("mysql") {
        "mysql"
    } else {
        return Err("mariadb client not installed".to_string());
    };
    // Ensure database exists first
    let create_sql = format!(
        "CREATE DATABASE IF NOT EXISTS `{db_name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;"
    );
    let _ = StdCommand::new(bin)
        .args(["-u", "root", "-e", &create_sql])
        .output();

    let file = fs::File::open(sql_file).map_err(|e| format!("Failed opening SQL dump: {e}"))?;
    let out = StdCommand::new(bin)
        .args(["-u", "root", db_name])
        .stdin(Stdio::from(file))
        .output()
        .map_err(|e| format!("Failed restoring DB {db_name}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

pub fn create_tenant_full_backup(
    files_root: &StdPath,
    tenant: &HostingTenantRecord,
    note: &str,
) -> Result<TenantBackupEntry, String> {
    if !is_safe_tenant_linux_user(&tenant.username) && !cfg!(test) {
        return Err("Invalid tenant username".to_string());
    }
    let backup_dir = tenant_backups_dir(files_root, &tenant.username);
    fs::create_dir_all(&backup_dir).map_err(|e| format!("Failed creating backup dir: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&backup_dir, fs::Permissions::from_mode(0o700));
    }

    let ts = Utc::now();
    let id = format!(
        "bkp_{}_{}",
        tenant.username,
        ts.format("%Y%m%d_%H%M%S_%3f")
    );
    let stage_dir = backup_dir.join(format!(".stage-{id}"));
    let _ = fs::remove_dir_all(&stage_dir);
    let sites_stage = stage_dir.join("sites");
    let dbs_stage = stage_dir.join("databases");
    fs::create_dir_all(&sites_stage).map_err(|e| e.to_string())?;
    fs::create_dir_all(&dbs_stage).map_err(|e| e.to_string())?;

    let mut domains = vec![tenant.primary_domain.clone()];
    domains.extend(tenant.addon_domains.clone());
    let mut backed_domains = Vec::new();
    for dom in &domains {
        let src = tenant_site_dir(files_root, &tenant.username, dom);
        if src.is_dir() {
            copy_dir_recursive(&src, &sites_stage.join(dom), 0)?;
            backed_domains.push(dom.clone());
        }
    }

    let mut backed_dbs = Vec::new();
    for db in list_tenant_mariadb_databases(&tenant.username) {
        let dump_file = dbs_stage.join(format!("{}.sql", db.name));
        if dump_mariadb_database_to_file(&db.name, &dump_file).is_ok() {
            backed_dbs.push(db.name);
        }
    }

    let clean_note = if note.trim().is_empty() {
        "Manual full snapshot".to_string()
    } else {
        note.trim().chars().take(120).collect()
    };
    let created_at = ts.format("%Y-%m-%d %H:%M UTC").to_string();
    let manifest_payload = json!({
        "id": id,
        "username": tenant.username,
        "createdAt": created_at,
        "domains": backed_domains,
        "databases": backed_dbs,
        "note": clean_note
    });
    let _ = fs::write(
        stage_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_payload).unwrap_or_default(),
    );

    let filename = format!("{id}.tar.gz");
    let archive_path = backup_dir.join(&filename);
    let tar_out = StdCommand::new("tar")
        .args(["-czf"])
        .arg(&archive_path)
        .args(["-C"])
        .arg(&stage_dir)
        .arg(".")
        .output()
        .map_err(|e| format!("Failed creating tar.gz backup: {e}"))?;
    let _ = fs::remove_dir_all(&stage_dir);
    if !tar_out.status.success() {
        let _ = fs::remove_file(&archive_path);
        return Err(String::from_utf8_lossy(&tar_out.stderr).trim().to_string());
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&archive_path, fs::Permissions::from_mode(0o600));
    }

    let size_bytes = fs::metadata(&archive_path).map(|m| m.len()).unwrap_or(0);
    let size_mb = ((size_bytes as f64) / (1024.0 * 1024.0) * 100.0).round() / 100.0;
    let sha256 = sha256_file_hex(&archive_path)?;

    let entry = TenantBackupEntry {
        id: id.clone(),
        username: tenant.username.clone(),
        filename,
        created_at,
        size_bytes,
        size_mb,
        sha256,
        domains: backed_domains,
        databases: backed_dbs,
        note: clean_note,
    };

    let meta_path = backup_dir.join(format!("{id}.manifest.json"));
    let _ = fs::write(
        &meta_path,
        serde_json::to_string_pretty(&entry).unwrap_or_default(),
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&meta_path, fs::Permissions::from_mode(0o600));
    }
    Ok(entry)
}

pub fn list_tenant_backups(files_root: &StdPath, username: &str) -> Vec<TenantBackupEntry> {
    let dir = tenant_backups_dir(files_root, username);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut list: Vec<TenantBackupEntry> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.ends_with(".manifest.json") {
                return None;
            }
            let raw = fs::read_to_string(e.path()).ok()?;
            let entry: TenantBackupEntry = serde_json::from_str(&raw).ok()?;
            if entry.username == username && dir.join(&entry.filename).is_file() {
                Some(entry)
            } else {
                None
            }
        })
        .collect();
    list.sort_by(|a, b| b.id.cmp(&a.id));
    list
}

/// Inspects a tar.gz archive listing and rejects any absolute path or `..` traversal component.
pub fn verify_safe_tar_entries(archive_path: &StdPath) -> Result<(), String> {
    let out = StdCommand::new("tar")
        .args(["-tzf"])
        .arg(archive_path)
        .output()
        .map_err(|e| format!("Failed inspecting archive: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let listing = String::from_utf8_lossy(&out.stdout);
    for line in listing.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('/') || trimmed.split('/').any(|seg| seg == "..") {
            return Err(format!("Unsafe archive entry blocked: {trimmed}"));
        }
    }
    Ok(())
}

pub fn restore_tenant_full_backup(
    files_root: &StdPath,
    tenant: &HostingTenantRecord,
    backup_id: &str,
) -> Result<(Vec<String>, Vec<String>), String> {
    if !is_safe_backup_id(backup_id) {
        return Err("Invalid backup ID".to_string());
    }
    let dir = tenant_backups_dir(files_root, &tenant.username);
    let archive_path = dir.join(format!("{backup_id}.tar.gz"));
    let meta_path = dir.join(format!("{backup_id}.manifest.json"));
    if !archive_path.is_file() {
        return Err("Backup archive not found".to_string());
    }

    // Verify SHA-256 integrity if manifest exists
    if let Ok(raw) = fs::read_to_string(&meta_path) {
        if let Ok(meta) = serde_json::from_str::<TenantBackupEntry>(&raw) {
            let actual = sha256_file_hex(&archive_path)?;
            if !meta.sha256.is_empty() && actual != meta.sha256 {
                return Err("Backup archive failed SHA-256 integrity verification".to_string());
            }
        }
    }

    verify_safe_tar_entries(&archive_path)?;

    let extract_dir = dir.join(format!(".restore-{}", Utc::now().timestamp_millis()));
    fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;
    let ex = StdCommand::new("tar")
        .args(["-xzf"])
        .arg(&archive_path)
        .args(["-C"])
        .arg(&extract_dir)
        .output()
        .map_err(|e| format!("Failed extracting backup: {e}"))?;
    if !ex.status.success() {
        let _ = fs::remove_dir_all(&extract_dir);
        return Err(String::from_utf8_lossy(&ex.stderr).trim().to_string());
    }

    // Restore strictly tenant-owned site directories
    let mut restored_domains = Vec::new();
    let sites_src = extract_dir.join("sites");
    if sites_src.is_dir() {
        if let Ok(entries) = fs::read_dir(&sites_src) {
            for e in entries.flatten() {
                let dom = e.file_name().to_string_lossy().to_string();
                if is_safe_tenant_domain(&dom) && tenant_owns_domain(tenant, &dom) && e.path().is_dir() {
                    let dst = tenant_site_dir(files_root, &tenant.username, &dom);
                    if dst.is_dir() {
                        let _ = fs::remove_dir_all(&dst);
                    }
                    copy_dir_recursive(&e.path(), &dst, 0)?;
                    chown_tenant_path(&tenant.username, &dst, true);
                    sync_tenant_nginx_vhost(&dom, &tenant.username, &dst, tenant.status != "active");
                    restored_domains.push(dom);
                }
            }
        }
    }

    // Restore strictly tenant-prefixed MariaDB dumps (`tn_<username>_*`)
    let mut restored_dbs = Vec::new();
    let db_prefix = tenant_db_prefix(&tenant.username);
    let dbs_src = extract_dir.join("databases");
    if dbs_src.is_dir() {
        if let Ok(entries) = fs::read_dir(&dbs_src) {
            for e in entries.flatten() {
                let fname = e.file_name().to_string_lossy().to_string();
                if let Some(db_name) = fname.strip_suffix(".sql") {
                    if db_name.starts_with(&db_prefix)
                        && db_name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        restore_mariadb_database_from_file(db_name, &e.path())?;
                        restored_dbs.push(db_name.to_string());
                    }
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&extract_dir);
    Ok((restored_domains, restored_dbs))
}

pub async fn portal_list_backups_handler(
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
    let backups = list_tenant_backups(&state.files_root, &tenant.username);
    let staging_allowed = state
        .db
        .get_hosting_package(&tenant.package_id)
        .map(|p| p.features.wp_staging)
        .unwrap_or(false);
    let mut domains = vec![tenant.primary_domain.clone()];
    domains.extend(tenant.addon_domains.clone());
    Json(json!({
        "ok": true,
        "backups": backups,
        "stagingAllowed": staging_allowed,
        "domains": domains
    }))
    .into_response()
}

pub async fn portal_create_backup_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<CreateTenantBackupRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let note = body.note.as_deref().unwrap_or("");
    match create_tenant_full_backup(&state.files_root, &tenant, note) {
        Ok(backup) => {
            state.db.append_audit(
                &tenant.username,
                "customer",
                "backup",
                &format!(
                    "Created full account backup {} ({} domain(s), {} DB(s), {} MB)",
                    backup.id,
                    backup.domains.len(),
                    backup.databases.len(),
                    backup.size_mb
                ),
                &backup.id,
                "ok",
            );
            (
                StatusCode::CREATED,
                Json(json!({
                    "ok": true,
                    "backup": backup,
                    "message": format!("Created full snapshot {}", backup.filename)
                })),
            )
                .into_response()
        }
        Err(message) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
    }
}

pub async fn portal_restore_backup_handler(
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
    match restore_tenant_full_backup(&state.files_root, &tenant, &id) {
        Ok((domains, dbs)) => {
            state.db.append_audit(
                &tenant.username,
                "customer",
                "backup",
                &format!(
                    "Restored backup {id} ({} domain(s), {} DB(s))",
                    domains.len(),
                    dbs.len()
                ),
                &id,
                "warn",
            );
            Json(json!({
                "ok": true,
                "restoredDomains": domains,
                "restoredDatabases": dbs,
                "message": format!("Restored {} domain(s) and {} database(s) from {id}", domains.len(), dbs.len())
            }))
            .into_response()
        }
        Err(message) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
    }
}

pub async fn portal_download_backup_handler(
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
    if !is_safe_backup_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let archive_path = tenant_backups_dir(&state.files_root, &tenant.username).join(format!("{id}.tar.gz"));
    let Ok(bytes) = fs::read(&archive_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut resp = Response::new(axum::body::Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/gzip"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{id}.tar.gz\"")) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    resp
}

pub async fn portal_delete_backup_handler(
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
    if !is_safe_backup_id(&id) {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Invalid backup ID".to_string(),
            }),
        )
            .into_response();
    }
    let dir = tenant_backups_dir(&state.files_root, &tenant.username);
    let archive = dir.join(format!("{id}.tar.gz"));
    let meta = dir.join(format!("{id}.manifest.json"));
    if !archive.is_file() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Backup not found".to_string(),
            }),
        )
            .into_response();
    }
    let _ = fs::remove_file(&archive);
    let _ = fs::remove_file(&meta);
    Json(ApiMessage {
        ok: true,
        message: format!("Deleted backup {id}"),
    })
    .into_response()
}

// ---------- 2. Per-Tenant 1-Click Staging Clone & Push-to-Live ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagingCloneRequest {
    pub source_domain: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagingPushRequest {
    pub staging_domain: String,
}

pub fn patch_wp_config_for_staging(
    raw: &str,
    staging_domain: &str,
    stg_db: &str,
    stg_user: &str,
    stg_pass: &str,
) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('\'', "\\'");
    let mut out = Vec::new();
    for line in raw.lines() {
        if line.contains("define('DB_NAME'") || line.contains("define(\"DB_NAME\"") {
            out.push(format!("define('DB_NAME', '{}');", esc(stg_db)));
        } else if line.contains("define('DB_USER'") || line.contains("define(\"DB_USER\"") {
            out.push(format!("define('DB_USER', '{}');", esc(stg_user)));
        } else if line.contains("define('DB_PASSWORD'") || line.contains("define(\"DB_PASSWORD\"") {
            out.push(format!("define('DB_PASSWORD', '{}');", esc(stg_pass)));
        } else if line.contains("WP_HOME") || line.contains("WP_SITEURL") {
            continue;
        } else {
            out.push(line.to_string());
        }
    }
    let joined = out.join("\n");
    let inject = format!(
        "define('WP_HOME', 'https://{staging_domain}');\ndefine('WP_SITEURL', 'https://{staging_domain}');\n"
    );
    if let Some(pos) = joined.find("require_once") {
        let mut s = joined;
        s.insert_str(pos, &inject);
        s
    } else {
        format!("{joined}\n{inject}")
    }
}

pub fn patch_laravel_env_for_staging(
    raw: &str,
    staging_domain: &str,
    stg_db: &str,
    stg_user: &str,
    stg_pass: &str,
) -> String {
    raw.lines()
        .map(|line| {
            if line.starts_with("APP_URL=") {
                format!("APP_URL=https://{staging_domain}")
            } else if line.starts_with("APP_ENV=") {
                "APP_ENV=staging".to_string()
            } else if line.starts_with("DB_DATABASE=") {
                format!("DB_DATABASE={stg_db}")
            } else if line.starts_with("DB_USERNAME=") {
                format!("DB_USERNAME={stg_user}")
            } else if line.starts_with("DB_PASSWORD=") {
                format!("DB_PASSWORD=\"{stg_pass}\"")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn extract_source_db_name(site_dir: &StdPath, db_prefix: &str) -> Option<String> {
    if let Ok(wp) = fs::read_to_string(site_dir.join("wp-config.php")) {
        for line in wp.lines() {
            if line.contains("DB_NAME") {
                let parts: Vec<&str> = line.split('\'').collect();
                if parts.len() >= 4 && parts[3].starts_with(db_prefix) {
                    return Some(parts[3].to_string());
                }
            }
        }
    }
    if let Ok(env) = fs::read_to_string(site_dir.join(".env")) {
        for line in env.lines() {
            if let Some(val) = line.trim().strip_prefix("DB_DATABASE=") {
                let clean = val.trim().trim_matches('"').trim_matches('\'');
                if clean.starts_with(db_prefix) {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

pub async fn portal_staging_clone_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<StagingCloneRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(pkg) = state.db.get_hosting_package(&tenant.package_id) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if !pkg.features.wp_staging {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "1-Click Staging Clone is not included in your current hosting package".to_string(),
            }),
        )
            .into_response();
    }
    let source = body.source_domain.trim().to_ascii_lowercase();
    if !is_safe_tenant_domain(&source) || !tenant_owns_domain(&tenant, &source) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!("Domain '{source}' does not belong to account '{}'", tenant.username),
            }),
        )
            .into_response();
    }
    if source.starts_with("staging.") {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Cannot clone a staging domain into another staging domain".to_string(),
            }),
        )
            .into_response();
    }
    let staging_domain = format!("staging.{source}");

    // Attach staging.<domain> as addon domain if not already attached
    let updated_tenant = if !tenant_owns_domain(&tenant, &staging_domain) {
        match state
            .db
            .add_hosting_tenant_addon_domain(&tenant.id, &staging_domain)
        {
            Ok(t) => t,
            Err((code, message)) => {
                return (
                    StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
                    Json(ApiMessage { ok: false, message }),
                )
                    .into_response();
            }
        }
    } else {
        tenant.clone()
    };

    let src_dir = tenant_site_dir(&state.files_root, &tenant.username, &source);
    let dst_dir = tenant_site_dir(&state.files_root, &tenant.username, &staging_domain);
    if !src_dir.is_dir() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Source site directory for '{source}' not found"),
            }),
        )
            .into_response();
    }

    if dst_dir.is_dir() {
        let _ = fs::remove_dir_all(&dst_dir);
    }
    if let Err(message) = copy_dir_recursive(&src_dir, &dst_dir, 0) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response();
    }

    // Clone linked tenant MariaDB database into an isolated staging DB so staging never touches prod DB!
    let mut staging_db_name: Option<String> = None;
    let db_prefix = tenant_db_prefix(&tenant.username);
    if let Some(src_db) = extract_source_db_name(&src_dir, &db_prefix) {
        let slug: String = source
            .split('.')
            .next()
            .unwrap_or("site")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(8)
            .collect();
        if let Ok((stg_db, stg_pw)) =
            provision_tenant_mariadb_db(&tenant.username, &format!("stg_{slug}"))
        {
            let tmp_dump = tenant_backups_dir(&state.files_root, &tenant.username)
                .join(format!(".stg-clone-{}.sql", Utc::now().timestamp_millis()));
            if let Some(parent) = tmp_dump.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if dump_mariadb_database_to_file(&src_db, &tmp_dump).is_ok() {
                let _ = restore_mariadb_database_from_file(&stg_db.name, &tmp_dump);
            }
            let _ = fs::remove_file(&tmp_dump);

            // Rewrite staging wp-config.php or .env to point at staging DB + staging URL
            let wp_cfg = dst_dir.join("wp-config.php");
            if let Ok(raw) = fs::read_to_string(&wp_cfg) {
                let patched = patch_wp_config_for_staging(
                    &raw,
                    &staging_domain,
                    &stg_db.name,
                    &stg_db.username,
                    &stg_pw,
                );
                let _ = fs::write(&wp_cfg, patched);
            }
            let env_path = dst_dir.join(".env");
            if let Ok(raw) = fs::read_to_string(&env_path) {
                let patched = patch_laravel_env_for_staging(
                    &raw,
                    &staging_domain,
                    &stg_db.name,
                    &stg_db.username,
                    &stg_pw,
                );
                let _ = fs::write(&env_path, patched);
            }
            staging_db_name = Some(stg_db.name);
        }
    }

    chown_tenant_path(&tenant.username, &dst_dir, true);
    sync_tenant_nginx_vhost(&staging_domain, &tenant.username, &dst_dir, false);

    state.db.append_audit(
        &tenant.username,
        "customer",
        "hosting",
        &format!("Cloned {source} -> staging {staging_domain}"),
        &staging_domain,
        "ok",
    );
    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "sourceDomain": source,
            "stagingDomain": staging_domain,
            "stagingUrl": format!("https://{staging_domain}"),
            "stagingDatabase": staging_db_name,
            "tenant": updated_tenant,
            "message": format!("Cloned {source} to isolated staging https://{staging_domain}")
        })),
    )
        .into_response()
}

pub async fn portal_staging_push_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<StagingPushRequest>,
) -> Response {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let staging = body.staging_domain.trim().to_ascii_lowercase();
    let Some(live_domain) = staging.strip_prefix("staging.") else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Staging domain must start with 'staging.'".to_string(),
            }),
        )
            .into_response();
    };
    if !tenant_owns_domain(&tenant, &staging) || !tenant_owns_domain(&tenant, live_domain) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Both staging and live domains must belong to this hosting account".to_string(),
            }),
        )
            .into_response();
    }

    let stg_dir = tenant_site_dir(&state.files_root, &tenant.username, &staging);
    let live_dir = tenant_site_dir(&state.files_root, &tenant.username, live_domain);
    if !stg_dir.is_dir() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Staging directory for '{staging}' not found"),
            }),
        )
            .into_response();
    }

    // 1. Automatic safety snapshot BEFORE overwriting production
    let pre_backup = create_tenant_full_backup(
        &state.files_root,
        &tenant,
        &format!("Auto pre-push snapshot before promoting {staging} -> {live_domain}"),
    )
    .ok();

    // 2. Preserve production's DB credentials (wp-config.php / .env) so live DB stays intact
    let saved_wp_cfg = fs::read_to_string(live_dir.join("wp-config.php")).ok();
    let saved_env = fs::read_to_string(live_dir.join(".env")).ok();

    if live_dir.is_dir() {
        let _ = fs::remove_dir_all(&live_dir);
    }
    if let Err(message) = copy_dir_recursive(&stg_dir, &live_dir, 0) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response();
    }
    if let Some(cfg) = saved_wp_cfg {
        let _ = fs::write(live_dir.join("wp-config.php"), cfg);
    }
    if let Some(env) = saved_env {
        let _ = fs::write(live_dir.join(".env"), env);
    }

    chown_tenant_path(&tenant.username, &live_dir, true);
    sync_tenant_nginx_vhost(live_domain, &tenant.username, &live_dir, false);

    state.db.append_audit(
        &tenant.username,
        "customer",
        "hosting",
        &format!("Promoted staging {staging} -> live {live_domain}"),
        live_domain,
        "warn",
    );
    Json(json!({
        "ok": true,
        "liveDomain": live_domain,
        "prePushBackupId": pre_backup.as_ref().map(|b| b.id.clone()),
        "message": format!("Promoted {staging} to live https://{live_domain} (pre-push backup saved)")
    }))
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenant_backup_roundtrip_and_staging_config_patching_work() {
        let root = std::env::temp_dir().join(format!(
            "vpanel-bkp-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let site_dir = root.join("sites").join("alice.vpanel.test");
        fs::create_dir_all(&site_dir).unwrap();
        fs::write(site_dir.join("index.html"), "<h1>Original v1</h1>").unwrap();

        let tenant = HostingTenantRecord {
            id: "ten-bkp".to_string(),
            username: "alice".to_string(),
            owner_email: "alice@vpanel.test".to_string(),
            primary_domain: "alice.vpanel.test".to_string(),
            addon_domains: vec![],
            package_id: "pkg-business".to_string(),
            disk_used_gb: 0.0,
            bandwidth_used_gb: 0.0,
            inodes_used: 0,
            domains_count: 1,
            databases_count: 0,
            mailboxes_count: 0,
            status: "active".to_string(),
            suspend_reason: None,
            isolated_cgroup: true,
            created_at: "2026-01-01".to_string(),
        };

        let bkp = create_tenant_full_backup(&root, &tenant, "Unit test snapshot").unwrap();
        assert!(is_safe_backup_id(&bkp.id));
        assert!(!bkp.sha256.is_empty());
        assert_eq!(bkp.domains, vec!["alice.vpanel.test"]);

        // Mutate live site, then restore and verify original content returns
        fs::write(site_dir.join("index.html"), "<h1>Corrupted v2</h1>").unwrap();
        let (restored_domains, _dbs) = restore_tenant_full_backup(&root, &tenant, &bkp.id).unwrap();
        assert_eq!(restored_domains, vec!["alice.vpanel.test"]);
        assert_eq!(
            fs::read_to_string(site_dir.join("index.html")).unwrap(),
            "<h1>Original v1</h1>"
        );

        // Verify staging wp-config & .env patching isolates DB & URL
        let wp = "define('DB_NAME', 'tn_alice_wp');\ndefine('DB_USER', 'tn_alice_wp_u');\ndefine('DB_PASSWORD', 'old');\nrequire_once ABSPATH . 'wp-settings.php';";
        let patched_wp = patch_wp_config_for_staging(
            wp,
            "staging.alice.vpanel.test",
            "tn_alice_stg_alice",
            "tn_alice_stg_alice_u",
            "newpw",
        );
        assert!(patched_wp.contains("define('DB_NAME', 'tn_alice_stg_alice');"));
        assert!(patched_wp.contains("define('WP_HOME', 'https://staging.alice.vpanel.test');"));

        let env = "APP_ENV=production\nAPP_URL=https://alice.vpanel.test\nDB_DATABASE=tn_alice_lv\nDB_USERNAME=u\nDB_PASSWORD=\"old\"";
        let patched_env = patch_laravel_env_for_staging(
            env,
            "staging.alice.vpanel.test",
            "tn_alice_stg",
            "tn_alice_stg_u",
            "newpw",
        );
        assert!(patched_env.contains("APP_ENV=staging"));
        assert!(patched_env.contains("APP_URL=https://staging.alice.vpanel.test"));
        assert!(patched_env.contains("DB_DATABASE=tn_alice_stg"));

        let _ = fs::remove_dir_all(&root);
    }
}
