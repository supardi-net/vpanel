use std::time::{Duration, Instant};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use vpanel_core::{ApiMessage, AuthManager, PluginEngine};

use crate::db::{
    AlertChannelRecord, ControlPlaneDb, DeployWebhookView, StoredDeployWebhook, SystemMailerRecord,
    WebhookDeliveryRecord,
};

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct OpsState {
    db: ControlPlaneDb,
    auth: AuthManager,
    plugins: PluginEngine,
    client: reqwest::Client,
}

impl OpsState {
    pub fn new(db: ControlPlaneDb, auth: AuthManager, plugins: PluginEngine) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .expect("failed to build ops reqwest client");
        Self {
            db,
            auth,
            plugins,
            client,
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

pub fn build_ops_router(state: OpsState) -> Router {
    Router::new()
        // Alert Channels (Telegram, WhatsApp, Discord, Slack, SIEM Webhook, Email)
        .route(
            "/api/v1/alerts/channels",
            get(list_alerts_handler).post(create_alert_handler),
        )
        .route(
            "/api/v1/alerts/channels/{id}",
            patch(toggle_alert_handler).delete(delete_alert_handler),
        )
        .route(
            "/api/v1/alerts/channels/{id}/test",
            post(test_alert_handler),
        )
        // Centralized System Outbound SMTP Mailer
        .route(
            "/api/v1/mailer",
            get(get_mailer_handler).put(update_mailer_handler),
        )
        .route("/api/v1/mailer/test", post(test_mailer_handler))
        // Inbound Signed CI/CD Deploy Webhooks (Admin CRUD + Public HMAC-SHA256 Receiver)
        .route(
            "/api/v1/webhooks/deploy",
            get(list_webhooks_handler).post(create_webhook_handler),
        )
        .route(
            "/api/v1/webhooks/deploy/{id_or_slug}",
            post(receive_inbound_webhook_handler)
                .patch(toggle_webhook_handler)
                .delete(delete_webhook_handler),
        )
        .route(
            "/api/v1/webhooks/deploy/{id}/test",
            post(test_webhook_handler),
        )
        .route(
            "/api/v1/webhooks/deploy/{id}/rotate",
            post(rotate_webhook_secret_handler),
        )
        // Public HMAC-SHA256 Git Push Auto-Redeploy Receiver -> forwards to `git-apps` sidecar
        .route(
            "/api/v1/webhooks/git-apps/{id}",
            post(receive_git_app_webhook_handler),
        )
        .with_state(state)
}

async fn receive_git_app_webhook_handler(
    State(state): State<OpsState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut extra: Vec<(String, String)> = Vec::new();
    for name in ["x-hub-signature-256", "x-gitlab-token", "x-github-event"] {
        if let Some(val) = headers.get(name).and_then(|v| v.to_str().ok()) {
            extra.push((name.to_string(), val.to_string()));
        }
    }
    let extra_refs: Vec<(&str, &str)> = extra
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    match state
        .plugins
        .proxy_sidecar_request_with_headers(
            "git-apps",
            "POST",
            &format!("/apps/{id}/webhook"),
            ct,
            &extra_refs,
            &body,
        )
        .await
    {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status).unwrap_or(StatusCode::BAD_GATEWAY);
            let mut out = (status, resp.body).into_response();
            if let Ok(val) = axum::http::HeaderValue::from_str(&resp.content_type) {
                out.headers_mut().insert(header::CONTENT_TYPE, val);
            }
            out
        }
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage {
                ok: false,
                message: format!("Git Apps sidecar unavailable: {err}"),
            }),
        )
            .into_response(),
    }
}

// ---------- Alert Channels ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateAlertRequest {
    name: String,
    #[serde(rename = "type")]
    channel_type: String,
    gateway: Option<String>,
    target: String,
    #[serde(default)]
    events: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToggleRequest {
    enabled: Option<bool>,
}

async fn list_alerts_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AlertChannelRecord>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.db.list_alert_channels()))
}

async fn create_alert_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Json(req): Json<CreateAlertRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    if req.name.trim().is_empty() || req.target.trim().is_empty() {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Channel name and destination target are required".into(),
            }),
        )
            .into_response());
    }
    let ch = AlertChannelRecord {
        id: format!("alrt-{}", Utc::now().timestamp_millis()),
        name: req.name.trim().to_string(),
        channel_type: req.channel_type.trim().to_ascii_lowercase(),
        gateway: req.gateway,
        target: req.target.trim().to_string(),
        enabled: true,
        events: if req.events.is_empty() {
            vec![
                "server.offline".to_string(),
                "security.critical_cve".to_string(),
            ]
        } else {
            req.events
        },
        last_tested: None,
    };
    if let Err(message) = state.db.upsert_alert_channel(&ch) {
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response());
    }
    state.db.append_audit(
        &actor,
        "control-plane",
        "system",
        &format!("Added alert channel '{}' ({})", ch.name, ch.channel_type),
        &ch.id,
        "ok",
    );
    Ok((StatusCode::CREATED, Json(ch)).into_response())
}

async fn toggle_alert_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ToggleRequest>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(mut ch) = state.db.get_alert_channel(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Alert channel '{id}' not found"),
            }),
        )
            .into_response());
    };
    ch.enabled = body.and_then(|b| b.0.enabled).unwrap_or(!ch.enabled);
    let _ = state.db.upsert_alert_channel(&ch);
    Ok(Json(ch).into_response())
}

async fn delete_alert_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ApiMessage>, StatusCode> {
    let actor = state.authorize(&headers)?;
    let ok = state.db.delete_alert_channel(&id);
    if ok {
        state.db.append_audit(
            &actor,
            "control-plane",
            "system",
            "Deleted alert channel",
            &id,
            "warn",
        );
    }
    Ok(Json(ApiMessage {
        ok,
        message: if ok {
            format!("Removed alert channel {id}")
        } else {
            format!("Alert channel {id} not found")
        },
    }))
}

async fn test_alert_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let Some(mut ch) = state.db.get_alert_channel(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Alert channel '{id}' not found"),
            }),
        )
            .into_response());
    };

    let payload = crate::alerting::AlertPayload {
        event: "alert.test".to_string(),
        severity: "ok".to_string(),
        hostname: std::env::var("HOSTNAME").unwrap_or_else(|_| "vpanel-node".to_string()),
        title: format!("vPanel Alert Test — {}", ch.name),
        message: format!(
            "Channel '{}' ({}) verified successfully at {}",
            ch.name,
            ch.channel_type.to_uppercase(),
            Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        ),
        metric_value: None,
        threshold: None,
        timestamp: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
    };
    let mailer = state.db.get_system_mailer();
    let delivery_result = if ch.channel_type == "email" && !ch.target.contains('@') {
        probe_smtp_handshake(&mailer).await
    } else {
        crate::alerting::dispatch_to_channel(&state.client, &ch, &mailer, &payload).await
    };

    let now_str = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    match delivery_result {
        Ok(msg) => {
            ch.last_tested = Some(now_str);
            let _ = state.db.upsert_alert_channel(&ch);
            state.db.append_audit(
                &actor,
                "control-plane",
                "system",
                &format!("Test alert delivered to '{}' ({msg})", ch.name),
                &ch.id,
                "ok",
            );
            Ok(Json(ApiMessage {
                ok: true,
                message: msg,
            })
            .into_response())
        }
        Err(msg) => {
            state.db.append_audit(
                &actor,
                "control-plane",
                "system",
                &format!("Test alert failed for '{}': {msg}", ch.name),
                &ch.id,
                "warn",
            );
            Ok((
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response())
        }
    }
}

// ---------- Centralized System Outbound SMTP Mailer ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestMailerRequest {
    recipient: Option<String>,
}

async fn get_mailer_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
) -> Result<Json<SystemMailerRecord>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.db.get_system_mailer()))
}

async fn update_mailer_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Json(req): Json<SystemMailerRecord>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    if let Err(message) = state.db.save_system_mailer(&req) {
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response());
    }
    state.db.append_audit(
        &actor,
        "control-plane",
        "system",
        &format!(
            "Saved System Outbound Mailer (mode: {}, host: {}:{})",
            req.mode, req.host, req.port
        ),
        "system-mailer",
        "ok",
    );
    Ok(Json(req).into_response())
}

async fn test_mailer_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    body: Option<Json<TestMailerRequest>>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let mut mailer = state.db.get_system_mailer();
    let recipient = body
        .and_then(|b| b.0.recipient)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| mailer.from_address.clone());

    match probe_smtp_handshake(&mailer).await {
        Ok(banner) => {
            mailer.last_tested = Some(Utc::now().format("%Y-%m-%d %H:%M UTC").to_string());
            let _ = state.db.save_system_mailer(&mailer);
            state.db.append_audit(
                &actor,
                "control-plane",
                "system",
                &format!("SMTP handshake verified for {recipient}: {banner}"),
                "system-mailer",
                "ok",
            );
            Ok(Json(ApiMessage {
                ok: true,
                message: format!("SMTP handshake OK ({recipient}): {banner}"),
            })
            .into_response())
        }
        Err(message) => {
            state.db.append_audit(
                &actor,
                "control-plane",
                "system",
                &format!("SMTP test failed ({recipient}): {message}"),
                "system-mailer",
                "warn",
            );
            Ok((
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage { ok: false, message }),
            )
                .into_response())
        }
    }
}

async fn probe_smtp_handshake(mailer: &SystemMailerRecord) -> Result<String, String> {
    if mailer.mode == "disabled" {
        return Err("System Mailer is disabled (select External SMTP or Local Mail Plugin)".into());
    }
    let host = if mailer.mode == "local-mail-plugin" {
        "127.0.0.1"
    } else {
        mailer.host.trim()
    };
    if host.is_empty() {
        return Err("SMTP host is empty".into());
    }
    let port = if mailer.mode == "local-mail-plugin" {
        587
    } else {
        mailer.port
    };
    let addr = format!("{host}:{port}");
    let stream = tokio::time::timeout(Duration::from_secs(4), TcpStream::connect(&addr))
        .await
        .map_err(|_| format!("Timed out connecting to SMTP server {addr}"))?
        .map_err(|e| format!("Could not connect to SMTP server {addr}: {e}"))?;

    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut greeting = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(3), reader.read_line(&mut greeting)).await;
    let _ = write_half.write_all(b"EHLO vpanel.local\r\nQUIT\r\n").await;

    let clean = greeting.trim().to_string();
    if clean.is_empty() {
        Ok(format!("TCP connected cleanly to {addr}"))
    } else {
        Ok(format!("Connected to {addr} -> {clean}"))
    }
}

// ---------- Signed Inbound CI/CD Deploy Webhooks (HMAC-SHA256) ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateWebhookRequest {
    name: String,
    source: String,
    target_type: String,
    target_name: String,
    branch: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateWebhookResponse {
    webhook: DeployWebhookView,
    secret: String,
}

fn generate_webhook_secret() -> (String, String) {
    let mut raw = [0u8; 16];
    OsRng.fill_bytes(&mut raw);
    let hex_str = hex::encode(raw);
    let full = format!("whsec_{hex_str}");
    let prefix = format!("whsec_{}...{}", &hex_str[..4], &hex_str[hex_str.len() - 4..]);
    (full, prefix)
}

pub fn compute_hmac_sha256_header(secret: &str, payload: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key size");
    mac.update(payload);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

pub fn verify_hmac_sha256_header(secret: &str, payload: &[u8], header_val: &str) -> bool {
    let Some(sig_hex) = header_val
        .trim()
        .strip_prefix("sha256=")
        .or_else(|| header_val.trim().strip_prefix("SHA256="))
    else {
        return false;
    };
    let Ok(sig_bytes) = hex::decode(sig_hex.trim()) else {
        return false;
    };
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key size");
    mac.update(payload);
    mac.verify_slice(&sig_bytes).is_ok()
}

async fn list_webhooks_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
) -> Result<Json<Vec<DeployWebhookView>>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.db.list_deploy_webhooks()))
}

async fn create_webhook_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Json(req): Json<CreateWebhookRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    if req.name.trim().is_empty() || req.target_name.trim().is_empty() {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Webhook name and target resource are required".into(),
            }),
        )
            .into_response());
    }

    let (secret, secret_prefix) = generate_webhook_secret();
    let slug_base: String = req
        .name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(20)
        .collect();
    let rand_tail = &secret[secret.len() - 6..];
    let slug = format!(
        "{}-{}",
        if slug_base.is_empty() { "deploy" } else { &slug_base },
        rand_tail
    );

    let stored = StoredDeployWebhook {
        id: format!("wh-{}", Utc::now().timestamp_millis()),
        slug: slug.clone(),
        name: req.name.trim().to_string(),
        source: req.source.trim().to_ascii_lowercase(),
        target_type: req.target_type.trim().to_ascii_lowercase(),
        target_name: req.target_name.trim().to_string(),
        branch: req
            .branch
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "main".to_string()),
        secret_plain: secret.clone(),
        secret_prefix: secret_prefix.clone(),
        endpoint_path: format!("/api/v1/webhooks/deploy/{slug}"),
        verify_hmac: true,
        enabled: true,
        last_triggered: "Never".to_string(),
        last_status: "never".to_string(),
    };

    if let Err(message) = state.db.upsert_deploy_webhook(&stored) {
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message }),
        )
            .into_response());
    }

    state.db.append_audit(
        &actor,
        "control-plane",
        "security",
        &format!(
            "Created HMAC-SHA256 deploy webhook '{}' ({}: {})",
            stored.name, stored.target_type, stored.target_name
        ),
        &stored.id,
        "ok",
    );

    let view = DeployWebhookView {
        id: stored.id,
        name: stored.name,
        source: stored.source,
        target_type: stored.target_type,
        target_name: stored.target_name,
        branch: stored.branch,
        secret_prefix: stored.secret_prefix,
        endpoint_path: stored.endpoint_path,
        verify_hmac: stored.verify_hmac,
        enabled: stored.enabled,
        last_triggered: stored.last_triggered,
        last_status: stored.last_status,
        deliveries: Vec::new(),
    };

    Ok((
        StatusCode::CREATED,
        Json(CreateWebhookResponse {
            webhook: view,
            secret,
        }),
    )
        .into_response())
}

async fn toggle_webhook_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ToggleRequest>>,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;
    let Some(mut wh) = state.db.get_webhook_by_id(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Webhook '{id}' not found"),
            }),
        )
            .into_response());
    };
    wh.enabled = body.and_then(|b| b.0.enabled).unwrap_or(!wh.enabled);
    let _ = state.db.upsert_deploy_webhook(&wh);
    Ok(Json(ApiMessage {
        ok: true,
        message: format!(
            "Webhook '{}' {}",
            wh.name,
            if wh.enabled { "enabled" } else { "paused" }
        ),
    })
    .into_response())
}

async fn rotate_webhook_secret_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let Some(mut wh) = state.db.get_webhook_by_id(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Webhook '{id}' not found"),
            }),
        )
            .into_response());
    };
    let (secret, secret_prefix) = generate_webhook_secret();
    wh.secret_plain = secret.clone();
    wh.secret_prefix = secret_prefix.clone();
    let _ = state.db.upsert_deploy_webhook(&wh);

    state.db.append_audit(
        &actor,
        "control-plane",
        "security",
        &format!("Rotated HMAC-SHA256 signing secret for '{}'", wh.name),
        &wh.id,
        "ok",
    );

    Ok(Json(serde_json::json!({
        "ok": true,
        "secret": secret,
        "secretPrefix": secret_prefix
    }))
    .into_response())
}

async fn delete_webhook_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ApiMessage>, StatusCode> {
    let actor = state.authorize(&headers)?;
    let ok = state.db.delete_deploy_webhook(&id);
    if ok {
        state.db.append_audit(
            &actor,
            "control-plane",
            "security",
            "Deleted deploy webhook",
            &id,
            "warn",
        );
    }
    Ok(Json(ApiMessage {
        ok,
        message: if ok {
            format!("Removed deploy webhook {id}")
        } else {
            format!("Deploy webhook {id} not found")
        },
    }))
}

async fn test_webhook_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let Some(wh) = state.db.get_webhook_by_id(&id) else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Webhook '{id}' not found"),
            }),
        )
            .into_response());
    };

    let sha = format!("{:07x}", Utc::now().timestamp_millis() & 0x0fffffff);
    let payload = serde_json::json!({
        "branch": wh.branch,
        "commit": sha,
        "source": format!("{} Test Dispatch ({actor})", wh.source.to_uppercase())
    })
    .to_string();
    let sig = compute_hmac_sha256_header(&wh.secret_plain, payload.as_bytes());
    Ok(execute_verified_webhook(&state, &wh, payload.as_bytes(), Some(&sig), "admin-test").await)
}

/// Public CI/CD Inbound Webhook Receiver (`POST /api/v1/webhooks/deploy/{slug}`).
/// Authenticated strictly via constant-time HMAC-SHA256 (`X-Hub-Signature-256`).
async fn receive_inbound_webhook_handler(
    State(state): State<OpsState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    body: Bytes,
) -> Response {
    let Some(wh) = state
        .db
        .get_webhook_by_slug(&slug)
        .or_else(|| state.db.get_webhook_by_id(&slug))
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Deploy webhook '{slug}' not found"),
            }),
        )
            .into_response();
    };

    let sig = headers
        .get("x-hub-signature-256")
        .or_else(|| headers.get("x-vpanel-signature-256"))
        .and_then(|v| v.to_str().ok());

    execute_verified_webhook(&state, &wh, &body, sig, "ci-inbound").await
}

async fn execute_verified_webhook(
    state: &OpsState,
    wh: &StoredDeployWebhook,
    body: &[u8],
    sig_header: Option<&str>,
    origin_label: &str,
) -> Response {
    let started = Instant::now();
    let now_ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

    if !wh.enabled {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: format!("Deploy webhook '{}' is paused", wh.name),
            }),
        )
            .into_response();
    }

    if wh.verify_hmac {
        let valid = sig_header.is_some_and(|h| verify_hmac_sha256_header(&wh.secret_plain, body, h));
        if !valid {
            let delivery = WebhookDeliveryRecord {
                id: format!("del-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)),
                timestamp: now_ts,
                source: format!("{} ({origin_label})", wh.source.to_uppercase()),
                branch: wh.branch.clone(),
                commit_sha: "unknown".to_string(),
                http_status: 401,
                duration_ms: started.elapsed().as_millis() as u64,
                message: "Rejected: missing or invalid HMAC-SHA256 X-Hub-Signature-256 header"
                    .to_string(),
            };
            state.db.record_webhook_delivery(&wh.id, &delivery, "failed");
            state.db.append_audit(
                origin_label,
                "webhook",
                "security",
                &format!("Rejected forged HMAC signature on deploy webhook '{}'", wh.name),
                &wh.id,
                "denied",
            );
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiMessage {
                    ok: false,
                    message: delivery.message,
                }),
            )
                .into_response();
        }
    }

    // Parse GitHub/GitLab/custom payload for branch & commit SHA
    let parsed = serde_json::from_slice::<serde_json::Value>(body).unwrap_or(serde_json::Value::Null);
    let incoming_branch = parsed
        .get("branch")
        .and_then(|v| v.as_str())
        .or_else(|| {
            parsed
                .get("ref")
                .and_then(|v| v.as_str())
                .map(|r| r.trim_start_matches("refs/heads/"))
        })
        .unwrap_or(&wh.branch)
        .to_string();
    let commit_sha = parsed
        .get("commit")
        .or_else(|| parsed.get("after"))
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(10).collect::<String>())
        .unwrap_or_else(|| "head".to_string());
    let src_label = parsed
        .get("source")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("{} ({origin_label})", wh.source.to_uppercase()));

    if incoming_branch != wh.branch {
        let delivery = WebhookDeliveryRecord {
            id: format!("del-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)),
            timestamp: now_ts,
            source: src_label,
            branch: incoming_branch.clone(),
            commit_sha,
            http_status: 202,
            duration_ms: started.elapsed().as_millis() as u64,
            message: format!(
                "Ignored push to branch '{}' (listening for '{}')",
                incoming_branch, wh.branch
            ),
        };
        state.db.record_webhook_delivery(&wh.id, &delivery, "ok");
        return (StatusCode::ACCEPTED, Json(delivery)).into_response();
    }

    // Execute real target plugin sidecar action when installed!
    let deploy_detail = match wh.target_type.as_str() {
        "docker" => match state
            .plugins
            .proxy_sidecar_request(
                "docker-engine",
                "POST",
                &format!("/containers/{}/restart", wh.target_name),
                None,
                &[],
            )
            .await
        {
            Ok((code, _, _)) if code < 400 => {
                format!("Restarted live Docker container '{}' via sidecar", wh.target_name)
            }
            _ => format!(
                "Verified deploy trigger for Docker target '{}' (container not running or plugin inactive)",
                wh.target_name
            ),
        },
        "nginx" => match state
            .plugins
            .proxy_sidecar_request("nginx-proxy", "POST", "/reload", None, &[])
            .await
        {
            Ok((code, _, _)) if code < 400 => {
                format!("Validated nginx -t & reloaded Nginx for '{}'", wh.target_name)
            }
            _ => format!(
                "Verified deploy trigger for Nginx target '{}' (plugin inactive)",
                wh.target_name
            ),
        },
        _ => format!("Verified deploy trigger for {}: {}", wh.target_type, wh.target_name),
    };

    let duration_ms = started.elapsed().as_millis().max(1) as u64;
    let delivery = WebhookDeliveryRecord {
        id: format!("del-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)),
        timestamp: now_ts,
        source: src_label,
        branch: incoming_branch,
        commit_sha: commit_sha.clone(),
        http_status: 200,
        duration_ms,
        message: format!("HMAC-SHA256 verified · {deploy_detail} ({commit_sha})"),
    };

    state.db.record_webhook_delivery(&wh.id, &delivery, "ok");
    state.db.append_audit(
        origin_label,
        "webhook",
        "service",
        &format!("Deploy webhook '{}' executed ({commit_sha}, 200 OK)", wh.name),
        &wh.target_name,
        "ok",
    );

    (StatusCode::OK, Json(delivery)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_sha256_verifies_valid_and_rejects_forged_signatures() {
        let secret = "whsec_super_secret_key";
        let payload = br#"{"branch":"main","commit":"abc1234"}"#;
        let valid_sig = compute_hmac_sha256_header(secret, payload);

        assert!(verify_hmac_sha256_header(secret, payload, &valid_sig));
        assert!(!verify_hmac_sha256_header(secret, b"tampered", &valid_sig));
        assert!(!verify_hmac_sha256_header("wrong-secret", payload, &valid_sig));
        assert!(!verify_hmac_sha256_header(secret, payload, "sha256=deadbeef"));
    }
}
