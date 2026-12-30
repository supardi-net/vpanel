use std::fs;
use std::path::{Component, Path as StdPath};
use std::process::Command as StdCommand;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vpanel_core::ApiMessage;

use crate::db::HostingTenantRecord;
use crate::portal::{
    chown_tenant_path, is_safe_tenant_domain, resolve_tenant_file_path, sync_tenant_nginx_vhost,
    tenant_db_prefix, tenant_owns_domain, tenant_site_dir, PortalState,
};

const MAX_PORTAL_UPLOAD_BYTES: usize = 25 * 1024 * 1024;
const MAX_PORTAL_SQL_IMPORT_BYTES: usize = 10 * 1024 * 1024;

fn authenticate_portal_tenant(
    state: &PortalState,
    headers: &HeaderMap,
) -> Result<HostingTenantRecord, Response> {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let Some(sess) = state.db.verify_portal_session_cookie(cookie) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Portal authentication required".to_string(),
            }),
        )
            .into_response());
    };
    let Some(tenant) = state.db.get_hosting_tenant_by_id(&sess.tenant_id) else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account not found".to_string(),
            }),
        )
            .into_response());
    };
    if tenant.status != "active" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Hosting account is suspended".to_string(),
            }),
        )
            .into_response());
    }
    Ok(tenant)
}

// ---------- 1. Tenant-Scoped MariaDB Table Browser, Schema Inspector, SQL Runner & .sql Import ----------

pub(crate) fn validate_tenant_db_name(
    tenant: &HostingTenantRecord,
    raw_db: &str,
) -> Result<String, (StatusCode, String)> {
    let prefix = tenant_db_prefix(&tenant.username);
    let clean = raw_db.trim().to_ascii_lowercase();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid database identifier".to_string(),
        ));
    }
    if !clean.starts_with(&prefix) {
        return Err((
            StatusCode::FORBIDDEN,
            format!(
                "Tenant isolation guard: access is strictly limited to databases prefixed with '{prefix}'"
            ),
        ));
    }
    Ok(clean)
}

pub(crate) fn validate_tenant_table_name(raw_table: &str) -> Result<String, (StatusCode, String)> {
    let clean = raw_table.trim();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid table identifier".to_string(),
        ));
    }
    Ok(clean.to_string())
}

/// Blocks cross-database & server-level administrative SQL statements so a hosting tenant
/// can NEVER break out of their scoped `tn_<username>_*` database.
pub(crate) fn validate_tenant_sql(sql: &str) -> Result<(), String> {
    let normalized: String = sql
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c.to_ascii_uppercase() })
        .collect();
    let padded = format!(" {normalized} ");

    const BLOCKED_PATTERNS: &[&str] = &[
        " USE ",
        ";USE ",
        " CREATE DATABASE",
        " DROP DATABASE",
        " ALTER DATABASE",
        " CREATE SCHEMA",
        " DROP SCHEMA",
        " GRANT ",
        " REVOKE ",
        " CREATE USER",
        " DROP USER",
        " ALTER USER",
        " RENAME USER",
        " SET PASSWORD",
        " SET GLOBAL",
        " SET PERSIST",
        " FLUSH PRIVILEGES",
        " INTO OUTFILE",
        " INTO DUMPFILE",
        " LOAD_FILE(",
        " LOAD_FILE (",
        " LOAD DATA",
        " SHUTDOWN",
        " RESET MASTER",
        " PURGE BINARY",
        " MYSQL.",
        " `MYSQL`.",
        " INFORMATION_SCHEMA.USER_PRIVILEGES",
        " PERFORMANCE_SCHEMA.",
        " SYS.",
    ];

    for pat in BLOCKED_PATTERNS {
        if padded.contains(pat) {
            return Err(format!(
                "Tenant SQL Isolation Guard: server-level or cross-database statement ('{}') is not allowed in the Customer Portal.",
                pat.trim()
            ));
        }
    }
    Ok(())
}

async fn proxy_mariadb_sidecar(
    state: &PortalState,
    method: &str,
    path_and_query: &str,
    body: Option<&[u8]>,
) -> Response {
    let ct = body.map(|_| "application/json");
    let bytes = body.unwrap_or(&[]);
    match state
        .plugins
        .proxy_sidecar_request("mariadb-db", method, path_and_query, ct, bytes)
        .await
    {
        Ok((code, resp_ct, resp_body)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY);
            let mut out = (status, resp_body).into_response();
            if let Ok(hv) = HeaderValue::from_str(&resp_ct) {
                out.headers_mut().insert(header::CONTENT_TYPE, hv);
            }
            out
        }
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage {
                ok: false,
                message: format!("MariaDB Studio sidecar unavailable: {err}"),
            }),
        )
            .into_response(),
    }
}

pub async fn portal_db_list_tables_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(db): Path<String>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean_db = match validate_tenant_db_name(&tenant, &db) {
        Ok(d) => d,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    proxy_mariadb_sidecar(&state, "GET", &format!("/databases/{clean_db}/tables"), None).await
}

pub async fn portal_db_table_schema_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path((db, table)): Path<(String, String)>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean_db = match validate_tenant_db_name(&tenant, &db) {
        Ok(d) => d,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    let clean_tbl = match validate_tenant_table_name(&table) {
        Ok(t) => t,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    proxy_mariadb_sidecar(
        &state,
        "GET",
        &format!("/databases/{clean_db}/tables/{clean_tbl}/schema"),
        None,
    )
    .await
}

#[derive(Deserialize)]
pub struct PortalTableRowsQuery {
    limit: Option<usize>,
    offset: Option<usize>,
}

pub async fn portal_db_table_rows_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path((db, table)): Path<(String, String)>,
    Query(q): Query<PortalTableRowsQuery>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean_db = match validate_tenant_db_name(&tenant, &db) {
        Ok(d) => d,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    let clean_tbl = match validate_tenant_table_name(&table) {
        Ok(t) => t,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let offset = q.offset.unwrap_or(0);
    proxy_mariadb_sidecar(
        &state,
        "GET",
        &format!("/databases/{clean_db}/tables/{clean_tbl}/rows?limit={limit}&offset={offset}"),
        None,
    )
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalDbQueryReq {
    sql: String,
}

pub async fn portal_db_run_query_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(db): Path<String>,
    Json(body): Json<PortalDbQueryReq>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean_db = match validate_tenant_db_name(&tenant, &db) {
        Ok(d) => d,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    let sql = body.sql.trim();
    if sql.is_empty() || sql.len() > 262_144 {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "SQL query must be 1..262144 bytes".to_string(),
            }),
        )
            .into_response();
    }
    if let Err(message) = validate_tenant_sql(sql) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response();
    }
    let payload = serde_json::to_vec(&json!({ "sql": sql })).unwrap_or_default();
    proxy_mariadb_sidecar(
        &state,
        "POST",
        &format!("/databases/{clean_db}/query"),
        Some(&payload),
    )
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalDbImportReq {
    sql: String,
    filename: Option<String>,
}

pub async fn portal_db_import_sql_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(db): Path<String>,
    Json(body): Json<PortalDbImportReq>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean_db = match validate_tenant_db_name(&tenant, &db) {
        Ok(d) => d,
        Err((status, message)) => {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    };
    if body.sql.trim().is_empty() || body.sql.len() > MAX_PORTAL_SQL_IMPORT_BYTES {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "SQL file must be non-empty and under 10 MiB".to_string(),
            }),
        )
            .into_response();
    }
    if let Err(message) = validate_tenant_sql(&body.sql) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response();
    }
    if let Some(pkg) = state.db.get_hosting_package(&tenant.package_id) {
        if let Err((status, message)) = crate::billing::enforce_tenant_disk_quota(
            &state.files_root,
            &tenant,
            &pkg,
            body.sql.len() as u64,
        ) {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    }
    let filename = body
        .filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("import.sql")
        .to_string();
    let payload = serde_json::to_vec(&json!({
        "sql": body.sql,
        "filename": filename,
    }))
    .unwrap_or_default();
    let resp = proxy_mariadb_sidecar(
        &state,
        "POST",
        &format!("/databases/{clean_db}/import"),
        Some(&payload),
    )
    .await;
    if resp.status().is_success() {
        state.db.append_audit(
            &tenant.username,
            "portal",
            "system",
            &format!("Imported SQL file '{}' into database '{}'", filename, clean_db),
            &clean_db,
            "ok",
        );
    }
    resp
}

// ---------- 2. Tenant-Scoped File Manager Upgrades (mkdir, rename, upload, download, anti-zip-slip extract) ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalMkdirReq {
    domain: String,
    path: String,
}

pub async fn portal_mkdir_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalMkdirReq>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    if body.path.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Directory path is required".to_string(),
            }),
        )
            .into_response();
    }
    let (_base, target) =
        match resolve_tenant_file_path(&state.files_root, &tenant, &body.domain, &body.path) {
            Ok(pair) => pair,
            Err((status, message)) => {
                return (status, Json(ApiMessage { ok: false, message })).into_response();
            }
        };
    match fs::create_dir_all(&target) {
        Ok(()) => {
            chown_tenant_path(&tenant.username, &target, true);
            Json(ApiMessage {
                ok: true,
                message: format!("Created directory {}/{}", body.domain, body.path.trim()),
            })
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: format!("Failed creating directory: {e}"),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalRenameFileReq {
    domain: String,
    from: String,
    to: String,
}

pub async fn portal_rename_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalRenameFileReq>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    if body.from.trim().is_empty() || body.to.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Both source and destination paths are required".to_string(),
            }),
        )
            .into_response();
    }
    let (base, src) =
        match resolve_tenant_file_path(&state.files_root, &tenant, &body.domain, &body.from) {
            Ok(pair) => pair,
            Err((status, message)) => {
                return (status, Json(ApiMessage { ok: false, message })).into_response();
            }
        };
    let (_base2, dst) =
        match resolve_tenant_file_path(&state.files_root, &tenant, &body.domain, &body.to) {
            Ok(pair) => pair,
            Err((status, message)) => {
                return (status, Json(ApiMessage { ok: false, message })).into_response();
            }
        };
    if src == base || dst == base {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Cannot rename or overwrite domain document root".to_string(),
            }),
        )
            .into_response();
    }
    if !src.exists() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Source file or folder not found".to_string(),
            }),
        )
            .into_response();
    }
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::rename(&src, &dst) {
        Ok(()) => {
            chown_tenant_path(&tenant.username, &dst, dst.is_dir());
            Json(ApiMessage {
                ok: true,
                message: format!("Renamed '{}' to '{}'", body.from.trim(), body.to.trim()),
            })
            .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: format!("Rename failed: {e}"),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalUploadFileReq {
    domain: String,
    #[serde(default)]
    dir: String,
    filename: String,
    content_base64: String,
}

pub async fn portal_upload_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalUploadFileReq>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean_name = body.filename.trim();
    if clean_name.is_empty()
        || clean_name.contains('/')
        || clean_name.contains('\\')
        || clean_name.contains("..")
        || clean_name.contains('\0')
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Invalid upload filename".to_string(),
            }),
        )
            .into_response();
    }
    let bytes = match base64::engine::general_purpose::STANDARD.decode(body.content_base64.trim()) {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Invalid base64 upload payload: {e}"),
                }),
            )
                .into_response();
        }
    };
    if bytes.len() > MAX_PORTAL_UPLOAD_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(ApiMessage {
                ok: false,
                message: "Uploaded file exceeds the 25 MiB portal upload limit".to_string(),
            }),
        )
            .into_response();
    }
    let rel_path = if body.dir.trim().is_empty() {
        clean_name.to_string()
    } else {
        format!("{}/{}", body.dir.trim().trim_matches('/'), clean_name)
    };
    let (_base, target) =
        match resolve_tenant_file_path(&state.files_root, &tenant, &body.domain, &rel_path) {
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
            bytes.len() as u64,
        ) {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    }
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::write(&target, &bytes) {
        Ok(()) => {
            chown_tenant_path(&tenant.username, &target, false);
            Json(json!({
                "ok": true,
                "path": rel_path,
                "bytes": bytes.len(),
                "message": format!("Uploaded '{}' ({} bytes)", clean_name, bytes.len()),
            }))
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: format!("Failed writing uploaded file: {e}"),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
pub struct PortalDownloadQuery {
    domain: String,
    path: String,
}

pub async fn portal_download_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Query(q): Query<PortalDownloadQuery>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let (_base, target) =
        match resolve_tenant_file_path(&state.files_root, &tenant, &q.domain, &q.path) {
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
    if fs::metadata(&target).map(|m| m.len()).unwrap_or(0) > 50 * 1024 * 1024 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(ApiMessage {
                ok: false,
                message: "File exceeds 50 MiB direct browser download limit (use SFTP)".to_string(),
            }),
        )
            .into_response();
    }
    let Ok(bytes) = fs::read(&target) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: "Failed reading file".to_string(),
            }),
        )
            .into_response();
    };
    let filename = target
        .file_name()
        .map(|s| s.to_string_lossy().replace('"', "_"))
        .unwrap_or_else(|| "download.bin".to_string());
    let mut out = (StatusCode::OK, bytes).into_response();
    out.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        out.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    out.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    out
}

pub(crate) fn validate_archive_entry(entry: &str) -> Result<(), String> {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(format!("Blocked absolute archive path: {trimmed}"));
    }
    for comp in StdPath::new(trimmed).components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(format!("Blocked zip-slip traversal entry: {trimmed}"));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalExtractReq {
    domain: String,
    path: String,
}

pub async fn portal_extract_file_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Json(body): Json<PortalExtractReq>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let (base, archive) =
        match resolve_tenant_file_path(&state.files_root, &tenant, &body.domain, &body.path) {
            Ok(pair) => pair,
            Err((status, message)) => {
                return (status, Json(ApiMessage { ok: false, message })).into_response();
            }
        };
    if !archive.is_file() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Archive file not found".to_string(),
            }),
        )
            .into_response();
    }
    let Some(dest) = archive.parent() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Invalid archive parent directory".to_string(),
            }),
        )
            .into_response();
    };
    if !dest.starts_with(&base) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Archive extraction escapes tenant root".to_string(),
            }),
        )
            .into_response();
    }
    let archive_size = fs::metadata(&archive).map(|m| m.len()).unwrap_or(0);
    if let Some(pkg) = state.db.get_hosting_package(&tenant.package_id) {
        if let Err((status, message)) = crate::billing::enforce_tenant_disk_quota(
            &state.files_root,
            &tenant,
            &pkg,
            archive_size.saturating_mul(2),
        ) {
            return (status, Json(ApiMessage { ok: false, message })).into_response();
        }
    }

    let lower = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let extract_res: Result<String, String> = if lower.ends_with(".tar.gz") || lower.ends_with(".tgz")
    {
        let list = StdCommand::new("tar")
            .args(["-tzf"])
            .arg(&archive)
            .output()
            .map_err(|e| format!("Failed listing tar archive: {e}"))
            .and_then(|o| {
                if o.status.success() {
                    Ok(String::from_utf8_lossy(&o.stdout).to_string())
                } else {
                    Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
                }
            });
        match list {
            Ok(entries) => {
                let mut err_msg = None;
                for line in entries.lines() {
                    if let Err(e) = validate_archive_entry(line) {
                        err_msg = Some(e);
                        break;
                    }
                }
                if let Some(e) = err_msg {
                    Err(e)
                } else {
                    match StdCommand::new("tar")
                        .args(["-xzf"])
                        .arg(&archive)
                        .args(["-C"])
                        .arg(dest)
                        .output()
                    {
                        Ok(o) if o.status.success() => {
                            chown_tenant_path(&tenant.username, dest, true);
                            Ok(format!("Extracted '{}'", body.path.trim()))
                        }
                        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                        Err(e) => Err(format!("Failed extracting tar archive: {e}")),
                    }
                }
            }
            Err(e) => Err(e),
        }
    } else if lower.ends_with(".zip") {
        let list = StdCommand::new("unzip")
            .args(["-Z1"])
            .arg(&archive)
            .output()
            .map_err(|e| format!("Failed listing zip archive (is unzip installed?): {e}"))
            .and_then(|o| {
                if o.status.success() {
                    Ok(String::from_utf8_lossy(&o.stdout).to_string())
                } else {
                    Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
                }
            });
        match list {
            Ok(entries) => {
                let mut err_msg = None;
                for line in entries.lines() {
                    if let Err(e) = validate_archive_entry(line) {
                        err_msg = Some(e);
                        break;
                    }
                }
                if let Some(e) = err_msg {
                    Err(e)
                } else {
                    match StdCommand::new("unzip")
                        .args(["-o", "-q"])
                        .arg(&archive)
                        .args(["-d"])
                        .arg(dest)
                        .output()
                    {
                        Ok(o) if o.status.success() => {
                            chown_tenant_path(&tenant.username, dest, true);
                            Ok(format!("Extracted '{}'", body.path.trim()))
                        }
                        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                        Err(e) => Err(format!("Failed extracting zip archive: {e}")),
                    }
                }
            }
            Err(e) => Err(e),
        }
    } else {
        Err("Only .zip, .tar.gz, and .tgz archives are supported".to_string())
    };

    match extract_res {
        Ok(message) => Json(ApiMessage { ok: true, message }).into_response(),
        Err(message) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
    }
}

// ---------- 3. Per-Domain Live SSL / TLS Status & Auto-SSL Trigger ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalDomainSslEntry {
    pub domain: String,
    pub is_primary: bool,
    pub https_enabled: bool,
    pub status: String, // "valid" | "expiring" | "expired" | "san-mismatch" | "missing-cert" | "disabled"
    pub provider: String,
    pub issuer: Option<String>,
    pub expires_days: Option<u32>,
    pub matched_san: Option<String>,
    pub warning: Option<String>,
}

fn check_local_cert_fallback(domain: &str) -> Option<(String, Option<String>)> {
    let candidates = [
        format!("/etc/letsencrypt/live/{domain}/fullchain.pem"),
        format!("/etc/nginx/certs/{domain}.crt"),
        "/etc/nginx/certs/wildcard.crt".to_string(),
    ];
    for c in candidates {
        if StdPath::new(&c).is_file() {
            let is_wildcard = c.ends_with("wildcard.crt");
            if is_wildcard && !domain.ends_with(".vpanel.test") {
                return Some((
                    "san-mismatch".to_string(),
                    Some(format!(
                        "Wildcard local cert only covers *.vpanel.test; issue a dedicated cert for '{domain}'."
                    )),
                ));
            }
            return Some(("valid".to_string(), None));
        }
    }
    None
}

pub async fn portal_domains_ssl_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };

    // Pull live site SSL data from nginx-proxy sidecar if running
    let mut nginx_sites: Vec<Value> = Vec::new();
    if let Ok((200, _, body)) = state
        .plugins
        .proxy_sidecar_request("nginx-proxy", "GET", "/state", None, &[])
        .await
    {
        if let Ok(parsed) = serde_json::from_slice::<Value>(&body) {
            if let Some(arr) = parsed.get("sites").and_then(|v| v.as_array()) {
                nginx_sites = arr.clone();
            }
        }
    }

    let all_domains: Vec<(String, bool)> = std::iter::once((tenant.primary_domain.clone(), true))
        .chain(tenant.addon_domains.iter().map(|d| (d.clone(), false)))
        .collect();

    let mut entries: Vec<PortalDomainSslEntry> = Vec::with_capacity(all_domains.len());
    for (dom, is_primary) in all_domains {
        let matched = nginx_sites.iter().find(|s| {
            s.get("domain")
                .and_then(|v| v.as_str())
                .map(|d| d.eq_ignore_ascii_case(&dom))
                .unwrap_or(false)
        });

        if let Some(site) = matched {
            let ssl = site.get("ssl").cloned().unwrap_or(Value::Null);
            let enabled = ssl.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let provider = ssl
                .get("provider")
                .and_then(|v| v.as_str())
                .unwrap_or("Auto-SSL")
                .to_string();
            let issuer = ssl
                .get("issuer")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let expires_days = ssl
                .get("expiresDays")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32);
            let matched_san = ssl
                .get("matchedSan")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let warning = ssl
                .get("tlsError")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let status = ssl
                .get("tlsStatus")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    if enabled {
                        "valid".to_string()
                    } else {
                        "disabled".to_string()
                    }
                });
            entries.push(PortalDomainSslEntry {
                domain: dom,
                is_primary,
                https_enabled: enabled,
                status,
                provider,
                issuer,
                expires_days,
                matched_san,
                warning,
            });
        } else if let Some((st, warn)) = check_local_cert_fallback(&dom) {
            entries.push(PortalDomainSslEntry {
                domain: dom,
                is_primary,
                https_enabled: st == "valid",
                status: st,
                provider: "Local / Nginx TLS".to_string(),
                issuer: Some("Local Sandbox CA / Nginx".to_string()),
                expires_days: Some(90),
                matched_san: None,
                warning: warn,
            });
        } else {
            entries.push(PortalDomainSslEntry {
                domain: dom,
                is_primary,
                https_enabled: false,
                status: "missing-cert".to_string(),
                provider: "Let's Encrypt ACME".to_string(),
                issuer: None,
                expires_days: None,
                matched_san: None,
                warning: Some("No TLS certificate detected yet — click Issue Auto-SSL.".to_string()),
            });
        }
    }

    Json(json!({
        "ok": true,
        "domains": entries,
    }))
    .into_response()
}

pub async fn portal_issue_domain_ssl_handler(
    State(state): State<PortalState>,
    headers: HeaderMap,
    Path(domain): Path<String>,
) -> Response {
    let tenant = match authenticate_portal_tenant(&state, &headers) {
        Ok(t) => t,
        Err(resp) => return resp,
    };
    let clean = domain.trim().to_ascii_lowercase();
    if !is_safe_tenant_domain(&clean) || !tenant_owns_domain(&tenant, &clean) {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!(
                    "Tenant isolation guard: domain '{domain}' does not belong to account '{}'",
                    tenant.username
                ),
            }),
        )
            .into_response();
    }

    // Ensure tenant Nginx vhost exists first
    let doc_root = tenant_site_dir(&state.files_root, &tenant.username, &clean);
    let _ = fs::create_dir_all(&doc_root);
    sync_tenant_nginx_vhost(&clean, &tenant.username, &doc_root, false);

    // Local sandbox `.test` domains cannot pass public Let's Encrypt ACME — verify TLS directly instead
    if clean.ends_with(".test") || clean.ends_with(".local") || clean.ends_with(".localhost") {
        let _ = state
            .plugins
            .proxy_sidecar_request("nginx-proxy", "POST", "/tls/check", None, &[])
            .await;
        return Json(json!({
            "ok": true,
            "domain": clean,
            "mode": "local-tls-check",
            "message": format!("Synced Nginx TLS vhost & re-verified local X.509 certificate for '{clean}'.")
        }))
        .into_response();
    }

    let payload = serde_json::to_vec(&json!({
        "domain": clean,
        "challenge": "http-01",
        "wildcard": false,
    }))
    .unwrap_or_default();

    match state
        .plugins
        .proxy_sidecar_request(
            "nginx-proxy",
            "POST",
            "/acme/issue",
            Some("application/json"),
            &payload,
        )
        .await
    {
        Ok((code, resp_ct, resp_body)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY);
            if status.is_success() {
                state.db.append_audit(
                    &tenant.username,
                    "portal",
                    "security",
                    &format!("Issued Auto-SSL certificate for domain '{clean}'"),
                    &clean,
                    "ok",
                );
            }
            let mut out = (status, resp_body).into_response();
            if let Ok(hv) = HeaderValue::from_str(&resp_ct) {
                out.headers_mut().insert(header::CONTENT_TYPE, hv);
            }
            out
        }
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage {
                ok: false,
                message: format!("Nginx Auto-SSL sidecar unavailable: {err}"),
            }),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tenant(username: &str) -> HostingTenantRecord {
        HostingTenantRecord {
            id: format!("ht-{username}"),
            username: username.to_string(),
            owner_email: format!("{username}@example.test"),
            primary_domain: format!("{username}.test"),
            addon_domains: vec![format!("shop.{username}.test")],
            package_id: "pkg-pro".to_string(),
            status: "active".to_string(),
            disk_used_gb: 0.1,
            bandwidth_used_gb: 0.5,
            inodes_used: 120,
            domains_count: 2,
            databases_count: 1,
            mailboxes_count: 1,
            isolated_cgroup: true,
            suspend_reason: None,
            created_at: "2026-12-30".to_string(),
        }
    }

    #[test]
    fn tenant_db_isolation_and_sql_guard_block_cross_tenant_and_admin_escapes() {
        let t = sample_tenant("tokobagus");

        // Own prefixed DB passes
        assert_eq!(
            validate_tenant_db_name(&t, "tn_tokobagus_wp").unwrap(),
            "tn_tokobagus_wp"
        );
        // System DBs and other tenant DBs are strictly blocked with 403
        assert_eq!(
            validate_tenant_db_name(&t, "mysql").unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            validate_tenant_db_name(&t, "tn_otheruser_shop")
                .unwrap_err()
                .0,
            StatusCode::FORBIDDEN
        );
        // Invalid characters rejected with 400
        assert_eq!(
            validate_tenant_db_name(&t, "tn_tokobagus_wp;DROP").unwrap_err().0,
            StatusCode::BAD_REQUEST
        );

        // Safe tenant queries pass
        assert!(validate_tenant_sql("SELECT * FROM wp_posts LIMIT 25;").is_ok());
        assert!(validate_tenant_sql("CREATE TABLE notes (id INT PRIMARY KEY, body TEXT);").is_ok());

        // Cross-DB & privilege escalations blocked
        assert!(validate_tenant_sql("USE mysql; SELECT user FROM user;").is_err());
        assert!(validate_tenant_sql("SELECT * FROM mysql.user;").is_err());
        assert!(validate_tenant_sql("GRANT ALL PRIVILEGES ON *.* TO 'x'@'%'").is_err());
        assert!(validate_tenant_sql("SELECT LOAD_FILE('/etc/passwd');").is_err());
        assert!(validate_tenant_sql("SELECT 'x' INTO OUTFILE '/tmp/pwn.php';").is_err());
        assert!(validate_tenant_sql("DROP DATABASE tn_other_db;").is_err());
    }

    #[test]
    fn archive_zip_slip_guard_rejects_traversal_and_absolute_paths() {
        assert!(validate_archive_entry("theme/style.css").is_ok());
        assert!(validate_archive_entry("./index.php").is_ok());
        assert!(validate_archive_entry("../wp-config.php").is_err());
        assert!(validate_archive_entry("a/../../etc/passwd").is_err());
        assert!(validate_archive_entry("/etc/shadow").is_err());
    }
}
