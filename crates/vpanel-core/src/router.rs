use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, delete, get, post, put},
    Json, Router,
};
use serde::Deserialize;
use tracing::debug;

use crate::{
    auth::{
        ApiTokenView, AuthManager, CreateApiTokenRequest, CreatePanelUserRequest, PanelUserView,
    },
    cron::{
        add_cron_job, delete_cron_job, list_cron_jobs, run_cron_job_now, toggle_cron_job,
        CreateCronJobRequest,
    },
    files::SafeFs,
    firewall::{
        add_firewall_rule, delete_firewall_rule, get_firewall_status, toggle_firewall_global,
        CreateFirewallRuleRequest,
    },
    metrics::MetricsCollector,
    os_updates::{apply_os_updates, list_os_updates, ApplyOsUpdatesRequest, OsPackageUpdateRecord},
    plugins::{PluginActionResponse, PluginEngine, PluginError, PluginStatusView},
    security::{HostSecurityConfig, SecurityAuditor, UpdateHostSecurityRequest},
    settings::{NodeSettingsStore, PersistedNodeSettings, UpdateNodeSettingsRequest},
    sftp_accounts::{
        CreateSftpAccountRequest, SftpAccountManager, SftpAccountRecord, SftpError,
    },
    ssh_keys::{add_ssh_key, delete_ssh_key, list_ssh_keys, AddSshKeyRequest, SshKeyRecord},
    systemd::{list_services, service_action, service_logs},
    terminal::handle_terminal_socket,
    types::{
        ApiMessage, AuthMeResponse, AuthSessionInfo, CronJob, FileEntry, FileListResponse,
        FirewallStatusResponse, HealthResponse, LiveMetrics, ServiceActionResponse, SystemService,
        SystemSummary,
    },
    updater::{
        apply_core_update, check_core_update, rollback_core_binary, ApplyCoreUpdateRequest,
        CoreUpdateStatus,
    },
};

#[derive(Clone)]
pub struct CoreApiState {
    pub collector: MetricsCollector,
    pub safe_fs: SafeFs,
    pub plugins: PluginEngine,
    pub security: SecurityAuditor,
    pub settings: NodeSettingsStore,
    pub sftp_accounts: SftpAccountManager,
    pub auth: Option<AuthManager>,
    pub server_name: String,
    pub role: String,
    pub version: String,
    pub ui_embedded: bool,
    pub bearer_token: Option<String>,
}

impl CoreApiState {
    pub fn authorize(&self, headers: &HeaderMap) -> Result<(), StatusCode> {
        // 1. If agent bearer token is configured, enforce Bearer auth
        if let Some(expected) = &self.bearer_token {
            let auth = headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            let provided = auth.strip_prefix("Bearer ").unwrap_or("");
            return if crate::security_mw::constant_time_eq(provided.as_bytes(), expected.as_bytes())
            {
                Ok(())
            } else {
                Err(StatusCode::UNAUTHORIZED)
            };
        }

        // 2. If control plane AuthManager enforces auth, accept either valid signed HttpOnly cookie
        //    OR a valid SHA-256 verified Scoped API Bearer Token (`vpk_live_...`).
        if let Some(auth_mgr) = &self.auth {
            if auth_mgr.require_auth() {
                let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
                if auth_mgr.verify_cookie_header(cookie).is_some() {
                    return Ok(());
                }
                let bearer = headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.strip_prefix("Bearer "));
                if let Some(raw) = bearer {
                    if auth_mgr.verify_api_token(raw).is_some() {
                        return Ok(());
                    }
                }
                return Err(StatusCode::UNAUTHORIZED);
            }
        }

        Ok(())
    }
}

pub fn build_core_api_router(state: CoreApiState) -> Router {
    Router::new()
        // Health & System Metrics
        .route("/api/v1/health", get(health_handler))
        .route("/api/v1/system/summary", get(summary_handler))
        .route("/api/v1/system/metrics", get(metrics_handler))
        .route("/api/v1/system/logs", get(system_logs_handler))
        .route("/api/v1/system/processes", get(system_processes_handler))
        .route(
            "/api/v1/system/processes/{pid}/signal",
            post(system_process_signal_handler),
        )
        .route(
            "/api/v1/system/settings",
            get(system_settings_get_handler).put(system_settings_put_handler),
        )
        .route("/api/v1/system/update/check", get(system_update_check_handler))
        .route("/api/v1/system/update/apply", post(system_update_apply_handler))
        .route("/api/v1/system/update/rollback", post(system_update_rollback_handler))
        .route("/api/v1/system/os-updates", get(os_updates_list_handler))
        .route("/api/v1/system/os-updates/apply", post(os_updates_apply_handler))
        .route("/ws/v1/system/metrics", get(metrics_ws_handler))
        // Auth, Users, SSH Keys & Scoped API Tokens
        .route("/api/v1/auth/login", post(auth_login_handler))
        .route("/api/v1/auth/logout", post(auth_logout_handler))
        .route("/api/v1/auth/me", get(auth_me_handler))
        .route("/api/v1/auth/sessions", get(auth_sessions_handler))
        .route("/api/v1/auth/sessions/{id}", delete(auth_revoke_session_handler))
        .route(
            "/api/v1/auth/tokens",
            get(auth_tokens_list_handler).post(auth_tokens_create_handler),
        )
        .route("/api/v1/auth/tokens/{id}", delete(auth_tokens_revoke_handler))
        .route(
            "/api/v1/users",
            get(users_list_handler).post(users_create_handler),
        )
        .route("/api/v1/users/{id}/toggle-status", post(users_toggle_status_handler))
        .route("/api/v1/users/{id}/toggle-totp", post(users_toggle_totp_handler))
        .route("/api/v1/users/{id}/totp/verify", post(users_verify_totp_handler))
        .route(
            "/api/v1/ssh-keys",
            get(ssh_keys_list_handler).post(ssh_keys_add_handler),
        )
        .route("/api/v1/ssh-keys/{id}", delete(ssh_keys_delete_handler))
        // Real PTY WebSocket Terminal
        .route("/ws/v1/terminal", get(terminal_ws_handler))
        // Systemd Services & Journalctl Logs
        .route("/api/v1/services", get(services_list_handler))
        .route("/api/v1/services/{unit}/logs", get(service_logs_handler))
        .route(
            "/api/v1/services/{unit}/{action}",
            post(service_action_handler),
        )
        // Safe Filesystem API
        .route("/api/v1/files", get(files_list_handler).delete(files_delete_handler))
        .route(
            "/api/v1/files/content",
            get(files_read_handler).put(files_write_handler),
        )
        .route("/api/v1/files/mkdir", post(files_mkdir_handler))
        .route("/api/v1/files/chmod", post(files_chmod_handler))
        .route("/api/v1/files/upload", post(files_upload_handler))
        .route("/api/v1/files/download", get(files_download_handler))
        .route("/api/v1/files/compress", post(files_compress_handler))
        .route("/api/v1/files/extract", post(files_extract_handler))
        .route("/api/v1/files/rename", post(files_rename_handler))
        .route("/api/v1/files/copy", post(files_copy_handler))
        .route("/api/v1/files/bulk-delete", post(files_bulk_delete_handler))
        .route("/api/v1/files/bulk-compress", post(files_bulk_compress_handler))
        .route("/api/v1/files/search", get(files_search_handler))
        .route("/api/v1/files/disk-usage", get(files_disk_usage_handler))
        // SFTP Chroot & FTPS Accounts
        .route(
            "/api/v1/sftp-accounts",
            get(sftp_accounts_list_handler).post(sftp_accounts_create_handler),
        )
        .route(
            "/api/v1/sftp-accounts/{id}",
            delete(sftp_accounts_delete_handler),
        )
        .route(
            "/api/v1/sftp-accounts/{id}/toggle",
            post(sftp_accounts_toggle_handler),
        )
        // Firewall (UFW / nftables + Anti-Lockout Guard)
        .route("/api/v1/firewall", get(firewall_status_handler))
        .route("/api/v1/firewall/toggle", post(firewall_toggle_handler))
        .route("/api/v1/firewall/rules", post(firewall_add_handler))
        .route("/api/v1/firewall/rules/{id}", delete(firewall_delete_handler))
        // Cron Jobs (crontab)
        .route(
            "/api/v1/cron",
            get(cron_list_handler).post(cron_add_handler),
        )
        .route("/api/v1/cron/{id}", delete(cron_delete_handler))
        .route("/api/v1/cron/{id}/toggle", post(cron_toggle_handler))
        .route("/api/v1/cron/{id}/run", post(cron_run_handler))
        // Security Center & Live CIS Audit
        .route("/api/v1/security/audit", get(security_audit_handler))
        .route("/api/v1/security/policy", put(security_policy_handler))
        .route("/api/v1/security/baseline", post(security_baseline_handler))
        .route("/api/v1/security/ssh-port", post(security_ssh_port_handler))
        // Phase 3: Signed .vpkg Plugin Engine & Versioned UI Asset Server
        .route("/api/v1/plugins", get(plugins_list_handler))
        .route("/api/v1/plugins/registry", get(plugins_registry_status_handler))
        .route("/api/v1/plugins/registry/sync", post(plugins_registry_sync_handler))
        .route("/api/v1/plugins/{id}", delete(plugins_uninstall_handler))
        .route("/api/v1/plugins/{id}/install", post(plugins_install_handler))
        .route("/api/v1/plugins/{id}/update", post(plugins_update_handler))
        .route(
            "/api/v1/plugins/{id}/rollback",
            post(plugins_rollback_handler),
        )
        .route("/api/v1/plugins/{id}/toggle", post(plugins_toggle_handler))
        .route("/api/v1/plugins/{id}/restart", post(plugins_restart_handler))
        .route(
            "/api/v1/plugins/{id}/assets/{version}/{*asset_path}",
            get(plugins_ui_asset_handler),
        )
        .route(
            "/api/v1/plugins/{id}/proxy/{*rest}",
            any(plugins_sidecar_proxy_handler)
                .layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .with_state(state)
}

// ---------- Health & Metrics ----------

async fn health_handler(State(state): State<CoreApiState>) -> Json<HealthResponse> {
    let summary = state.collector.summary();
    Json(HealthResponse {
        status: "ok".to_string(),
        server: state.server_name,
        role: state.role,
        version: state.version,
        ui_embedded: state.ui_embedded,
        hostname: summary.hostname,
        uptime_seconds: summary.uptime_seconds,
    })
}

async fn summary_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<SystemSummary>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.collector.summary()))
}

async fn metrics_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<LiveMetrics>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.collector.metrics()))
}

async fn metrics_ws_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    state.authorize(&headers)?;
    Ok(ws.on_upgrade(move |socket| handle_metrics_socket(socket, state.collector)))
}

async fn handle_metrics_socket(mut socket: WebSocket, collector: MetricsCollector) {
    let initial = collector.metrics();
    if let Ok(payload) = serde_json::to_string(&initial) {
        if socket.send(Message::Text(payload.into())).await.is_err() {
            return;
        }
    }

    let mut rx = collector.subscribe();
    loop {
        tokio::select! {
            recv = rx.recv() => {
                match recv {
                    Ok(snapshot) => {
                        if let Ok(payload) = serde_json::to_string(&snapshot) {
                            if socket.send(Message::Text(payload.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(Message::Ping(p))) => {
                        if socket.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    debug!("metrics websocket disconnected");
}

// ---------- Auth & Sessions ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginRequest {
    username: String,
    password: String,
    totp_code: Option<String>,
}

async fn auth_login_handler(
    State(state): State<CoreApiState>,
    Json(body): Json<LoginRequest>,
) -> Response {
    let Some(auth) = &state.auth else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Interactive login is disabled on headless agent".to_string(),
            }),
        )
            .into_response();
    };

    if let Err(reason) = auth.verify_credentials(
        &body.username,
        &body.password,
        body.totp_code.as_deref(),
    ) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: reason.to_string(),
            }),
        )
            .into_response();
    }

    let method = if auth.totp_enabled() {
        "argon2id+totp"
    } else {
        "argon2id"
    };
    let (token, session) = auth.create_session(body.username.trim(), method);
    let cookie = auth.build_set_cookie(&token);

    let mut res = (StatusCode::OK, Json(session)).into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(header::SET_COOKIE, val);
    }
    res
}

async fn auth_logout_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Response {
    let mut res = (
        StatusCode::OK,
        Json(ApiMessage {
            ok: true,
            message: "Signed out".to_string(),
        }),
    )
        .into_response();
    if let Some(auth) = &state.auth {
        let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
        auth.revoke_by_cookie(cookie);
        if let Ok(val) = HeaderValue::from_str(&auth.build_clear_cookie()) {
            res.headers_mut().insert(header::SET_COOKIE, val);
        }
    }
    res
}

async fn auth_me_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Json<AuthMeResponse> {
    let Some(auth) = &state.auth else {
        return Json(AuthMeResponse {
            authenticated: false,
            auth_required: state.bearer_token.is_some(),
            totp_enabled: false,
            user: None,
        });
    };

    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let user = auth.verify_cookie_header(cookie);
    Json(AuthMeResponse {
        authenticated: user.is_some(),
        auth_required: auth.require_auth(),
        totp_enabled: auth.totp_enabled(),
        user,
    })
}

async fn auth_sessions_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AuthSessionInfo>>, StatusCode> {
    state.authorize(&headers)?;
    let sessions = state
        .auth
        .as_ref()
        .map(|a| a.list_sessions())
        .unwrap_or_default();
    Ok(Json(sessions))
}

async fn auth_revoke_session_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ApiMessage>, StatusCode> {
    state.authorize(&headers)?;
    let ok = state
        .auth
        .as_ref()
        .map(|a| a.revoke_session(&id))
        .unwrap_or(false);
    Ok(Json(ApiMessage {
        ok,
        message: if ok {
            format!("Session {id} revoked")
        } else {
            format!("Session {id} not found")
        },
    }))
}

// ---------- Terminal PTY WebSocket ----------

async fn terminal_ws_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    state.authorize(&headers)?;
    Ok(ws.on_upgrade(handle_terminal_socket))
}

// ---------- Systemd Services ----------

#[derive(Debug, Deserialize)]
struct ServicesQuery {
    limit: Option<usize>,
}

async fn services_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<ServicesQuery>,
) -> Result<Json<Vec<SystemService>>, StatusCode> {
    state.authorize(&headers)?;
    let limit = q.limit.unwrap_or(80).clamp(1, 300);
    Ok(Json(list_services(limit).await))
}

#[derive(Debug, Deserialize)]
struct LogsQuery {
    lines: Option<usize>,
}

async fn service_logs_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(unit): Path<String>,
    Query(q): Query<LogsQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match service_logs(&unit, q.lines.unwrap_or(80)).await {
        Ok(logs) => Ok(Json(logs).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn service_action_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path((unit, action)): Path<(String, String)>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match service_action(&unit, &action).await {
        Ok(resp) => Ok(Json::<ServiceActionResponse>(resp).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

// ---------- Safe Filesystem ----------

#[derive(Debug, Deserialize)]
struct FilePathQuery {
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WriteFileRequest {
    path: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct MkdirRequest {
    path: String,
}

#[derive(Debug, Deserialize)]
struct ChmodRequest {
    path: String,
    mode: String,
}

async fn files_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<FilePathQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let target = q.path.unwrap_or_default();
    match state.safe_fs.list_dir(&target) {
        Ok(listing) => Ok(Json::<FileListResponse>(listing).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn files_read_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<FilePathQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let target = q.path.unwrap_or_default();
    match state.safe_fs.read_file(&target) {
        Ok(entry) => Ok(Json::<FileEntry>(entry).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn files_write_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<WriteFileRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.write_file(&body.path, &body.content) {
        Ok(entry) => Ok(Json::<FileEntry>(entry).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn files_mkdir_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<MkdirRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.mkdir(&body.path) {
        Ok(entry) => Ok(Json::<FileEntry>(entry).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn files_chmod_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<ChmodRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.chmod(&body.path, &body.mode) {
        Ok(entry) => Ok(Json::<FileEntry>(entry).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadFileRequest {
    path: String,
    content_base64: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PathActionRequest {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FromToPathRequest {
    from: String,
    to: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BulkDeleteRequest {
    paths: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BulkCompressRequest {
    paths: Vec<String>,
    archive_name: String,
}

#[derive(Deserialize)]
struct FileSearchQuery {
    path: Option<String>,
    q: Option<String>,
}

#[derive(Deserialize)]
struct SystemLogsQuery {
    source: Option<String>,
    lines: Option<usize>,
    q: Option<String>,
}

#[derive(Deserialize)]
struct ProcessesQuery {
    sort: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct SignalProcessRequest {
    signal: String,
}

async fn files_upload_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<UploadFileRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state
        .safe_fs
        .upload_base64(&body.path, &body.content_base64)
    {
        Ok(entry) => Ok((StatusCode::CREATED, Json::<FileEntry>(entry)).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_download_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<FilePathQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state
        .safe_fs
        .read_bytes_for_download(q.path.as_deref().unwrap_or(""))
    {
        Ok((name, bytes)) => {
            let safe_name = name.replace(['"', '\r', '\n', '\\'], "_");
            let mut resp = Response::new(axum::body::Body::from(bytes));
            *resp.status_mut() = StatusCode::OK;
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            );
            if let Ok(cd) =
                HeaderValue::from_str(&format!("attachment; filename=\"{safe_name}\""))
            {
                resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
            }
            Ok(resp)
        }
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_compress_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<PathActionRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.compress_tar_gz(&body.path) {
        Ok(entry) => Ok((StatusCode::CREATED, Json::<FileEntry>(entry)).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_extract_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<PathActionRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.extract_archive(&body.path) {
        Ok(message) => Ok(Json(ApiMessage { ok: true, message }).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_rename_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<FromToPathRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.rename_or_move(&body.from, &body.to) {
        Ok(entry) => Ok(Json::<FileEntry>(entry).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_copy_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<FromToPathRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.copy_entry(&body.from, &body.to) {
        Ok(entry) => Ok((StatusCode::CREATED, Json::<FileEntry>(entry)).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_bulk_delete_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<BulkDeleteRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.bulk_delete(&body.paths) {
        Ok(count) => Ok(Json(ApiMessage {
            ok: true,
            message: format!("Deleted {count} selected item(s)"),
        })
        .into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_bulk_compress_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<BulkCompressRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state
        .safe_fs
        .bulk_compress_tar_gz(&body.paths, &body.archive_name)
    {
        Ok(entry) => Ok((StatusCode::CREATED, Json::<FileEntry>(entry)).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_search_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<FileSearchQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.search_recursive(
        q.path.as_deref().unwrap_or(""),
        q.q.as_deref().unwrap_or(""),
    ) {
        Ok(entries) => Ok(Json(serde_json::json!({
            "ok": true,
            "entries": entries
        }))
        .into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn files_disk_usage_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<FilePathQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.safe_fs.disk_usage(q.path.as_deref().unwrap_or("")) {
        Ok(report) => Ok(Json(report).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response()),
    }
}

async fn system_logs_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<SystemLogsQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let resp = crate::diagnostics::read_system_logs(
        q.source.as_deref().unwrap_or("nginx-error"),
        q.lines.unwrap_or(150),
        q.q.as_deref(),
    );
    Ok(Json(resp).into_response())
}

async fn system_processes_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<ProcessesQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let processes = crate::diagnostics::list_top_processes(
        q.sort.as_deref().unwrap_or("cpu"),
        q.limit.unwrap_or(40),
    );
    Ok(Json(serde_json::json!({
        "ok": true,
        "processes": processes
    }))
    .into_response())
}

async fn system_process_signal_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(pid): Path<u32>,
    Json(body): Json<SignalProcessRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match crate::diagnostics::signal_process(pid, &body.signal) {
        Ok(message) => Ok(Json(ApiMessage { ok: true, message }).into_response()),
        Err((code, message)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
            Ok((status, Json(ApiMessage { ok: false, message })).into_response())
        }
    }
}

async fn files_delete_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Query(q): Query<FilePathQuery>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let target = q.path.unwrap_or_default();
    match state.safe_fs.delete_entry(&target) {
        Ok(()) => Ok(Json(ApiMessage {
            ok: true,
            message: format!("Deleted {target}"),
        })
        .into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

// ---------- Firewall ----------

async fn firewall_status_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<FirewallStatusResponse>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(get_firewall_status().await))
}

async fn firewall_add_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<CreateFirewallRuleRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match add_firewall_rule(body).await {
        Ok(msg) => Ok(Json(msg).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn firewall_delete_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match delete_firewall_rule(&id).await {
        Ok(msg) => Ok(Json(msg).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

// ---------- Cron ----------

async fn cron_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CronJob>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(list_cron_jobs().await))
}

async fn cron_add_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<CreateCronJobRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match add_cron_job(body).await {
        Ok(msg) => Ok(Json(msg).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

async fn cron_delete_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match delete_cron_job(&id).await {
        Ok(msg) => Ok(Json(msg).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg })).into_response()),
    }
}

// ---------- Phase 3: Plugin Engine (.vpkg + Ed25519/SHA-256 + Atomic Updates) ----------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginInstallBody {
    version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginUpdateBody {
    #[serde(default)]
    approve_permission_diff: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginToggleBody {
    enabled: Option<bool>,
}

fn plugin_error_response(err: PluginError) -> Response {
    match err {
        PluginError::NotFound(message) => {
            (StatusCode::NOT_FOUND, Json(ApiMessage { ok: false, message })).into_response()
        }
        PluginError::BadRequest(message) => {
            (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message })).into_response()
        }
        PluginError::VerificationFailed(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
        PluginError::PermissionApprovalRequired {
            plugin_id,
            target_version,
            diff,
        } => (
            StatusCode::CONFLICT,
            Json(PluginActionResponse {
                ok: false,
                plugin_id,
                action: "update".to_string(),
                version: Some(target_version),
                sha256_short: None,
                verified_ed25519: true,
                message: "Explicit approval required for newly requested plugin permissions"
                    .to_string(),
                permission_diff: Some(diff),
            }),
        )
            .into_response(),
        PluginError::Internal(message) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PluginRegistrySyncBody {
    registry_url: Option<String>,
    channel: Option<String>,
}

async fn plugins_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PluginStatusView>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.plugins.list_plugins()))
}

async fn plugins_registry_status_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<crate::plugins::RegistrySyncStatus>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.plugins.registry_status()))
}

async fn plugins_registry_sync_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    body: Option<Json<PluginRegistrySyncBody>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let (url, ch) = match body {
        Some(Json(b)) => (b.registry_url, b.channel),
        None => {
            let s = state.settings.load();
            (Some(s.registry_url), Some(s.registry_channel))
        }
    };
    match state
        .plugins
        .sync_remote_registry(url.as_deref(), ch.as_deref())
        .await
    {
        Ok(status) => {
            let plugins = state.plugins.list_plugins();
            Ok(Json(serde_json::json!({
                "ok": true,
                "message": format!(
                    "Synced {} plugin(s) from {} ({})",
                    status.plugin_count, status.registry_url, status.source
                ),
                "status": status,
                "plugins": plugins
            }))
            .into_response())
        }
        Err(err) => Ok((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "ok": false,
                "message": err,
                "status": state.plugins.registry_status()
            })),
        )
            .into_response()),
    }
}

async fn plugins_install_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<PluginInstallBody>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let version = body.and_then(|b| b.0.version);
    match state.plugins.install_plugin(&id, version.as_deref()) {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_update_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<PluginUpdateBody>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let approve = body.map(|b| b.0.approve_permission_diff).unwrap_or(false);
    match state.plugins.update_plugin(&id, approve) {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_rollback_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.plugins.rollback_plugin(&id) {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_toggle_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<PluginToggleBody>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let enabled = body.and_then(|b| b.0.enabled);
    match state.plugins.toggle_plugin(&id, enabled) {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_restart_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.plugins.restart_plugin(&id) {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_uninstall_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.plugins.uninstall_plugin(&id) {
        Ok(resp) => Ok(Json(resp).into_response()),
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_ui_asset_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path((id, version, asset_path)): Path<(String, String, String)>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.plugins.read_ui_asset(&id, &version, &asset_path) {
        Ok((bytes, mime)) => {
            let mut res = (StatusCode::OK, bytes).into_response();
            if let Ok(ct) = HeaderValue::from_str(&mime) {
                res.headers_mut().insert(header::CONTENT_TYPE, ct);
            }
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            Ok(res)
        }
        Err(err) => Ok(plugin_error_response(err)),
    }
}

async fn plugins_sidecar_proxy_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    method: Method,
    uri: Uri,
    Path((id, rest)): Path<(String, String)>,
    body: Bytes,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let mut path_and_query = format!("/{}", rest.trim_start_matches('/'));
    if let Some(q) = uri.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());

    match state
        .plugins
        .proxy_sidecar_request(&id, method.as_str(), &path_and_query, ct, &body)
        .await
    {
        Ok((code, resp_ct, resp_body)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY);
            let mut res = (status, resp_body).into_response();
            if let Ok(val) = HeaderValue::from_str(&resp_ct) {
                res.headers_mut().insert(header::CONTENT_TYPE, val);
            }
            Ok(res)
        }
        Err(err) => Ok(plugin_error_response(err)),
    }
}

// ---------- Live Linux Security Center & CIS Audit ----------

async fn security_audit_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<HostSecurityConfig>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.security.audit_host()))
}

async fn security_policy_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<UpdateHostSecurityRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.security.update_policy(body) {
        Ok(cfg) => Ok(Json(cfg).into_response()),
        Err(message) => {
            Ok((StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message })).into_response())
        }
    }
}

async fn security_baseline_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.security.apply_enterprise_baseline() {
        Ok(res) => Ok(Json(res).into_response()),
        Err(message) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VerifyTotpCodeRequest {
    code: String,
}

async fn users_verify_totp_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<VerifyTotpCodeRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(auth_mgr) = &state.auth else {
        return Ok((
            StatusCode::NOT_IMPLEMENTED,
            Json(ApiMessage {
                ok: false,
                message: "Auth manager disabled".to_string(),
            }),
        )
            .into_response());
    };
    match auth_mgr.verify_user_totp(&id, &req.code) {
        Ok(true) => Ok(Json(ApiMessage {
            ok: true,
            message: "2FA TOTP code verified! Your authenticator app is synced.".to_string(),
        })
        .into_response()),
        Ok(false) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Invalid 6-digit code. Check your phone clock and try the latest code."
                    .to_string(),
            }),
        )
            .into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg.to_string(),
            }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangeSshPortRequest {
    port: u16,
}

async fn security_ssh_port_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(req): Json<ChangeSshPortRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.security.change_ssh_port(req.port) {
        Ok(res) => Ok(Json(res).into_response()),
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

// ---------- Core Self-Update Engine (`vpaneld` & `vpanel-agent`) ----------

async fn system_update_check_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<CoreUpdateStatus>, StatusCode> {
    state.authorize(&headers)?;
    let status = check_core_update(&state.version, &state.role).await;
    Ok(Json(status))
}

async fn system_update_apply_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    body: Option<Json<ApplyCoreUpdateRequest>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let req = body.map(|Json(v)| v).unwrap_or_default();
    match apply_core_update(&state.version, &state.role, req).await {
        Ok(res) => Ok(Json(res).into_response()),
        Err((code, message)) => Ok((code, Json(ApiMessage { ok: false, message })).into_response()),
    }
}

async fn system_update_rollback_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match rollback_core_binary(&state.version, &state.role).await {
        Ok(res) => Ok(Json(res).into_response()),
        Err((code, message)) => Ok((code, Json(ApiMessage { ok: false, message })).into_response()),
    }
}

// ---------- Panel Users, Scoped API Tokens & Real SSH Authorized Keys ----------

async fn users_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PanelUserView>>, StatusCode> {
    state.authorize(&headers)?;
    let list = state
        .auth
        .as_ref()
        .map(AuthManager::list_users)
        .unwrap_or_default();
    Ok(Json(list))
}

async fn users_create_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<CreatePanelUserRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(auth) = &state.auth else {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Auth manager not enabled on this node".into(),
            }),
        )
            .into_response());
    };
    match auth.create_user(body) {
        Ok(created) => Ok((StatusCode::CREATED, Json(created)).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg.to_string(),
            }),
        )
            .into_response()),
    }
}

async fn users_toggle_status_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(auth) = &state.auth else {
        return Err(StatusCode::NOT_FOUND);
    };
    match auth.toggle_user_status(&id) {
        Ok(user) => Ok(Json(user).into_response()),
        Err(msg) => {
            let code = if msg.contains("Self-Protection") {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::NOT_FOUND
            };
            Ok((
                code,
                Json(ApiMessage {
                    ok: false,
                    message: msg.to_string(),
                }),
            )
                .into_response())
        }
    }
}

async fn users_toggle_totp_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(auth) = &state.auth else {
        return Err(StatusCode::NOT_FOUND);
    };
    match auth.toggle_user_totp(&id) {
        Ok(res) => Ok(Json(res).into_response()),
        Err(msg) => Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: msg.to_string(),
            }),
        )
            .into_response()),
    }
}

async fn auth_tokens_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ApiTokenView>>, StatusCode> {
    state.authorize(&headers)?;
    let list = state
        .auth
        .as_ref()
        .map(AuthManager::list_api_tokens)
        .unwrap_or_default();
    Ok(Json(list))
}

async fn auth_tokens_create_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<CreateApiTokenRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(auth) = &state.auth else {
        return Err(StatusCode::BAD_REQUEST);
    };
    match auth.create_api_token(body) {
        Ok(created) => Ok((StatusCode::CREATED, Json(created)).into_response()),
        Err(msg) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: msg.to_string(),
            }),
        )
            .into_response()),
    }
}

async fn auth_tokens_revoke_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ApiMessage>, StatusCode> {
    state.authorize(&headers)?;
    let ok = state
        .auth
        .as_ref()
        .map(|a| a.revoke_api_token(&id))
        .unwrap_or(false);
    Ok(Json(ApiMessage {
        ok,
        message: if ok {
            "API token revoked".into()
        } else {
            "API token not found".into()
        },
    }))
}

async fn ssh_keys_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SshKeyRecord>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(list_ssh_keys()))
}

async fn ssh_keys_add_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<AddSshKeyRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match add_ssh_key(body) {
        Ok(rec) => Ok((StatusCode::CREATED, Json(rec)).into_response()),
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

async fn ssh_keys_delete_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match delete_ssh_key(&id) {
        Ok(true) => Ok(Json(ApiMessage {
            ok: true,
            message: "SSH public key removed from authorized_keys".into(),
        })
        .into_response()),
        Ok(false) => Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "SSH key not found".into(),
            }),
        )
            .into_response()),
        Err(message) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

// ---------- Live Cron Toggle / Run, Firewall Global Toggle & Real OS Updates ----------

async fn cron_toggle_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match toggle_cron_job(&id).await {
        Ok(msg) => Ok(Json(msg).into_response()),
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

async fn cron_run_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match run_cron_job_now(&id).await {
        Ok(res) => Ok(Json(res).into_response()),
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
struct FirewallToggleBody {
    enabled: bool,
}

async fn firewall_toggle_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<FirewallToggleBody>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match toggle_firewall_global(body.enabled).await {
        Ok(msg) => Ok(Json(msg).into_response()),
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

async fn os_updates_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<OsPackageUpdateRecord>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(list_os_updates().await))
}

async fn os_updates_apply_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    body: Option<Json<ApplyOsUpdatesRequest>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let req = body.map(|Json(v)| v).unwrap_or_default();
    match apply_os_updates(req.security_only).await {
        Ok(res) => Ok(Json(res).into_response()),
        Err(message) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

// ---------- Persisted Node Settings & Real SFTP Chroot Accounts ----------

async fn system_settings_get_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<PersistedNodeSettings>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.settings.load()))
}

async fn system_settings_put_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<UpdateNodeSettingsRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.settings.update(body) {
        Ok(res) => Ok(Json(res).into_response()),
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

fn sftp_err_response(err: SftpError) -> Response {
    match err {
        SftpError::BadRequest(message) => (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
        SftpError::Forbidden(message) => (
            StatusCode::FORBIDDEN,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
        SftpError::NotFound(message) => (
            StatusCode::NOT_FOUND,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
        SftpError::Internal(message) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
    }
}

async fn sftp_accounts_list_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SftpAccountRecord>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.sftp_accounts.list()))
}

async fn sftp_accounts_create_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Json(body): Json<CreateSftpAccountRequest>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.sftp_accounts.create(body) {
        Ok(res) => Ok((StatusCode::CREATED, Json(res)).into_response()),
        Err(err) => Ok(sftp_err_response(err)),
    }
}

async fn sftp_accounts_toggle_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.sftp_accounts.toggle_status(&id) {
        Ok(res) => Ok(Json(res).into_response()),
        Err(err) => Ok(sftp_err_response(err)),
    }
}

async fn sftp_accounts_delete_handler(
    State(state): State<CoreApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    match state.sftp_accounts.delete(&id) {
        Ok(res) => Ok(Json(res).into_response()),
        Err(err) => Ok(sftp_err_response(err)),
    }
}
