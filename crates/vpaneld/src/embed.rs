use axum::{
    http::{header, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Redirect, Response},
};
#[cfg(feature = "embed-ui")]
use axum::http::HeaderValue;
use vpanel_core::AuthManager;

#[cfg(feature = "embed-ui")]
#[derive(rust_embed::Embed)]
#[folder = "../../web/build"]
struct EmbeddedWebUi;

pub const fn ui_is_compiled() -> bool {
    cfg!(feature = "embed-ui")
}

#[cfg(feature = "embed-ui")]
fn serve_asset(path: &str) -> Option<Response> {
    let file = EmbeddedWebUi::get(path)?;
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache_control = if path.starts_with("_app/immutable/") {
        "public, max-age=31536000, immutable"
    } else if path == "index.html" {
        "no-cache, no-store, must-revalidate"
    } else {
        "public, max-age=3600"
    };

    let mut res = (StatusCode::OK, file.data.into_owned()).into_response();
    if let Ok(ct) = HeaderValue::from_str(mime.as_ref()) {
        res.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache_control));
    Some(res)
}

#[cfg(not(feature = "embed-ui"))]
fn serve_asset(_path: &str) -> Option<Response> {
    None
}

/// Serves the full Admin / Control Plane SvelteKit SPA with `index.html` fallback.
/// When `AuthManager::require_auth()` is enabled, unauthenticated HTML navigations
/// to protected Admin routes redirect directly to `/login` (HTTP 307).
pub async fn admin_spa_fallback(
    auth: AuthManager,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let path = uri.path();
    let raw = path.trim_start_matches('/');
    if raw.starts_with("api/") || raw.starts_with("ws/") {
        return (StatusCode::NOT_FOUND, "API route not found").into_response();
    }

    // Always allow static compiled assets (_app/*, favicon, etc.)
    if !raw.is_empty() {
        if let Some(res) = serve_asset(raw) {
            return res;
        }
    }

    // Enforce server-side redirect to /login for unauthenticated Admin HTML requests
    let is_public_page = path == "/login"
        || path == "/portal"
        || path.starts_with("/portal/")
        || path == "/webmail"
        || path.starts_with("/webmail/");
    if auth.require_auth() && !is_public_page {
        let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
        if auth.verify_cookie_header(cookie).is_none() {
            return Redirect::temporary("/login").into_response();
        }
    }

    if let Some(index) = serve_asset("index.html") {
        return index;
    }

    (
        StatusCode::SERVICE_UNAVAILABLE,
        "vpaneld compiled without embedded WebUI (headless mode)",
    )
        .into_response()
}

/// Serves ONLY the Customer Hosting Portal (`/portal*` + static assets) on port `:2083`.
/// Admin routes are never served on the public Customer Portal port.
pub async fn customer_portal_fallback(uri: Uri) -> Response {
    let path = uri.path();
    if path == "/" {
        return Redirect::temporary("/portal/login").into_response();
    }
    if path.starts_with("/api/") || path.starts_with("/ws/") {
        return (StatusCode::NOT_FOUND, "Not available on Customer Portal port").into_response();
    }

    let raw = path.trim_start_matches('/');
    let is_static_asset = raw.starts_with("_app/") || raw == "favicon.svg" || raw == "robots.txt";
    if is_static_asset {
        if let Some(res) = serve_asset(raw) {
            return res;
        }
    }

    if path == "/portal"
        || path.starts_with("/portal/")
        || path == "/webmail"
        || path.starts_with("/webmail/")
    {
        if let Some(index) = serve_asset("index.html") {
            return index;
        }
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Customer Portal UI unavailable (compiled headless)",
        )
            .into_response();
    }

    // Any non-portal path (e.g. /security, /terminal, /settings) redirects cleanly to Customer Login
    Redirect::temporary("/portal/login").into_response()
}
