use std::fs;
use std::path::PathBuf;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use rand::{rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use vpanel_core::{ApiMessage, AuthManager, MetricsCollector};

use crate::db::{
    ControlPlaneDb, HostingPackageFeaturesRecord, HostingPackageRecord, HostingTenantRecord,
};

#[derive(Clone)]
pub struct PortalState {
    pub db: ControlPlaneDb,
    pub collector: MetricsCollector,
    pub files_root: PathBuf,
}

#[derive(Clone)]
pub struct AdminHostingState {
    pub db: ControlPlaneDb,
    pub auth: AuthManager,
    pub files_root: PathBuf,
}

impl AdminHostingState {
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
            "/api/portal/v1/domains/{domain}",
            delete(portal_remove_domain_handler),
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

fn portal_cookie_header(value: &str, clear: bool) -> HeaderValue {
    let raw = if clear {
        "vpanel_portal_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0".to_string()
    } else {
        format!("vpanel_portal_session={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800")
    };
    HeaderValue::from_str(&raw).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn enrich_tenant_real_disk(tenant: &mut HostingTenantRecord, files_root: &PathBuf) {
    let sites_dir = files_root.join("sites");
    let mut total_bytes: u64 = 0;
    let mut total_inodes: u64 = 0;
    for domain in std::iter::once(&tenant.primary_domain).chain(tenant.addon_domains.iter()) {
        let dir = sites_dir.join(domain);
        if dir.is_dir() {
            let (b, c) = walk_dir_usage(&dir, 0);
            total_bytes = total_bytes.saturating_add(b);
            total_inodes = total_inodes.saturating_add(c);
        }
    }
    if total_inodes > 0 {
        let gb = (total_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
        tenant.disk_used_gb = (gb.max(0.01) * 100.0).round() / 100.0;
        tenant.inodes_used = total_inodes;
    }
}

fn walk_dir_usage(dir: &PathBuf, depth: usize) -> (u64, u64) {
    if depth > 6 {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut count = 1u64;
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    let (b, c) = walk_dir_usage(&entry.path(), depth + 1);
                    bytes = bytes.saturating_add(b);
                    count = count.saturating_add(c);
                } else {
                    bytes = bytes.saturating_add(meta.len());
                    count = count.saturating_add(1);
                }
            }
        }
    }
    (bytes, count)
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
    Json(body): Json<PortalLoginRequest>,
) -> Response {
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
                .insert(header::SET_COOKIE, portal_cookie_header(&cookie_val, false));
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
    Json(body): Json<PortalSsoExchangeRequest>,
) -> Response {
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
        .insert(header::SET_COOKIE, portal_cookie_header(&cookie_val, false));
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
    resp.headers_mut()
        .insert(header::SET_COOKIE, portal_cookie_header("", true));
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
            // Scaffold site directory cleanly inside sandbox sites root
            let clean = body.domain.trim().to_lowercase();
            let site_dir = state.files_root.join("sites").join(&clean);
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
            let site_dir = state.files_root.join("sites").join(&tenant.primary_domain);
            if fs::create_dir_all(&site_dir).is_ok() {
                let index = site_dir.join("index.html");
                if !index.exists() {
                    let _ = fs::write(
                        index,
                        format!(
                            "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1><p>Provisioned for tenant {}</p></body></html>\n",
                            tenant.primary_domain, tenant.primary_domain, tenant.username
                        ),
                    );
                }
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

fn random_portal_password(len: usize) -> String {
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
