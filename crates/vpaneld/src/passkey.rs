use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use url::Url;
use uuid::Uuid;
use vpanel_core::{ApiMessage, AuthManager};
use webauthn_rs::prelude::{
    Passkey, PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, Webauthn, WebauthnBuilder,
};

use crate::db::{AdminPasskeyRecord, ControlPlaneDb};

const CHALLENGE_TTL: Duration = Duration::from_secs(300);

struct PendingReg {
    username: String,
    name: String,
    rp_id: String,
    rp_origin: Url,
    state: PasskeyRegistration,
    created_at: Instant,
}

struct PendingAuth {
    rp_id: String,
    rp_origin: Url,
    state: PasskeyAuthentication,
    created_at: Instant,
}

#[derive(Clone)]
pub struct PasskeyState {
    db: ControlPlaneDb,
    auth: AuthManager,
    pending_regs: Arc<Mutex<HashMap<String, PendingReg>>>,
    pending_auths: Arc<Mutex<HashMap<String, PendingAuth>>>,
}

impl PasskeyState {
    pub fn new(db: ControlPlaneDb, auth: AuthManager) -> Self {
        Self {
            db,
            auth,
            pending_regs: Arc::new(Mutex::new(HashMap::new())),
            pending_auths: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
        if let Some(session) = self.auth.verify_cookie_header(cookie) {
            return Ok(session.username);
        }
        if self.auth.require_auth() {
            return Err(StatusCode::UNAUTHORIZED);
        }
        Ok("admin".to_string())
    }
}

fn extract_rp_origin(headers: &HeaderMap) -> Result<(String, Url), String> {
    let origin_str = if let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "null")
    {
        origin.to_string()
    } else if let Some(host) = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| *s == "http" || *s == "https")
            .unwrap_or_else(|| {
                if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                    "http"
                } else {
                    "https"
                }
            });
        format!("{proto}://{host}")
    } else {
        return Err("Missing Origin or Host header for WebAuthn".to_string());
    };

    let parsed = Url::parse(&origin_str).map_err(|e| format!("Invalid WebAuthn origin: {e}"))?;
    let rp_id = parsed
        .host_str()
        .ok_or_else(|| "WebAuthn origin missing hostname".to_string())?
        .to_lowercase();
    Ok((rp_id, parsed))
}

fn build_webauthn(rp_id: &str, rp_origin: &Url) -> Result<Webauthn, String> {
    WebauthnBuilder::new(rp_id, rp_origin)
        .map_err(|e| format!("WebAuthn config error: {e}"))?
        .rp_name("vPanel")
        .build()
        .map_err(|e| format!("WebAuthn build error: {e}"))
}

pub fn build_passkey_router(state: PasskeyState) -> Router {
    Router::new()
        .route("/api/v1/auth/passkey/status", get(passkey_status_handler))
        .route("/api/v1/auth/passkeys", get(list_passkeys_handler))
        .route("/api/v1/auth/passkeys/{id}", delete(delete_passkey_handler))
        .route(
            "/api/v1/auth/passkey/register/start",
            post(register_start_handler),
        )
        .route(
            "/api/v1/auth/passkey/register/finish",
            post(register_finish_handler),
        )
        .route(
            "/api/v1/auth/passkey/login/start",
            post(login_start_handler),
        )
        .route(
            "/api/v1/auth/passkey/login/finish",
            post(login_finish_handler),
        )
        .with_state(state)
}

async fn passkey_status_handler(State(state): State<PasskeyState>, headers: HeaderMap) -> Response {
    let count = match extract_rp_origin(&headers) {
        Ok((rp_id, _)) => state.db.count_admin_passkeys_for_rp(&rp_id),
        Err(_) => state.db.list_admin_passkeys().len(),
    };
    Json(json!({
        "ok": true,
        "available": true,
        "registeredCount": count
    }))
    .into_response()
}

async fn list_passkeys_handler(State(state): State<PasskeyState>, headers: HeaderMap) -> Response {
    if let Err(code) = state.authorize(&headers) {
        return (
            code,
            Json(ApiMessage {
                ok: false,
                message: "Authentication required".to_string(),
            }),
        )
            .into_response();
    }
    let passkeys = state.db.list_admin_passkeys();
    Json(json!({
        "ok": true,
        "passkeys": passkeys
    }))
    .into_response()
}

async fn delete_passkey_handler(
    State(state): State<PasskeyState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let actor = match state.authorize(&headers) {
        Ok(u) => u,
        Err(code) => {
            return (
                code,
                Json(ApiMessage {
                    ok: false,
                    message: "Authentication required".to_string(),
                }),
            )
                .into_response();
        }
    };
    if !state.db.delete_admin_passkey(&id) {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "Passkey not found".to_string(),
            }),
        )
            .into_response();
    }
    state.db.append_audit(
        &actor,
        "control-plane",
        "auth",
        "Removed WebAuthn passkey",
        &id,
        "ok",
    );
    Json(ApiMessage {
        ok: true,
        message: "Passkey removed".to_string(),
    })
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterStartRequest {
    name: Option<String>,
}

async fn register_start_handler(
    State(state): State<PasskeyState>,
    headers: HeaderMap,
    Json(req): Json<RegisterStartRequest>,
) -> Response {
    let username = match state.authorize(&headers) {
        Ok(u) => u,
        Err(code) => {
            return (
                code,
                Json(ApiMessage {
                    ok: false,
                    message: "Authentication required".to_string(),
                }),
            )
                .into_response();
        }
    };

    let (rp_id, rp_origin) = match extract_rp_origin(&headers) {
        Ok(v) => v,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let webauthn = match build_webauthn(&rp_id, &rp_origin) {
        Ok(w) => w,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let existing = state.db.list_admin_passkeys_for_rp(&rp_id);
    let exclude_creds: Vec<_> = existing
        .iter()
        .filter_map(|rec| serde_json::from_str::<Passkey>(&rec.credential_json).ok())
        .map(|pk| pk.cred_id().clone())
        .collect();

    let user_uid = Uuid::new_v4();
    let (ccr, reg_state) = match webauthn.start_passkey_registration(
        user_uid,
        &username,
        &username,
        if exclude_creds.is_empty() {
            None
        } else {
            Some(exclude_creds)
        },
    ) {
        Ok(pair) => pair,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Failed to start passkey registration: {e}"),
                }),
            )
                .into_response();
        }
    };

    let challenge_id = Uuid::new_v4().to_string();
    let label = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Passkey")
        .chars()
        .take(64)
        .collect::<String>();

    if let Ok(mut guard) = state.pending_regs.lock() {
        guard.retain(|_, v| v.created_at.elapsed() < CHALLENGE_TTL);
        guard.insert(
            challenge_id.clone(),
            PendingReg {
                username,
                name: label,
                rp_id,
                rp_origin,
                state: reg_state,
                created_at: Instant::now(),
            },
        );
    }

    Json(json!({
        "ok": true,
        "challengeId": challenge_id,
        "options": ccr
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterFinishRequest {
    challenge_id: String,
    credential: RegisterPublicKeyCredential,
}

async fn register_finish_handler(
    State(state): State<PasskeyState>,
    headers: HeaderMap,
    Json(req): Json<RegisterFinishRequest>,
) -> Response {
    let actor = match state.authorize(&headers) {
        Ok(u) => u,
        Err(code) => {
            return (
                code,
                Json(ApiMessage {
                    ok: false,
                    message: "Authentication required".to_string(),
                }),
            )
                .into_response();
        }
    };

    let pending = state
        .pending_regs
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&req.challenge_id));

    let Some(pending) = pending else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Passkey registration challenge expired or invalid".to_string(),
            }),
        )
            .into_response();
    };

    if pending.created_at.elapsed() >= CHALLENGE_TTL {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Passkey registration challenge expired".to_string(),
            }),
        )
            .into_response();
    }

    let webauthn = match build_webauthn(&pending.rp_id, &pending.rp_origin) {
        Ok(w) => w,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let passkey = match webauthn.finish_passkey_registration(&req.credential, &pending.state) {
        Ok(pk) => pk,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Passkey verification failed: {e}"),
                }),
            )
                .into_response();
        }
    };

    let cred_json = match serde_json::to_string(&passkey) {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Failed to serialize passkey: {e}"),
                }),
            )
                .into_response();
        }
    };

    let rec = AdminPasskeyRecord {
        id: format!("pk-{}", Uuid::new_v4().simple()),
        username: pending.username,
        name: pending.name,
        rp_id: pending.rp_id,
        credential_json: cred_json,
        created_at: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        last_used_at: None,
    };

    if let Err(msg) = state.db.insert_admin_passkey(&rec) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response();
    }

    state.db.append_audit(
        &actor,
        "control-plane",
        "auth",
        "Registered WebAuthn passkey",
        &rec.name,
        "ok",
    );

    Json(json!({
        "ok": true,
        "message": format!("Passkey '{}' registered", rec.name),
        "passkey": rec
    }))
    .into_response()
}

async fn login_start_handler(State(state): State<PasskeyState>, headers: HeaderMap) -> Response {
    let (rp_id, rp_origin) = match extract_rp_origin(&headers) {
        Ok(v) => v,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let stored = state.db.list_admin_passkeys_for_rp(&rp_id);
    let passkeys: Vec<Passkey> = stored
        .iter()
        .filter_map(|rec| serde_json::from_str::<Passkey>(&rec.credential_json).ok())
        .collect();

    if passkeys.is_empty() {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: "No passkeys registered for this domain yet.".to_string(),
            }),
        )
            .into_response();
    }

    let webauthn = match build_webauthn(&rp_id, &rp_origin) {
        Ok(w) => w,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let (rcr, auth_state) = match webauthn.start_passkey_authentication(&passkeys) {
        Ok(pair) => pair,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Failed to start passkey sign-in: {e}"),
                }),
            )
                .into_response();
        }
    };

    let challenge_id = Uuid::new_v4().to_string();
    if let Ok(mut guard) = state.pending_auths.lock() {
        guard.retain(|_, v| v.created_at.elapsed() < CHALLENGE_TTL);
        guard.insert(
            challenge_id.clone(),
            PendingAuth {
                rp_id,
                rp_origin,
                state: auth_state,
                created_at: Instant::now(),
            },
        );
    }

    Json(json!({
        "ok": true,
        "challengeId": challenge_id,
        "options": rcr
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginFinishRequest {
    challenge_id: String,
    credential: PublicKeyCredential,
}

async fn login_finish_handler(
    State(state): State<PasskeyState>,
    Json(req): Json<LoginFinishRequest>,
) -> Response {
    let pending = state
        .pending_auths
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&req.challenge_id));

    let Some(pending) = pending else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Passkey sign-in challenge expired or invalid".to_string(),
            }),
        )
            .into_response();
    };

    if pending.created_at.elapsed() >= CHALLENGE_TTL {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Passkey sign-in challenge expired".to_string(),
            }),
        )
            .into_response();
    }

    let webauthn = match build_webauthn(&pending.rp_id, &pending.rp_origin) {
        Ok(w) => w,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let auth_result = match webauthn.finish_passkey_authentication(&req.credential, &pending.state) {
        Ok(res) => res,
        Err(e) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Passkey authentication failed: {e}"),
                }),
            )
                .into_response();
        }
    };

    let stored = state.db.list_admin_passkeys_for_rp(&pending.rp_id);
    let mut matched_username = "admin".to_string();
    let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
    for rec in stored {
        if let Ok(mut pk) = serde_json::from_str::<Passkey>(&rec.credential_json) {
            if pk.cred_id() == auth_result.cred_id() {
                matched_username = rec.username.clone();
                let _ = pk.update_credential(&auth_result);
                if let Ok(updated_json) = serde_json::to_string(&pk) {
                    let _ = state
                        .db
                        .update_admin_passkey_usage(&rec.id, &updated_json, &now_str);
                }
                break;
            }
        }
    }

    let (token, session) = state.auth.create_session(&matched_username, "passkey");
    let cookie_val = state.auth.build_set_cookie(&token);

    state.db.append_audit(
        &matched_username,
        "control-plane",
        "auth",
        "Signed in via WebAuthn passkey",
        &pending.rp_id,
        "ok",
    );

    let mut resp = Json(json!({
        "ok": true,
        "session": session
    }))
    .into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    resp
}
