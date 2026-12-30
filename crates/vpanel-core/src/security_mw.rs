use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

/// Constant-time byte comparison to prevent timing side-channels on bearer tokens / API keys.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Sliding-window per-IP rate limiter for sensitive authentication & billing endpoints.
/// Blocks brute-force & Argon2id CPU exhaustion attacks with `HTTP 429 Too Many Requests`
/// BEFORE password hashing runs.
#[derive(Clone)]
pub struct AuthRateLimiter {
    inner: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    max_requests: usize,
    window: Duration,
}

impl AuthRateLimiter {
    pub fn from_env() -> Self {
        let max_req = std::env::var("VPANEL_AUTH_RATE_LIMIT")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n >= 3)
            .unwrap_or(10);
        let window_secs = std::env::var("VPANEL_AUTH_RATE_WINDOW_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&s| s >= 5)
            .unwrap_or(60);
        Self::new(max_req, Duration::from_secs(window_secs))
    }

    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            max_requests: max_requests.max(1),
            window,
        }
    }

    /// Returns `Ok(())` if allowed, or `Err(retry_after_secs)` if the IP exceeded the rate limit.
    pub fn check_and_record(&self, key: &str) -> Result<(), u64> {
        let now = Instant::now();
        let Ok(mut map) = self.inner.lock() else {
            return Ok(());
        };
        // Bound memory under distributed IP floods
        if map.len() > 4096 {
            map.retain(|_, hits| {
                hits.retain(|t| now.duration_since(*t) < self.window);
                !hits.is_empty()
            });
        }
        let hits = map.entry(key.to_string()).or_default();
        hits.retain(|t| now.duration_since(*t) < self.window);
        if hits.len() >= self.max_requests {
            let oldest = hits.first().copied().unwrap_or(now);
            let elapsed = now.duration_since(oldest);
            let retry = self
                .window
                .saturating_sub(elapsed)
                .as_secs()
                .max(1);
            return Err(retry);
        }
        hits.push(now);
        Ok(())
    }
}

fn is_rate_limited_auth_path(method: &Method, path: &str) -> bool {
    if !matches!(*method, Method::POST | Method::PUT) {
        return false;
    }
    matches!(
        path,
        "/api/v1/auth/login"
            | "/api/portal/v1/auth/login"
            | "/api/portal/v1/auth/forgot"
            | "/api/webmail/auth/login"
            | "/api/webmail/auth/recover"
            | "/api/v1/fleet/enroll"
    ) || path.starts_with("/api/v1/billing/")
}

fn extract_client_ip(headers: &HeaderMap) -> String {
    if let Some(ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return ip.to_string();
    }
    if let Some(xff) = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
    {
        if let Some(first) = xff.split(',').next().map(str::trim).filter(|s| !s.is_empty()) {
            return first.to_string();
        }
    }
    "direct".to_string()
}

pub async fn auth_rate_limit_middleware(
    State(limiter): State<AuthRateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    if is_rate_limited_auth_path(req.method(), &path) {
        // Bucket per (client_ip, route_group) so login attempts don't starve unrelated billing API calls
        let group = if path.starts_with("/api/v1/billing/") {
            "billing"
        } else {
            &path
        };
        let ip = extract_client_ip(req.headers());
        let key = format!("{ip}|{group}");
        if let Err(retry_after) = limiter.check_and_record(&key) {
            let mut resp = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "ok": false,
                    "message": format!("Too many requests from your IP. Please retry in {retry_after}s."),
                    "retryAfterSeconds": retry_after
                })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
                resp.headers_mut().insert(header::RETRY_AFTER, val);
            }
            return resp;
        }
    }
    next.run(req).await
}

fn configured_allowed_origins() -> Vec<String> {
    std::env::var("VPANEL_ALLOWED_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().trim_end_matches('/').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

fn extract_origin_host_port(origin: &str) -> Option<String> {
    let clean = origin.trim().trim_end_matches('/');
    let rest = clean
        .strip_prefix("https://")
        .or_else(|| clean.strip_prefix("http://"))?;
    let host_port = rest.split('/').next()?;
    if host_port.is_empty() {
        None
    } else {
        Some(host_port.to_ascii_lowercase())
    }
}

fn normalize_host(host: &str) -> String {
    let clean = host.trim().to_ascii_lowercase();
    clean
        .strip_suffix(":443")
        .or_else(|| clean.strip_suffix(":80"))
        .unwrap_or(&clean)
        .to_string()
}

fn is_origin_allowed(origin: &str, host_header: Option<&str>, allowlist: &[String]) -> bool {
    let clean_origin = origin.trim().trim_end_matches('/').to_ascii_lowercase();
    if allowlist.iter().any(|allowed| allowed == &clean_origin) {
        return true;
    }
    let Some(origin_hp) = extract_origin_host_port(&clean_origin) else {
        return false;
    };
    let Some(req_host) = host_header.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    normalize_host(&origin_hp) == normalize_host(req_host)
}

/// Strict Same-Origin CORS + Anti-CSRF & Cross-Site WebSocket Hijacking (CSWSH) Origin Guard.
/// Replaces `CorsLayer::permissive()`:
/// - Never emits wildcard `*` with credentials.
/// - Rejects cross-origin mutating requests (`POST`/`PUT`/`PATCH`/`DELETE`) and cross-origin
///   WebSocket upgrades (including `/api/v1/ws/terminal` PTY) with `HTTP 403 Forbidden`.
pub async fn origin_guard_and_cors_middleware(req: Request, next: Next) -> Response {
    let allowlist = configured_allowed_origins();
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let sec_fetch_site = req
        .headers()
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_ascii_lowercase());
    let is_ws_upgrade = req
        .headers()
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);

    // 1. Handle CORS Preflight OPTIONS strictly
    if req.method() == Method::OPTIONS {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::NO_CONTENT;
        if let Some(ref orig) = origin {
            if is_origin_allowed(orig, host.as_deref(), &allowlist) {
                if let Ok(val) = HeaderValue::from_str(orig) {
                    resp.headers_mut()
                        .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, val);
                }
                resp.headers_mut().insert(
                    header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
                    HeaderValue::from_static("true"),
                );
                resp.headers_mut().insert(
                    header::ACCESS_CONTROL_ALLOW_METHODS,
                    HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS"),
                );
                resp.headers_mut().insert(
                    header::ACCESS_CONTROL_ALLOW_HEADERS,
                    HeaderValue::from_static(
                        "Content-Type, Authorization, X-vPanel-Billing-Key, X-Requested-With",
                    ),
                );
                resp.headers_mut()
                    .insert(header::VARY, HeaderValue::from_static("Origin"));
            } else {
                *resp.status_mut() = StatusCode::FORBIDDEN;
            }
        }
        return resp;
    }

    // 2. Anti-CSRF & Cross-Site WebSocket Hijacking (CSWSH) Guard
    let path = req.uri().path();
    let is_mutating = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let is_machine_webhook = path.starts_with("/api/v1/webhooks/inbound/")
        || path.starts_with("/api/v1/webhooks/git-apps/")
        || path == "/api/v1/fleet/enroll";
    let has_machine_auth = req.headers().contains_key(header::AUTHORIZATION)
        || req.headers().contains_key("x-vpanel-billing-key");
    let has_session_cookie = req
        .headers()
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(|c| {
            c.contains("vpanel_session=")
                || c.contains("vpanel_portal_session=")
                || c.contains("vpanel_webmail_session=")
        })
        .unwrap_or(false);

    if (is_mutating || is_ws_upgrade) && !is_machine_webhook && (has_session_cookie || !has_machine_auth) {
        if let Some(ref orig) = origin {
            if !is_origin_allowed(orig, host.as_deref(), &allowlist) {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "ok": false,
                        "message": "Cross-origin request blocked by vPanel Origin Guard"
                    })),
                )
                    .into_response();
            }
        } else if sec_fetch_site.as_deref() == Some("cross-site") {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "ok": false,
                    "message": "Cross-site browser request blocked by vPanel Origin Guard"
                })),
            )
                .into_response();
        }
    }

    let mut resp = next.run(req).await;
    if let Some(ref orig) = origin {
        if is_origin_allowed(orig, host.as_deref(), &allowlist) {
            if let Ok(val) = HeaderValue::from_str(orig) {
                resp.headers_mut()
                    .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, val);
            }
            resp.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
                HeaderValue::from_static("true"),
            );
            resp.headers_mut()
                .insert(header::VARY, HeaderValue::from_static("Origin"));
        }
    }
    resp
}

const VPANEL_CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' ws: wss:; frame-ancestors 'none'; base-uri 'self'; form-action 'self'";

/// Defense-in-depth HTTP security headers middleware (anti-clickjacking, CSP, nosniff,
/// no-referrer, Permissions-Policy, and `Cache-Control: no-store` for API responses).
pub async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let is_api = req.uri().path().starts_with("/api/");
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers
        .entry(header::X_FRAME_OPTIONS)
        .or_insert_with(|| HeaderValue::from_static("DENY"));
    headers
        .entry(header::X_CONTENT_TYPE_OPTIONS)
        .or_insert_with(|| HeaderValue::from_static("nosniff"));
    headers
        .entry(header::REFERRER_POLICY)
        .or_insert_with(|| HeaderValue::from_static("no-referrer"));
    headers
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert_with(|| HeaderValue::from_static(VPANEL_CSP));
    headers
        .entry(header::HeaderName::from_static("permissions-policy"))
        .or_insert_with(|| {
            HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()")
        });
    if is_api {
        headers
            .entry(header::CACHE_CONTROL)
            .or_insert_with(|| HeaderValue::from_static("no-store"));
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{middleware, routing::post, Router};
    use tower::ServiceExt;

    #[test]
    fn constant_time_eq_and_origin_matching_work() {
        assert!(constant_time_eq(b"secret-123", b"secret-123"));
        assert!(!constant_time_eq(b"secret-123", b"secret-124"));
        assert!(!constant_time_eq(b"short", b"longer"));

        assert!(is_origin_allowed("https://panel.vpanel.test", Some("panel.vpanel.test"), &[]));
        assert!(is_origin_allowed("https://panel.vpanel.test:443", Some("panel.vpanel.test"), &[]));
        assert!(!is_origin_allowed("https://evil.example", Some("panel.vpanel.test"), &[]));
        assert!(is_origin_allowed(
            "http://localhost:5173",
            Some("127.0.0.1:8443"),
            &["http://localhost:5173".to_string()]
        ));
    }

    #[tokio::test]
    async fn auth_rate_limiter_blocks_brute_force_with_429() {
        let limiter = AuthRateLimiter::new(3, Duration::from_secs(60));
        let app = Router::new()
            .route("/api/v1/auth/login", post(|| async { StatusCode::UNAUTHORIZED }))
            .layer(middleware::from_fn_with_state(
                limiter,
                auth_rate_limit_middleware,
            ));

        for _ in 0..3 {
            let req = Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("x-real-ip", "203.0.113.99")
                .body(Body::empty())
                .unwrap();
            let resp = app.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        }
        // 4th attempt MUST be blocked with HTTP 429 + Retry-After before touching Argon2id
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/auth/login")
            .header("x-real-ip", "203.0.113.99")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(resp.headers().contains_key(header::RETRY_AFTER));
    }

    #[tokio::test]
    async fn origin_guard_blocks_cross_site_csrf_and_websocket_hijack() {
        let app = Router::new()
            .route("/api/v1/firewall/rules", post(|| async { StatusCode::OK }))
            .route("/api/v1/ws/terminal", axum::routing::get(|| async { StatusCode::OK }))
            .layer(middleware::from_fn(origin_guard_and_cors_middleware))
            .layer(middleware::from_fn(security_headers_middleware));

        // 1. Cross-origin POST -> 403 Forbidden
        let evil_post = Request::builder()
            .method("POST")
            .uri("/api/v1/firewall/rules")
            .header(header::HOST, "panel.vpanel.test")
            .header(header::ORIGIN, "https://attacker.evil")
            .header(header::COOKIE, "vpanel_session=abc")
            .body(Body::empty())
            .unwrap();
        let r1 = app.clone().oneshot(evil_post).await.unwrap();
        assert_eq!(r1.status(), StatusCode::FORBIDDEN);
        assert_eq!(r1.headers().get(header::X_FRAME_OPTIONS).unwrap(), "DENY");
        assert!(r1.headers().contains_key(header::CONTENT_SECURITY_POLICY));

        // 2. Cross-origin WebSocket PTY hijack -> 403 Forbidden
        let evil_ws = Request::builder()
            .method("GET")
            .uri("/api/v1/ws/terminal")
            .header(header::HOST, "panel.vpanel.test")
            .header(header::ORIGIN, "https://attacker.evil")
            .header(header::UPGRADE, "websocket")
            .header(header::COOKIE, "vpanel_session=abc")
            .body(Body::empty())
            .unwrap();
        let r2 = app.clone().oneshot(evil_ws).await.unwrap();
        assert_eq!(r2.status(), StatusCode::FORBIDDEN);

        // 3. Same-origin POST -> 200 OK
        let ok_post = Request::builder()
            .method("POST")
            .uri("/api/v1/firewall/rules")
            .header(header::HOST, "panel.vpanel.test")
            .header(header::ORIGIN, "https://panel.vpanel.test")
            .header(header::COOKIE, "vpanel_session=abc")
            .body(Body::empty())
            .unwrap();
        let r3 = app.oneshot(ok_post).await.unwrap();
        assert_eq!(r3.status(), StatusCode::OK);
    }
}
