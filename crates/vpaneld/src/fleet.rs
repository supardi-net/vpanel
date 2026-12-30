use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, delete, get},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use vpanel_core::{ApiMessage, AuthManager, HealthResponse};

use crate::db::{AuditLogEntry, ControlPlaneDb, PersistedFleetNode};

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
}

impl FleetState {
    pub fn new(auth: AuthManager, db: ControlPlaneDb) -> Self {
        let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(10));
        // Optional custom CA certificate for verifying self-signed/internal mTLS vpanel-agent nodes
        if let Ok(ca_path) = std::env::var("VPANEL_FLEET_CA_CERT") {
            let trimmed = ca_path.trim();
            if !trimmed.is_empty() {
                if let Ok(pem) = std::fs::read(trimmed) {
                    if let Ok(cert) = reqwest::Certificate::from_pem(&pem) {
                        builder = builder.add_root_certificate(cert);
                    }
                }
            }
        }
        // Optional client certificate + private key PEM bundle for mutual TLS (mTLS) to vpanel-agent
        if let Ok(id_path) = std::env::var("VPANEL_FLEET_CLIENT_IDENTITY") {
            let trimmed = id_path.trim();
            if !trimmed.is_empty() {
                if let Ok(pem) = std::fs::read(trimmed) {
                    if let Ok(identity) = reqwest::Identity::from_pem(&pem) {
                        builder = builder.identity(identity);
                    }
                }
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
        .route("/api/v1/fleet/nodes/{id}/proxy/{*rest}", any(proxy_to_node))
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
