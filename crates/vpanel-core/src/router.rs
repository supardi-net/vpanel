use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use tracing::debug;

use crate::{
    metrics::MetricsCollector,
    types::{HealthResponse, LiveMetrics, SystemSummary},
};

#[derive(Clone)]
pub struct CoreApiState {
    pub collector: MetricsCollector,
    pub server_name: String,
    pub role: String,
    pub version: String,
    pub ui_embedded: bool,
    pub bearer_token: Option<String>,
}

impl CoreApiState {
    fn authorize(&self, headers: &HeaderMap) -> Result<(), StatusCode> {
        let Some(expected) = &self.bearer_token else {
            return Ok(());
        };
        let auth = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let provided = auth.strip_prefix("Bearer ").unwrap_or("");
        if provided == expected {
            Ok(())
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    }
}

pub fn build_core_api_router(state: CoreApiState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health_handler))
        .route("/api/v1/system/summary", get(summary_handler))
        .route("/api/v1/system/metrics", get(metrics_handler))
        .route("/ws/v1/system/metrics", get(metrics_ws_handler))
        .with_state(state)
}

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
    // Send initial snapshot immediately upon connect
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
