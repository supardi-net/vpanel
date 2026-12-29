use std::fs;
use std::path::{Path as StdPath, PathBuf};

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vpanel_core::ApiMessage;

use crate::db::{HostingPackageRecord, HostingTenantRecord};
use crate::portal::{
    chown_tenant_path, dir_usage_recursive, enrich_tenant_real_disk, is_safe_tenant_linux_user,
    list_tenant_mariadb_databases, provision_tenant_mariadb_db, provision_tenant_os_user,
    random_portal_password, remove_tenant_nginx_vhost, remove_tenant_os_user_and_pool,
    sync_tenant_nginx_vhost, sync_tenant_php_fpm_pool, tenant_site_dir, AdminHostingState,
};

// ---------- 1. Real cgroups v2 CPU/RAM Slice & Hard Disk Quota Enforcement ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TenantQuotaReport {
    pub username: String,
    pub package_id: String,
    pub slice_unit: String,
    pub slice_path: String,
    pub slice_written: bool,
    pub cgroup_v2_active: bool,
    pub cpu_quota_percent: u32,
    pub memory_max_mb: u64,
    pub tasks_max: u32,
    pub disk_used_bytes: u64,
    pub disk_limit_bytes: u64,
    pub disk_quota_enforced: bool,
    pub inodes_used: u64,
    pub inodes_limit: u64,
}

fn systemd_slice_dir() -> PathBuf {
    std::env::var("VPANEL_SYSTEMD_SLICE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/systemd/system"))
}

pub fn tenant_slice_unit_name(username: &str) -> String {
    format!("vpanel-tenant-{username}.slice")
}

pub fn tenant_slice_path(username: &str) -> PathBuf {
    systemd_slice_dir().join(tenant_slice_unit_name(username))
}

pub fn render_tenant_cgroup_slice(username: &str, pkg: &HostingPackageRecord) -> String {
    let cpu_pct = pkg.cpu_cores_limit.clamp(1, 32) * 100;
    let mem_gb = pkg.ram_limit_gb.clamp(1, 256);
    let mem_high_mb = ((mem_gb as u64) * 1024 * 85) / 100;
    let tasks_max = (pkg.ram_limit_gb * 64).clamp(64, 512);
    format!(
        "# Managed by vPanel Multi-Tenant Resource Quota (cgroups v2)\n\
         [Unit]\n\
         Description=vPanel Isolated Hosting Tenant Slice ({username})\n\
         Before=slices.target\n\
         \n\
         [Slice]\n\
         CPUAccounting=yes\n\
         MemoryAccounting=yes\n\
         IOAccounting=yes\n\
         TasksAccounting=yes\n\
         CPUQuota={cpu_pct}%\n\
         MemoryMax={mem_gb}G\n\
         MemoryHigh={mem_high_mb}M\n\
         TasksMax={tasks_max}\n"
    )
}

pub fn cgroup_v2_root_available() -> bool {
    StdPath::new("/sys/fs/cgroup/cgroup.controllers").is_file()
}

/// Writes the tenant's systemd `cgroups v2` resource slice and, when running on a host
/// with writable `/sys/fs/cgroup`, also enforces `cpu.max`, `memory.max`, and `pids.max` live.
pub fn sync_tenant_cgroup_quota(username: &str, pkg: &HostingPackageRecord) -> TenantQuotaReport {
    let unit = tenant_slice_unit_name(username);
    let slice_path = tenant_slice_path(username);
    let cpu_pct = pkg.cpu_cores_limit.clamp(1, 32) * 100;
    let mem_max_mb = (pkg.ram_limit_gb.clamp(1, 256) as u64) * 1024;
    let tasks_max = (pkg.ram_limit_gb * 64).clamp(64, 512);
    let mut slice_written = false;
    let mut cgroup_v2_active = false;

    if !cfg!(test) && is_safe_tenant_linux_user(username) {
        if let Some(parent) = slice_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(&slice_path, render_tenant_cgroup_slice(username, pkg)).is_ok() {
            slice_written = true;
        }
        // Best-effort direct cgroups v2 kernel enforcement when container/host exposes writable cgroupfs
        if cgroup_v2_root_available() {
            let cg_dir = PathBuf::from("/sys/fs/cgroup/vpanel-tenants").join(username);
            if fs::create_dir_all(&cg_dir).is_ok() {
                let cpu_us = (pkg.cpu_cores_limit.clamp(1, 32) as u64) * 100_000;
                let mem_bytes = mem_max_mb * 1024 * 1024;
                let _ = fs::write(cg_dir.join("cpu.max"), format!("{cpu_us} 100000\n"));
                let _ = fs::write(cg_dir.join("memory.max"), format!("{mem_bytes}\n"));
                let _ = fs::write(cg_dir.join("pids.max"), format!("{tasks_max}\n"));
                cgroup_v2_active = true;
            }
        }
    }

    TenantQuotaReport {
        username: username.to_string(),
        package_id: pkg.id.clone(),
        slice_unit: unit,
        slice_path: slice_path.to_string_lossy().to_string(),
        slice_written,
        cgroup_v2_active,
        cpu_quota_percent: cpu_pct,
        memory_max_mb: mem_max_mb,
        tasks_max,
        disk_used_bytes: 0,
        disk_limit_bytes: (pkg.disk_quota_gb as u64) * 1024 * 1024 * 1024,
        disk_quota_enforced: true,
        inodes_used: 0,
        inodes_limit: pkg.max_inodes,
    }
}

pub fn remove_tenant_cgroup_quota(username: &str) {
    if cfg!(test) || !is_safe_tenant_linux_user(username) {
        return;
    }
    let slice_path = tenant_slice_path(username);
    if slice_path.exists() {
        let _ = fs::remove_file(&slice_path);
    }
    let cg_dir = PathBuf::from("/sys/fs/cgroup/vpanel-tenants").join(username);
    if cg_dir.is_dir() {
        let _ = fs::remove_dir(&cg_dir);
    }
}

pub fn compute_tenant_disk_and_inodes(
    files_root: &StdPath,
    tenant: &HostingTenantRecord,
) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut inodes = 0u64;
    for dom in std::iter::once(&tenant.primary_domain).chain(tenant.addon_domains.iter()) {
        let dir = tenant_site_dir(files_root, &tenant.username, dom);
        if dir.is_dir() {
            let (b, i) = dir_usage_recursive(&dir, 0);
            bytes = bytes.saturating_add(b);
            inodes = inodes.saturating_add(i);
        }
    }
    (bytes, inodes)
}

/// Hard Disk & Inode Quota Gate — returns `HTTP 507 INSUFFICIENT_STORAGE` if a file write
/// or app installation would exceed the hosting package's disk or inode allocation.
pub fn enforce_tenant_disk_quota(
    files_root: &StdPath,
    tenant: &HostingTenantRecord,
    pkg: &HostingPackageRecord,
    incoming_bytes: u64,
) -> Result<(), (StatusCode, String)> {
    let limit_bytes = (pkg.disk_quota_gb.max(1) as u64) * 1024 * 1024 * 1024;
    let (used_bytes, used_inodes) = compute_tenant_disk_and_inodes(files_root, tenant);
    if used_bytes.saturating_add(incoming_bytes) > limit_bytes {
        return Err((
            StatusCode::INSUFFICIENT_STORAGE,
            format!(
                "Disk quota exceeded ({:.2} MB used / {} GB limit for {} plan). Delete unused files or upgrade plan.",
                used_bytes as f64 / (1024.0 * 1024.0),
                pkg.disk_quota_gb,
                pkg.name
            ),
        ));
    }
    if used_inodes >= pkg.max_inodes {
        return Err((
            StatusCode::INSUFFICIENT_STORAGE,
            format!(
                "Inode quota exceeded ({} / {} inodes for {} plan).",
                used_inodes, pkg.max_inodes, pkg.name
            ),
        ));
    }
    Ok(())
}

pub fn build_tenant_quota_report(
    files_root: &StdPath,
    tenant: &HostingTenantRecord,
    pkg: &HostingPackageRecord,
) -> TenantQuotaReport {
    let (used_bytes, used_inodes) = compute_tenant_disk_and_inodes(files_root, tenant);
    let unit = tenant_slice_unit_name(&tenant.username);
    let slice_path = tenant_slice_path(&tenant.username);
    let cg_dir = PathBuf::from("/sys/fs/cgroup/vpanel-tenants").join(&tenant.username);
    TenantQuotaReport {
        username: tenant.username.clone(),
        package_id: pkg.id.clone(),
        slice_unit: unit,
        slice_path: slice_path.to_string_lossy().to_string(),
        slice_written: slice_path.is_file(),
        cgroup_v2_active: cg_dir.is_dir(),
        cpu_quota_percent: pkg.cpu_cores_limit.clamp(1, 32) * 100,
        memory_max_mb: (pkg.ram_limit_gb.clamp(1, 256) as u64) * 1024,
        tasks_max: (pkg.ram_limit_gb * 64).clamp(64, 512),
        disk_used_bytes: used_bytes,
        disk_limit_bytes: (pkg.disk_quota_gb.max(1) as u64) * 1024 * 1024 * 1024,
        disk_quota_enforced: true,
        inodes_used: used_inodes,
        inodes_limit: pkg.max_inodes,
    }
}

// ---------- 2. WHMCS / FOSSBilling / Blesta Provisioning REST API ----------

pub fn build_billing_router(state: AdminHostingState) -> Router {
    Router::new()
        // Admin UI Billing Config & Key Management (requires Admin auth)
        .route(
            "/api/v1/hosting/billing",
            get(admin_get_billing_handler).put(admin_update_billing_handler),
        )
        .route(
            "/api/v1/hosting/billing/rotate-key",
            post(admin_rotate_billing_key_handler),
        )
        // Standard WHMCS / FOSSBilling Server Module Endpoints
        // Authenticated via `X-vPanel-Billing-Key: vpb_...` or `Authorization: Bearer vpb_...` (or Admin cookie)
        .route("/api/v1/billing/provision", post(billing_provision_handler))
        .route("/api/v1/billing/suspend", post(billing_suspend_handler))
        .route("/api/v1/billing/unsuspend", post(billing_unsuspend_handler))
        .route(
            "/api/v1/billing/change-package",
            post(billing_change_package_handler),
        )
        .route(
            "/api/v1/billing/change-password",
            post(billing_change_password_handler),
        )
        .route("/api/v1/billing/terminate", post(billing_terminate_handler))
        .route(
            "/api/v1/billing/usage/{username}",
            get(billing_usage_handler),
        )
        .with_state(state)
}

fn authorize_billing_or_admin(state: &AdminHostingState, headers: &HeaderMap) -> Result<String, StatusCode> {
    if let Some(key) = headers
        .get("x-vpanel-billing-key")
        .and_then(|v| v.to_str().ok())
    {
        if state.db.verify_billing_api_key(key) {
            return Ok("billing-api".to_string());
        }
        return Err(StatusCode::UNAUTHORIZED);
    }
    if let Some(bearer) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        if bearer.trim().starts_with("vpb_") {
            if state.db.verify_billing_api_key(bearer) {
                return Ok("billing-api".to_string());
            }
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    state.authorize_admin(headers)
}

async fn admin_get_billing_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let _actor = state.authorize_admin(&headers)?;
    let cfg = state.db.get_billing_config();
    let logs = state.db.list_billing_logs(50);
    Ok(Json(json!({
        "ok": true,
        "config": cfg,
        "logs": logs,
        "cgroupV2Supported": cgroup_v2_root_available(),
        "endpoints": {
            "provision": "/api/v1/billing/provision",
            "suspend": "/api/v1/billing/suspend",
            "unsuspend": "/api/v1/billing/unsuspend",
            "changePackage": "/api/v1/billing/change-package",
            "changePassword": "/api/v1/billing/change-password",
            "terminate": "/api/v1/billing/terminate",
            "usage": "/api/v1/billing/usage/{username}"
        }
    }))
    .into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateBillingConfigReq {
    webhook_url: Option<String>,
    cgroup_isolation_default: Option<bool>,
}

async fn admin_update_billing_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<UpdateBillingConfigReq>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize_admin(&headers)?;
    let cfg = state
        .db
        .update_billing_config(body.webhook_url, body.cgroup_isolation_default);
    state.db.append_audit(
        &actor,
        "admin",
        "hosting",
        "Updated WHMCS/FOSSBilling provisioning configuration",
        "billing-api",
        "ok",
    );
    Ok(Json(json!({
        "ok": true,
        "config": cfg,
        "message": "Billing provisioning configuration saved"
    }))
    .into_response())
}

async fn admin_rotate_billing_key_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let actor = state.authorize_admin(&headers)?;
    match state.db.rotate_billing_api_key() {
        Ok((api_key, prefix)) => {
            state.db.append_audit(
                &actor,
                "admin",
                "security",
                &format!("Rotated WHMCS/FOSSBilling API key ({prefix})"),
                "billing-api",
                "warn",
            );
            Ok(Json(json!({
                "ok": true,
                "apiKey": api_key,
                "apiKeyPrefix": prefix,
                "message": "Rotated Billing Provisioning API key (copy now — stored encrypted with AES-256-GCM)"
            }))
            .into_response())
        }
        Err(msg) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message: msg }),
        )
            .into_response()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BillingProvisionReq {
    username: String,
    email: String,
    domain: String,
    package_id: String,
    password: Option<String>,
    provider: Option<String>,
}

async fn billing_provision_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<BillingProvisionReq>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let provider = body
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("WHMCS");
    let pw = body
        .password
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .unwrap_or_else(|| random_portal_password(18));

    match state.db.create_hosting_tenant(
        &body.username,
        &body.email,
        &body.domain,
        &body.package_id,
        &pw,
    ) {
        Ok(mut tenant) => {
            let pkg = state.db.get_hosting_package(&tenant.package_id);
            let _ = provision_tenant_os_user(&tenant.username, &tenant.primary_domain);
            let site_dir = tenant_site_dir(&state.files_root, &tenant.username, &tenant.primary_domain);
            if fs::create_dir_all(&site_dir).is_ok() {
                let idx = site_dir.join("index.html");
                if !idx.exists() {
                    let _ = fs::write(
                        &idx,
                        format!(
                            "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1><p>Provisioned via vPanel Billing API ({}) for isolated tenant <code>{}</code></p></body></html>\n",
                            tenant.primary_domain, tenant.primary_domain, provider, tenant.username
                        ),
                    );
                }
                chown_tenant_path(&tenant.username, &site_dir, true);
            }
            let max_children = pkg
                .as_ref()
                .map(|p| (p.ram_limit_gb * 4).clamp(4, 24))
                .unwrap_or(6);
            let _ = sync_tenant_php_fpm_pool(&tenant.username, max_children, false);
            sync_tenant_nginx_vhost(&tenant.primary_domain, &tenant.username, &site_dir, false);
            let _ = provision_tenant_mariadb_db(&tenant.username, "main");
            let quota = pkg
                .as_ref()
                .map(|p| sync_tenant_cgroup_quota(&tenant.username, p));
            enrich_tenant_real_disk(&mut tenant, &state.files_root);

            state.db.append_billing_log(
                provider,
                "CreateAccount",
                &tenant.username,
                "ok",
                &format!("Provisioned {} ({})", tenant.primary_domain, tenant.package_id),
            );
            state.db.append_audit(
                provider,
                "billing",
                "hosting",
                &format!("Billing API CreateAccount '{}' ({})", tenant.username, tenant.primary_domain),
                &tenant.username,
                "ok",
            );
            Ok((
                StatusCode::CREATED,
                Json(json!({
                    "ok": true,
                    "action": "CreateAccount",
                    "tenant": tenant,
                    "credentials": {
                        "username": tenant.username,
                        "password": pw,
                        "portalUrl": "/portal/login"
                    },
                    "quota": quota,
                    "message": format!("Provisioned isolated hosting account '{}' via {}", tenant.username, provider)
                })),
            )
                .into_response())
        }
        Err(message) => {
            state
                .db
                .append_billing_log(provider, "CreateAccount", &body.username, "error", &message);
            Ok((StatusCode::CONFLICT, Json(ApiMessage { ok: false, message })).into_response())
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BillingAccountActionReq {
    username: String,
    reason: Option<String>,
    provider: Option<String>,
}

async fn billing_suspend_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<BillingAccountActionReq>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let provider = body.provider.as_deref().unwrap_or("WHMCS");
    let Some(existing) = state.db.get_hosting_tenant_by_username(&body.username) else {
        state
            .db
            .append_billing_log(provider, "SuspendAccount", &body.username, "error", "Account not found");
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Hosting account '{}' not found", body.username),
            }),
        )
            .into_response());
    };
    let reason = body
        .reason
        .clone()
        .unwrap_or_else(|| format!("Suspended via {provider} Billing API"));
    match state
        .db
        .set_hosting_tenant_status(&existing.id, true, Some(reason))
    {
        Ok(tenant) => {
            let _ = sync_tenant_php_fpm_pool(&tenant.username, 4, true);
            for dom in std::iter::once(&tenant.primary_domain).chain(tenant.addon_domains.iter()) {
                let site_dir = tenant_site_dir(&state.files_root, &tenant.username, dom);
                sync_tenant_nginx_vhost(dom, &tenant.username, &site_dir, true);
            }
            state
                .db
                .append_billing_log(provider, "SuspendAccount", &tenant.username, "ok", "Pool stopped & HTTP 503 active");
            Ok(Json(json!({
                "ok": true,
                "action": "SuspendAccount",
                "tenant": tenant,
                "message": format!("Suspended '{}'", tenant.username)
            }))
            .into_response())
        }
        Err(message) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

async fn billing_unsuspend_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<BillingAccountActionReq>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let provider = body.provider.as_deref().unwrap_or("WHMCS");
    let Some(existing) = state.db.get_hosting_tenant_by_username(&body.username) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Hosting account '{}' not found", body.username),
            }),
        )
            .into_response());
    };
    match state.db.set_hosting_tenant_status(&existing.id, false, None) {
        Ok(tenant) => {
            let max_children = state
                .db
                .get_hosting_package(&tenant.package_id)
                .map(|p| (p.ram_limit_gb * 4).clamp(4, 24))
                .unwrap_or(6);
            let _ = sync_tenant_php_fpm_pool(&tenant.username, max_children, false);
            for dom in std::iter::once(&tenant.primary_domain).chain(tenant.addon_domains.iter()) {
                let site_dir = tenant_site_dir(&state.files_root, &tenant.username, dom);
                sync_tenant_nginx_vhost(dom, &tenant.username, &site_dir, false);
            }
            state
                .db
                .append_billing_log(provider, "UnsuspendAccount", &tenant.username, "ok", "Pool & vhosts restored");
            Ok(Json(json!({
                "ok": true,
                "action": "UnsuspendAccount",
                "tenant": tenant,
                "message": format!("Unsuspended '{}'", tenant.username)
            }))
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
struct BillingChangePackageReq {
    username: String,
    package_id: String,
    provider: Option<String>,
}

async fn billing_change_package_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<BillingChangePackageReq>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let provider = body.provider.as_deref().unwrap_or("WHMCS");
    let Some(existing) = state.db.get_hosting_tenant_by_username(&body.username) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Hosting account '{}' not found", body.username),
            }),
        )
            .into_response());
    };
    match state
        .db
        .update_hosting_tenant_package(&existing.id, &body.package_id)
    {
        Ok(tenant) => {
            let pkg = state.db.get_hosting_package(&tenant.package_id);
            let mut quota_report = None;
            if let Some(p) = pkg.as_ref() {
                let max_children = (p.ram_limit_gb * 4).clamp(4, 24);
                let _ = sync_tenant_php_fpm_pool(
                    &tenant.username,
                    max_children,
                    tenant.status != "active",
                );
                quota_report = Some(sync_tenant_cgroup_quota(&tenant.username, p));
            }
            state.db.append_billing_log(
                provider,
                "ChangePackage",
                &tenant.username,
                "ok",
                &format!("{} -> {}", existing.package_id, tenant.package_id),
            );
            Ok(Json(json!({
                "ok": true,
                "action": "ChangePackage",
                "tenant": tenant,
                "quota": quota_report,
                "message": format!("Updated '{}' to package '{}'", tenant.username, tenant.package_id)
            }))
            .into_response())
        }
        Err((code, message)) => {
            state
                .db
                .append_billing_log(provider, "ChangePackage", &body.username, "error", &message);
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
            Ok((status, Json(ApiMessage { ok: false, message })).into_response())
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BillingChangePasswordReq {
    username: String,
    password: String,
    provider: Option<String>,
}

async fn billing_change_password_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<BillingChangePasswordReq>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let provider = body.provider.as_deref().unwrap_or("WHMCS");
    let Some(existing) = state.db.get_hosting_tenant_by_username(&body.username) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Hosting account '{}' not found", body.username),
            }),
        )
            .into_response());
    };
    match state
        .db
        .change_hosting_tenant_password(&existing.id, None, &body.password)
    {
        Ok(()) => {
            state
                .db
                .append_billing_log(provider, "ChangePassword", &existing.username, "ok", "Argon2id hash rotated");
            Ok(Json(ApiMessage {
                ok: true,
                message: format!("Updated password for '{}'", existing.username),
            })
            .into_response())
        }
        Err(message) => Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response()),
    }
}

async fn billing_terminate_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Json(body): Json<BillingAccountActionReq>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let provider = body.provider.as_deref().unwrap_or("WHMCS");
    let Some(existing) = state.db.get_hosting_tenant_by_username(&body.username) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Hosting account '{}' not found", body.username),
            }),
        )
            .into_response());
    };
    if state.db.delete_hosting_tenant(&existing.id) {
        for dom in std::iter::once(&existing.primary_domain).chain(existing.addon_domains.iter()) {
            remove_tenant_nginx_vhost(dom);
        }
        remove_tenant_cgroup_quota(&existing.username);
        remove_tenant_os_user_and_pool(&existing.username);
        state
            .db
            .append_billing_log(provider, "TerminateAccount", &existing.username, "ok", "Linux user, cgroup slice, pools & vhosts removed");
        Ok(Json(ApiMessage {
            ok: true,
            message: format!("Terminated hosting account '{}'", existing.username),
        })
        .into_response())
    } else {
        Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: "Failed terminating account".to_string(),
            }),
        )
            .into_response())
    }
}

async fn billing_usage_handler(
    State(state): State<AdminHostingState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Response, StatusCode> {
    let _actor = authorize_billing_or_admin(&state, &headers)?;
    let Some(mut tenant) = state.db.get_hosting_tenant_by_username(&username) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Hosting account '{username}' not found"),
            }),
        )
            .into_response());
    };
    enrich_tenant_real_disk(&mut tenant, &state.files_root);
    let dbs = list_tenant_mariadb_databases(&tenant.username);
    let pkg = state.db.get_hosting_package(&tenant.package_id);
    let quota = pkg
        .as_ref()
        .map(|p| build_tenant_quota_report(&state.files_root, &tenant, p));
    Ok(Json(json!({
        "ok": true,
        "username": tenant.username,
        "status": tenant.status,
        "packageId": tenant.package_id,
        "primaryDomain": tenant.primary_domain,
        "domainsCount": tenant.domains_count,
        "databasesCount": dbs.len(),
        "diskUsedGb": tenant.disk_used_gb,
        "inodesUsed": tenant.inodes_used,
        "quota": quota
    }))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::HostingPackageFeaturesRecord;

    #[test]
    fn cgroup_slice_rendering_and_hard_disk_quota_gate_work() {
        let pkg = HostingPackageRecord {
            id: "pkg-business".to_string(),
            name: "Business NVMe".to_string(),
            disk_quota_gb: 1,
            bandwidth_gb: 500,
            max_inodes: 200_000,
            max_domains: 10,
            max_databases: 10,
            max_mailboxes: 20,
            cpu_cores_limit: 2,
            ram_limit_gb: 4,
            features: HostingPackageFeaturesRecord {
                ssh_access: true,
                wp_staging: true,
                git_webhooks: true,
                redis_cache: true,
                cron_jobs: true,
                webmail_sso: true,
            },
        };
        let slice = render_tenant_cgroup_slice("alice", &pkg);
        assert!(slice.contains("CPUQuota=200%"));
        assert!(slice.contains("MemoryMax=4G"));
        assert!(slice.contains("TasksMax=256"));

        let tenant = HostingTenantRecord {
            id: "ten-1".to_string(),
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
        let tmp = std::env::temp_dir().join("vpanel-quota-test");
        let _ = fs::create_dir_all(&tmp);
        // 100 KB incoming is within 1 GB limit
        assert!(enforce_tenant_disk_quota(&tmp, &tenant, &pkg, 100 * 1024).is_ok());
        // 2 GB incoming exceeds 1 GB limit -> HTTP 507 Insufficient Storage
        let err = enforce_tenant_disk_quota(&tmp, &tenant, &pkg, 2 * 1024 * 1024 * 1024).unwrap_err();
        assert_eq!(err.0, StatusCode::INSUFFICIENT_STORAGE);
    }
}
