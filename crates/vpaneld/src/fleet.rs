use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, delete, get, post},
    Json, Router,
};
use chrono::Utc;
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vpanel_core::{ApiMessage, AuthManager, HealthResponse};

use crate::db::{AuditLogEntry, ControlPlaneDb, PersistedFleetNode};
use crate::fleet_ca::{
    CreateJoinTokenRequest, EnrollAgentRequest, FleetCaInfo, FleetCaManager,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetNodeView {
    pub id: String,
    pub name: String,
    pub endpoint: String,
    pub has_token: bool,
    pub region: String,
    pub connection_mode: String,
    pub status: String,
    pub hostname: Option<String>,
    pub version: Option<String>,
    pub last_checked: String,
}

impl From<&PersistedFleetNode> for FleetNodeView {
    fn from(n: &PersistedFleetNode) -> Self {
        Self {
            id: n.id.clone(),
            name: n.name.clone(),
            endpoint: n.endpoint.clone(),
            has_token: n.bearer_token.is_some(),
            region: n.region.clone(),
            connection_mode: n.connection_mode.clone(),
            status: n.status.clone(),
            hostname: n.hostname.clone(),
            version: n.version.clone(),
            last_checked: n.last_checked.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterFleetNodeRequest {
    pub id: Option<String>,
    pub name: String,
    pub endpoint: String,
    pub bearer_token: Option<String>,
    pub region: Option<String>,
    pub connection_mode: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendAuditRequest {
    pub category: String,
    pub action: String,
    pub target: String,
    pub status: Option<String>,
}

#[derive(Clone)]
pub struct FleetState {
    nodes: Arc<RwLock<HashMap<String, PersistedFleetNode>>>,
    client: reqwest::Client,
    auth: AuthManager,
    db: ControlPlaneDb,
    ca: FleetCaManager,
}

impl FleetState {
    pub fn new(auth: AuthManager, db: ControlPlaneDb, data_dir: PathBuf) -> Self {
        let ca = FleetCaManager::init(&data_dir);
        let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(10));
        // Load custom CA certificate or fall back automatically to Control Plane Internal Fleet CA
        let ca_path = std::env::var("VPANEL_FLEET_CA_CERT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| ca.ca_cert_path());
        if let Ok(pem) = std::fs::read(&ca_path) {
            if let Ok(cert) = reqwest::Certificate::from_pem(&pem) {
                builder = builder.add_root_certificate(cert);
            }
        }
        // Load client certificate + private key PEM bundle or fall back to Internal CA client identity
        let id_path = std::env::var("VPANEL_FLEET_CLIENT_IDENTITY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| ca.control_client_pem_path());
        if let Ok(pem) = std::fs::read(&id_path) {
            if let Ok(identity) = reqwest::Identity::from_pem(&pem) {
                builder = builder.identity(identity);
            }
        }
        let client = builder.build().expect("failed to build reqwest client");
        let mut initial = HashMap::new();
        for node in db.load_fleet_nodes() {
            initial.insert(node.id.clone(), node);
        }
        Self {
            nodes: Arc::new(RwLock::new(initial)),
            client,
            auth,
            db,
            ca,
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

pub fn build_fleet_router(state: FleetState) -> Router {
    Router::new()
        .route("/api/v1/fleet/nodes", get(list_nodes).post(register_node))
        .route("/api/v1/fleet/nodes/{id}", delete(remove_node))
        .route("/api/v1/fleet/nodes/{id}/update", post(update_remote_node))
        .route("/api/v1/fleet/nodes/{id}/proxy/{*rest}", any(proxy_to_node))
        .route("/api/v1/fleet/ca", get(fleet_ca_info_handler))
        .route("/api/v1/fleet/join-tokens", post(create_join_token_handler))
        .route(
            "/api/v1/fleet/join-tokens/{id}",
            delete(revoke_join_token_handler),
        )
        .route("/api/v1/fleet/enroll", post(enroll_agent_handler))
        .route("/api/v1/audit", get(list_audit).post(append_audit))
        .with_state(state)
}

async fn list_nodes(
    State(state): State<FleetState>,
    headers: HeaderMap,
) -> Result<Json<Vec<FleetNodeView>>, StatusCode> {
    state.authorize(&headers)?;
    let mut list: Vec<FleetNodeView> = state
        .nodes
        .read()
        .map(|g| g.values().map(FleetNodeView::from).collect())
        .unwrap_or_default();
    list.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Json(list))
}

async fn register_node(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Json(req): Json<RegisterFleetNodeRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;

    let endpoint = req.endpoint.trim().trim_end_matches('/').to_string();
    let require_tls = matches!(
        std::env::var("VPANEL_FLEET_REQUIRE_TLS")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    );
    if require_tls && !endpoint.starts_with("https://") {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "VPANEL_FLEET_REQUIRE_TLS is enabled: remote agent endpoints must use https:// (TLS/mTLS)"
                    .to_string(),
            }),
        )
            .into_response());
    }
    if !(endpoint.starts_with("http://") || endpoint.starts_with("https://")) {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Endpoint must start with http:// or https://".to_string(),
            }),
        )
            .into_response());
    }

    let id = req
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            let slug: String = req
                .name
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            format!("node-{}", slug.trim_matches('-'))
        });

    let probe_url = format!("{endpoint}/api/v1/health");
    let (status, hostname, version) = match state
        .client
        .get(&probe_url)
        .timeout(Duration::from_secs(3))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => match resp.json::<HealthResponse>().await {
            Ok(health) => (
                "online".to_string(),
                Some(health.hostname),
                Some(health.version),
            ),
            Err(_) => ("online".to_string(), None, None),
        },
        _ => ("unreachable".to_string(), None, None),
    };

    let node = PersistedFleetNode {
        id: id.clone(),
        name: req.name.trim().to_string(),
        endpoint,
        bearer_token: req
            .bearer_token
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        region: req
            .region
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Remote Node".to_string()),
        connection_mode: req
            .connection_mode
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "mtls-agent".to_string()),
        status: status.clone(),
        hostname,
        version,
        last_checked: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
    };

    let view = FleetNodeView::from(&node);
    let _ = state.db.upsert_fleet_node(&node);
    state.db.append_audit(
        &actor,
        "control-plane",
        "system",
        &format!("Registered remote node '{}' ({})", node.name, status),
        &id,
        if status == "online" { "ok" } else { "warn" },
    );

    if let Ok(mut guard) = state.nodes.write() {
        guard.insert(id, node);
    }

    Ok((StatusCode::CREATED, Json(view)).into_response())
}

async fn remove_node(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ApiMessage>, StatusCode> {
    let actor = state.authorize(&headers)?;
    let removed = state
        .nodes
        .write()
        .map(|mut g| g.remove(&id).is_some())
        .unwrap_or(false);
    state.db.delete_fleet_node(&id);
    if removed {
        state.db.append_audit(
            &actor,
            "control-plane",
            "system",
            "Removed remote fleet node",
            &id,
            "warn",
        );
    }
    Ok(Json(ApiMessage {
        ok: removed,
        message: if removed {
            format!("Removed remote node {id}")
        } else {
            format!("Node {id} not found")
        },
    }))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct UpdateNodeRequest {
    version: Option<String>,
}

async fn update_remote_node(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<UpdateNodeRequest>>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;

    let node = {
        let guard = state
            .nodes
            .read()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        guard.get(&id).cloned()
    };
    let Some(node) = node else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Fleet node '{id}' is not registered"),
            }),
        )
            .into_response());
    };

    let target_version = body
        .and_then(|Json(b)| b.version)
        .unwrap_or_else(|| "latest".to_string());
    let target_url = format!("{}/api/v1/agent/self-update", node.endpoint);
    let mut upstream = state
        .client
        .post(&target_url)
        .timeout(Duration::from_secs(300))
        .json(&serde_json::json!({ "version": target_version }));

    if let Some(token) = &node.bearer_token {
        upstream = upstream.bearer_auth(token);
    }

    match upstream.send().await {
        Ok(resp) => {
            let status_u16 = resp.status().as_u16();
            let bytes = resp.bytes().await.unwrap_or_default();
            if status_u16 == 404 {
                return Ok((
                    StatusCode::NOT_IMPLEMENTED,
                    Json(ApiMessage {
                        ok: false,
                        message: format!(
                            "Agent '{}' is running an older version without 1-click self-update. Run the 1-line install.sh --agent command once on that VPS to enable remote updates.",
                            node.name
                        ),
                    }),
                )
                    .into_response());
            }
            let ok = status_u16 < 400;
            state.db.append_audit(
                &actor,
                "control-plane",
                "fleet",
                if ok {
                    "Triggered remote agent self-update"
                } else {
                    "Remote agent self-update failed"
                },
                &format!("{} ({})", node.name, target_version),
                if ok { "ok" } else { "error" },
            );
            let status = StatusCode::from_u16(status_u16).unwrap_or(StatusCode::BAD_GATEWAY);
            let mut out = (status, bytes).into_response();
            out.headers_mut().insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/json"),
            );
            Ok(out)
        }
        Err(e) => Ok((
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Could not reach agent '{}': {e}", node.name),
            }),
        )
            .into_response()),
    }
}

async fn proxy_to_node(
    State(state): State<FleetState>,
    headers: HeaderMap,
    method: Method,
    uri: Uri,
    Path((id, rest)): Path<(String, String)>,
    body: Bytes,
) -> Result<Response, StatusCode> {
    state.authorize(&headers)?;

    let node = {
        let guard = state
            .nodes
            .read()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        guard.get(&id).cloned()
    };
    let Some(node) = node else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Fleet node '{id}' is not registered"),
            }),
        )
            .into_response());
    };

    let clean_rest = rest.trim_start_matches('/');
    let mut target_url = format!("{}/api/v1/{clean_rest}", node.endpoint);
    if let Some(query) = uri.query() {
        target_url.push('?');
        target_url.push_str(query);
    }

    let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes())
        .unwrap_or(reqwest::Method::GET);
    let mut upstream = state.client.request(req_method, &target_url);

    if let Some(token) = &node.bearer_token {
        upstream = upstream.bearer_auth(token);
    }
    if let Some(ct) = headers.get(header::CONTENT_TYPE) {
        if let Ok(ct_str) = ct.to_str() {
            upstream = upstream.header(reqwest::header::CONTENT_TYPE, ct_str);
        }
    }
    if !body.is_empty() {
        upstream = upstream.body(body);
    }

    match upstream.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let content_type = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/json")
                .to_string();
            let bytes = resp.bytes().await.unwrap_or_default();
            let mut out = (status, bytes).into_response();
            if let Ok(val) = header::HeaderValue::from_str(&content_type) {
                out.headers_mut().insert(header::CONTENT_TYPE, val);
            }
            Ok(out)
        }
        Err(err) => Ok((
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Failed to reach remote vpanel-agent ({id}): {err}"),
            }),
        )
            .into_response()),
    }
}

#[derive(Debug, Deserialize)]
struct AuditQuery {
    limit: Option<usize>,
}

async fn list_audit(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Query(q): Query<AuditQuery>,
) -> Result<Json<Vec<AuditLogEntry>>, StatusCode> {
    state.authorize(&headers)?;
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    Ok(Json(state.db.list_audit_logs(limit)))
}

async fn append_audit(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Json(req): Json<AppendAuditRequest>,
) -> Result<Json<AuditLogEntry>, StatusCode> {
    let actor = state.authorize(&headers)?;
    let entry = state.db.append_audit(
        &actor,
        "control-plane",
        &req.category,
        &req.action,
        &req.target,
        req.status.as_deref().unwrap_or("ok"),
    );
    Ok(Json(entry))
}

// ---------- Fleet Internal CA & 1-Click mTLS Auto-Enrollment ----------

async fn fleet_ca_info_handler(
    State(state): State<FleetState>,
    headers: HeaderMap,
) -> Result<Json<FleetCaInfo>, StatusCode> {
    state.authorize(&headers)?;
    Ok(Json(state.ca.info()))
}

async fn create_join_token_handler(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Json(req): Json<CreateJoinTokenRequest>,
) -> Result<Response, StatusCode> {
    let actor = state.authorize(&headers)?;
    let label = req
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Auto-Joined Node")
        .to_string();
    let region = req
        .region
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Remote Region")
        .to_string();
    let control_url = req
        .control_url
        .as_deref()
        .map(str::trim)
        .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(|| {
            let host = headers
                .get(header::HOST)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("127.0.0.1:8443");
            let proto = headers
                .get("x-forwarded-proto")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("https");
            format!("{proto}://{host}")
        });
    let ttl_minutes = req.ttl_minutes.unwrap_or(15).clamp(5, 60);

    let (stored, raw_token) = state
        .ca
        .create_join_token(label.clone(), region.clone(), control_url.clone(), ttl_minutes);

    let repo = std::env::var("VPANEL_GITHUB_REPO")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "supardi-net/vpanel".to_string());
    let install_command = format!(
        "curl -fsSL https://raw.githubusercontent.com/{repo}/main/scripts/install.sh | sudo sh -s -- --agent --region \"{region}\" --join \"{control_url}\" --join-token \"{raw_token}\""
    );

    state.db.append_audit(
        &actor,
        "control-plane",
        "security",
        &format!("Issued {ttl_minutes}m single-use mTLS join token for '{label}'"),
        &stored.id,
        "ok",
    );

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "tokenId": stored.id,
            "token": raw_token,
            "label": stored.label,
            "region": stored.region,
            "controlUrl": stored.control_url,
            "ttlMinutes": ttl_minutes,
            "expiresAt": stored.expires_at.to_rfc3339(),
            "installCommand": install_command,
        })),
    )
        .into_response())
}

async fn revoke_join_token_handler(
    State(state): State<FleetState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ApiMessage>, StatusCode> {
    let actor = state.authorize(&headers)?;
    let removed = state.ca.revoke_join_token(&id);
    if removed {
        state.db.append_audit(
            &actor,
            "control-plane",
            "security",
            "Revoked unused fleet join token",
            &id,
            "warn",
        );
    }
    Ok(Json(ApiMessage {
        ok: removed,
        message: if removed {
            format!("Revoked join token {id}")
        } else {
            format!("Join token {id} not found")
        },
    }))
}

/// Public machine endpoint (`POST /api/v1/fleet/enroll`) authenticated solely by a short-lived
/// single-use join token (`vpj_...`). Signs a dedicated ECDSA P-256 mTLS agent certificate with
/// the Internal Fleet CA and auto-registers the joining node in SQLite `fleet_nodes`.
async fn enroll_agent_handler(
    State(state): State<FleetState>,
    Json(req): Json<EnrollAgentRequest>,
) -> Response {
    let hostname = req.hostname.trim().to_string();
    if hostname.is_empty() || hostname.len() > 128 {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Valid agent hostname is required".to_string(),
            }),
        )
            .into_response();
    }

    let consumed = match state.ca.consume_join_token(&req.join_token, &hostname) {
        Ok(tok) => tok,
        Err(message) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(ApiMessage { ok: false, message }),
            )
                .into_response();
        }
    };

    let node_name = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            if consumed.label == "Auto-Joined Node" {
                hostname.clone()
            } else {
                consumed.label.clone()
            }
        });
    let region = req
        .region
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| consumed.region.clone());

    let slug: String = hostname
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let node_id = format!("node-{}", slug.trim_matches('-'));

    let port = req.port.unwrap_or(9443);
    let host_or_ip = req
        .ip
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&hostname);
    let endpoint = req
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(|| format!("https://{host_or_ip}:{port}"));

    let cert_bundle = match state
        .ca
        .issue_agent_certificate(&node_id, &hostname, req.ip.as_deref())
    {
        Ok(b) => b,
        Err(message) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Failed signing mTLS agent certificate: {message}"),
                }),
            )
                .into_response();
        }
    };

    let mut tok_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut tok_bytes);
    let agent_bearer_token = hex::encode(tok_bytes);

    let node = PersistedFleetNode {
        id: node_id.clone(),
        name: node_name.clone(),
        endpoint: endpoint.clone(),
        bearer_token: Some(agent_bearer_token.clone()),
        region: region.clone(),
        connection_mode: "mtls-agent".to_string(),
        status: "online".to_string(),
        hostname: Some(hostname.clone()),
        version: Some(env!("CARGO_PKG_VERSION").to_string()),
        last_checked: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
    };

    let _ = state.db.upsert_fleet_node(&node);
    if let Ok(mut guard) = state.nodes.write() {
        guard.insert(node_id.clone(), node);
    }

    state.db.append_audit(
        "fleet-enroll",
        &hostname,
        "security",
        &format!("Auto-enrolled mTLS agent '{node_name}' ({endpoint})"),
        &node_id,
        "ok",
    );

    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "nodeId": node_id,
            "nodeName": node_name,
            "region": region,
            "endpoint": endpoint,
            "bearerToken": agent_bearer_token,
            "caCertPem": cert_bundle.ca_cert_pem,
            "agentCertPem": cert_bundle.agent_cert_pem,
            "agentKeyPem": cert_bundle.agent_key_pem,
            "certFingerprint": cert_bundle.fingerprint_sha256,
            "expiresAt": cert_bundle.expires_at,
            "message": format!("Enrolled node '{node_name}' with signed mTLS certificate")
        })),
    )
        .into_response()
}
