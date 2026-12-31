use std::path::PathBuf;

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri},
    middleware,
    response::{IntoResponse, Response},
    routing::{any, get},
    Json, Router,
};
use tower_http::{compression::CompressionLayer, trace::TraceLayer};
use vpanel_core::{
    auth_rate_limit_middleware, build_core_api_router, origin_guard_and_cors_middleware,
    security_headers_middleware, ApiMessage, AuthManager, AuthRateLimiter, CoreApiState,
    HealthResponse, MetricsCollector, NodeSettingsStore, PluginEngine, PluginError, SafeFs,
    SecurityAuditor, SftpAccountManager,
};

use crate::db::ControlPlaneDb;
use crate::embed::{admin_spa_fallback, customer_portal_fallback, ui_is_compiled};
use crate::fleet::{build_fleet_router, FleetState};
use crate::ops::{build_ops_router, OpsState};
use crate::portal::{
    build_admin_hosting_router, build_customer_portal_api_router, AdminHostingState, PortalState,
};

/// Standalone Zero-Trust Webmail API router (`/api/webmail/v1/*`) mounted on BOTH
/// `:8443` (Admin Control Plane) and `:2083` (Customer Hosting Portal).
///
/// Security boundary:
/// - Does NOT accept Admin (`vpanel_session`) or Portal (`vpanel_portal_session`) cookies.
/// - Strips ALL cookies except `vpanel_webmail_session` before proxying over Unix Domain Socket
///   to the `mail-suite` sidecar `/webmail/*` endpoints.
/// - Preserves `Set-Cookie`, `Content-Disposition`, `X-Content-Type-Options`, and `Cache-Control`.
fn build_standalone_webmail_api_router(plugins: PluginEngine) -> Router {
    Router::new()
        .route("/api/webmail/v1/{*rest}", any(standalone_webmail_proxy_handler))
        .with_state(plugins)
}

fn extract_webmail_only_cookie(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == "vpanel_webmail_session" && !v.trim().is_empty() {
                return Some(format!("vpanel_webmail_session={}", v.trim()));
            }
        }
    }
    None
}

async fn standalone_webmail_proxy_handler(
    State(plugins): State<PluginEngine>,
    headers: HeaderMap,
    method: Method,
    uri: Uri,
    Path(rest): Path<String>,
    body: Bytes,
) -> Response {
    let clean_rest = rest.trim_start_matches('/');
    if clean_rest.contains("..") {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Invalid webmail API path".to_string(),
            }),
        )
            .into_response();
    }

    let mut path_and_query = format!("/webmail/{clean_rest}");
    if let Some(q) = uri.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    let webmail_cookie = extract_webmail_only_cookie(&headers);
    let mut extra_headers: Vec<(&str, &str)> = Vec::new();
    if let Some(ref c) = webmail_cookie {
        extra_headers.push(("Cookie", c.as_str()));
    }

    match plugins
        .proxy_sidecar_request_with_headers(
            "mail-suite",
            method.as_str(),
            &path_and_query,
            ct,
            &extra_headers,
            &body,
        )
        .await
    {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status).unwrap_or(StatusCode::BAD_GATEWAY);
            let mut out = (status, resp.body).into_response();
            if let Ok(val) = HeaderValue::from_str(&resp.content_type) {
                out.headers_mut().insert(header::CONTENT_TYPE, val);
            }
            for (k, v) in resp.headers {
                if let (Ok(hn), Ok(hv)) = (
                    HeaderName::from_bytes(k.as_bytes()),
                    HeaderValue::from_str(&v),
                ) {
                    out.headers_mut().append(hn, hv);
                }
            }
            out
        }
        Err(PluginError::NotFound(_)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage {
                ok: false,
                message: "Mail Server Suite plugin is not installed on this server.".to_string(),
            }),
        )
            .into_response(),
        Err(PluginError::BadRequest(message)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Webmail service unavailable: {err}"),
            }),
        )
            .into_response(),
    }
}

pub fn build_admin_router(
    collector: MetricsCollector,
    files_root: PathBuf,
    plugins_dir: PathBuf,
    plugins: PluginEngine,
    db: ControlPlaneDb,
    auth: AuthManager,
    headless: bool,
) -> Router {
    let ui_active = ui_is_compiled() && !headless;
    let security = SecurityAuditor::new(&plugins_dir, auth.totp_enabled());
    let settings = NodeSettingsStore::new(&plugins_dir);
    let sftp_accounts = SftpAccountManager::new(&plugins_dir);
    let state = CoreApiState {
        collector: collector.clone(),
        safe_fs: SafeFs::new(files_root.clone()),
        plugins: plugins.clone(),
        security,
        settings,
        sftp_accounts,
        auth: Some(auth.clone()),
        server_name: "vpaneld".to_string(),
        role: if ui_active {
            "control-plane".to_string()
        } else {
            "control-plane-headless".to_string()
        },
        version: env!("CARGO_PKG_VERSION").to_string(),
        ui_embedded: ui_active,
        bearer_token: None,
    };

    let fleet_data_dir = std::env::var("VPANEL_DATA_DIR")
        .ok()
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| plugins_dir.join("control-data"));
    let fleet_router = build_fleet_router(FleetState::new(
        auth.clone(),
        db.clone(),
        fleet_data_dir.clone(),
    ));
    let updater_router = crate::updater::build_updater_router(crate::updater::UpdaterState::new(
        fleet_data_dir,
        auth.clone(),
        db.clone(),
    ));
    let ops_router = build_ops_router(OpsState::new(db.clone(), auth.clone(), plugins.clone()));
    let passkey_router = crate::passkey::build_passkey_router(crate::passkey::PasskeyState::new(
        db.clone(),
        auth.clone(),
    ));
    let alerting_engine = crate::alerting::AlertingEngine::new(db.clone(), collector.clone(), auth.clone());
    if !cfg!(test) {
        alerting_engine.spawn_background_watchdog();
    }
    let alerting_router = crate::alerting::build_alerting_router(alerting_engine);
    let timeseries_engine = crate::timeseries::TimeSeriesEngine::new(
        db.clone(),
        collector.clone(),
        auth.clone(),
        files_root.clone(),
    );
    if !cfg!(test) {
        timeseries_engine.spawn_background_recorder();
    }
    let timeseries_router = crate::timeseries::build_timeseries_router(timeseries_engine);
    let admin_hosting_state = AdminHostingState {
        db: db.clone(),
        auth: auth.clone(),
        files_root: files_root.clone(),
    };
    let admin_hosting_router = build_admin_hosting_router(admin_hosting_state.clone());
    let billing_router = crate::billing::build_billing_router(admin_hosting_state);
    let portal_api_router = build_customer_portal_api_router(PortalState {
        db,
        collector,
        files_root,
        plugins: plugins.clone(),
    });
    let webmail_api_router = build_standalone_webmail_api_router(plugins);

    let mut router = build_core_api_router(state)
        .merge(fleet_router)
        .merge(updater_router)
        .merge(ops_router)
        .merge(passkey_router)
        .merge(alerting_router)
        .merge(timeseries_router)
        .merge(admin_hosting_router)
        .merge(billing_router)
        .merge(portal_api_router)
        .merge(webmail_api_router);
    if ui_active {
        let fallback_auth = auth.clone();
        router = router.fallback(move |headers, uri| {
            admin_spa_fallback(fallback_auth.clone(), headers, uri)
        });
    }

    let rate_limiter = AuthRateLimiter::from_env();
    router
        .layer(middleware::from_fn_with_state(
            rate_limiter,
            auth_rate_limit_middleware,
        ))
        .layer(middleware::from_fn(origin_guard_and_cors_middleware))
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

pub fn build_customer_portal_router(
    collector: MetricsCollector,
    db: ControlPlaneDb,
    files_root: PathBuf,
    plugins: PluginEngine,
) -> Router {
    let summary = collector.summary();
    let version = env!("CARGO_PKG_VERSION").to_string();
    let ui_embedded = ui_is_compiled();
    let hostname = summary.hostname;
    let health_collector = collector.clone();

    let portal_api = build_customer_portal_api_router(PortalState {
        db,
        collector,
        files_root,
        plugins: plugins.clone(),
    });
    let webmail_api = build_standalone_webmail_api_router(plugins);

    let portal_rate_limiter = AuthRateLimiter::from_env();
    Router::new()
        .route(
            "/api/v1/health",
            get(move || {
                let version = version.clone();
                let hostname = hostname.clone();
                let collector = health_collector.clone();
                async move {
                    Json(HealthResponse {
                        status: "ok".to_string(),
                        server: "vpaneld-portal".to_string(),
                        role: "customer-portal".to_string(),
                        version,
                        ui_embedded,
                        hostname,
                        uptime_seconds: collector.summary().uptime_seconds,
                    })
                }
            }),
        )
        .merge(portal_api)
        .merge(webmail_api)
        .fallback(customer_portal_fallback)
        .layer(middleware::from_fn_with_state(
            portal_rate_limiter,
            auth_rate_limit_middleware,
        ))
        .layer(middleware::from_fn(origin_guard_and_cors_middleware))
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Method, Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn admin_router_serves_core_apis_and_auth_cookie_flow() {
        let collector = MetricsCollector::new("Test", "0.3.0-test");
        let auth = AuthManager::new("supardi", "test-pass", None, true);
        let plugins_dir = std::env::temp_dir().join("vpanel-routes-test-plugins");
        let plugins = PluginEngine::init(plugins_dir.clone());
        let db = ControlPlaneDb::open_in_memory().unwrap();
        let app = build_admin_router(
            collector,
            std::env::temp_dir(),
            plugins_dir.clone(),
            plugins,
            db,
            auth,
            false,
        );

        // Health stays accessible
        let health_res = app
            .clone()
            .oneshot(Request::builder().uri("/api/v1/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(health_res.status(), StatusCode::OK);

        // Unauthenticated browser visit to `/` redirects straight to `/login` when require_auth=true
        if ui_is_compiled() {
            let root_res = app
                .clone()
                .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(root_res.status(), StatusCode::TEMPORARY_REDIRECT);
            assert_eq!(
                root_res.headers().get(header::LOCATION).unwrap(),
                "/login"
            );

            // `/login` itself stays reachable (200)
            let login_page = app
                .clone()
                .oneshot(Request::builder().uri("/login").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(login_page.status(), StatusCode::OK);
        }

        // Protected route rejected before login when require_auth=true
        let unauth_summary = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/summary")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_summary.status(), StatusCode::UNAUTHORIZED);

        // Login via Argon2id sets HttpOnly cookie
        let login_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"username":"supardi","password":"test-pass"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);
        let set_cookie = login_res
            .headers()
            .get(header::SET_COOKIE)
            .expect("Set-Cookie header")
            .to_str()
            .unwrap()
            .to_string();
        assert!(set_cookie.contains("HttpOnly"));
        let cookie_pair = set_cookie.split(';').next().unwrap().to_string();

        // Authenticated summary, files, firewall & cron now succeed
        for uri in [
            "/api/v1/system/summary",
            "/api/v1/system/metrics",
            "/api/v1/files",
            "/api/v1/firewall",
            "/api/v1/cron",
            "/api/v1/plugins",
            "/api/v1/security/audit",
            "/api/v1/alerts/channels",
            "/api/v1/mailer",
            "/api/v1/webhooks/deploy",
            "/api/v1/fleet/nodes",
            "/api/v1/audit",
        ] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .header(header::COOKIE, &cookie_pair)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "failed URI: {uri}");
        }

        // Phase 3: Install -> Permission Diff Conflict (409) -> Approved Atomic Update (200) -> Rollback (200)
        let install_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/plugins/mail-suite/install")
                    .header(header::COOKIE, &cookie_pair)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"version":"1.4.2"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(install_res.status(), StatusCode::OK);

        let update_blocked = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/plugins/mail-suite/update")
                    .header(header::COOKIE, &cookie_pair)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"approvePermissionDiff":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(update_blocked.status(), StatusCode::CONFLICT);

        let update_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/plugins/mail-suite/update")
                    .header(header::COOKIE, &cookie_pair)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"approvePermissionDiff":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(update_ok.status(), StatusCode::OK);

        let rollback_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/plugins/mail-suite/rollback")
                    .header(header::COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rollback_ok.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&plugins_dir);
    }

    #[tokio::test]
    async fn customer_portal_isolates_admin_apis_and_supports_real_sqlite_auth_flow() {
        let collector = MetricsCollector::new("Test", "0.4.0-test");
        let db = ControlPlaneDb::open_in_memory().unwrap();
        let files_root = std::env::temp_dir().join("vpanel-portal-test-files");
        let portal_plugins_dir = std::env::temp_dir().join("vpanel-portal-test-plugins");
        let portal_plugins = PluginEngine::init(portal_plugins_dir.clone());
        let app = build_customer_portal_router(collector, db.clone(), files_root.clone(), portal_plugins);

        // 1. Root redirects to /portal/login, Admin APIs remain 100% 404 isolated
        let root_res = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(root_res.status(), StatusCode::TEMPORARY_REDIRECT);

        let admin_api_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/summary")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(admin_api_res.status(), StatusCode::NOT_FOUND);

        // 2. Wrong password -> 401
        let bad_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/portal/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"identifier":"tokobagus","password":"wrong-password"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

        // 3. Valid Argon2id customer login -> sets vpanel_portal_session cookie
        let good_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/portal/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"identifier":"tokobagus","password":"portal-demo-2026"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_login.status(), StatusCode::OK);
        let set_cookie = good_login
            .headers()
            .get(header::SET_COOKIE)
            .expect("portal login must set HttpOnly cookie")
            .to_str()
            .unwrap()
            .to_string();
        assert!(set_cookie.starts_with("vpanel_portal_session="));
        let cookie_pair = set_cookie.split(';').next().unwrap().to_string();

        // 4. Addon domain persisted to SQLite & detached cleanly
        let add_dom = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/portal/v1/domains")
                    .header(header::COOKIE, &cookie_pair)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"domain":"promo.tokobagus.test"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(add_dom.status(), StatusCode::CREATED);

        let del_dom = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/api/portal/v1/domains/promo.tokobagus.test")
                    .header(header::COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_dom.status(), StatusCode::OK);

        // 5. Logout revokes portal session
        let logout_res = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/portal/v1/auth/logout")
                    .header(header::COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(logout_res.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&files_root);
        let _ = std::fs::remove_dir_all(&portal_plugins_dir);
    }
}
