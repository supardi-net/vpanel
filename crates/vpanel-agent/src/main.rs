mod updater;

use std::path::PathBuf;

use axum::{middleware, Router};
use tokio::net::TcpListener;
use tower_http::{compression::CompressionLayer, trace::TraceLayer};
use tracing::info;
use tracing_subscriber::EnvFilter;
use vpanel_core::{
    build_core_api_router, security_headers_middleware, serve_axum_with_rustls, AgentConfig,
    CoreApiState, MetricsCollector, NodeSettingsStore, PluginEngine, SafeFs, SecurityAuditor,
    SftpAccountManager, TlsServerConfigPaths,
};

pub fn build_agent_router(
    collector: MetricsCollector,
    files_root: PathBuf,
    plugins_dir: PathBuf,
    auth_token: Option<String>,
) -> Router {
    let security = SecurityAuditor::new(&plugins_dir, false);
    let settings = NodeSettingsStore::new(&plugins_dir);
    let sftp_accounts = SftpAccountManager::new(&plugins_dir);
    let updater_router = updater::build_agent_updater_router(updater::AgentUpdaterState::new(
        auth_token.clone(),
    ));
    let state = CoreApiState {
        collector,
        safe_fs: SafeFs::new(files_root),
        plugins: PluginEngine::init(plugins_dir),
        security,
        settings,
        sftp_accounts,
        auth: None,
        server_name: "vpanel-agent".to_string(),
        role: "headless-agent".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        ui_embedded: false,
        bearer_token: auth_token,
    };

    build_core_api_router(state)
        .merge(updater_router)
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = AgentConfig::from_env();
    let collector = MetricsCollector::new(cfg.region.clone(), env!("CARGO_PKG_VERSION"));
    collector.spawn_background_ticker(cfg.metrics_interval_secs);

    let app = build_agent_router(
        collector,
        cfg.files_root.clone(),
        cfg.plugins_dir.clone(),
        cfg.auth_token.clone(),
    );
    let listener = TcpListener::bind(cfg.bind_addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind vpanel-agent on {}: {e}", cfg.bind_addr));

    let tls_paths = TlsServerConfigPaths::from_env();
    info!(
        addr = %cfg.bind_addr,
        auth_token_required = cfg.auth_token.is_some(),
        native_tls = tls_paths.is_some(),
        mtls_required = tls_paths
            .as_ref()
            .and_then(|t| t.client_ca_path.as_ref())
            .is_some(),
        files_root = %cfg.files_root.display(),
        plugins_dir = %cfg.plugins_dir.display(),
        ui_embedded = false,
        version = env!("CARGO_PKG_VERSION"),
        "vpanel-agent (headless target VPS daemon, 0 KB WebUI) listening"
    );

    if let Some(tls) = tls_paths {
        serve_axum_with_rustls(listener, app, &tls)
            .await
            .expect("vpanel-agent native TLS/mTLS server error");
    } else {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
                info!("received Ctrl+C, shutting down vpanel-agent...");
            })
            .await
            .expect("vpanel-agent server error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn agent_enforces_bearer_token_and_never_serves_webui() {
        let collector = MetricsCollector::new("Edge Node", "0.2.0-agent");
        let plugins_dir = std::env::temp_dir().join("vpanel-agent-test-plugins");
        let app = build_agent_router(
            collector,
            std::env::temp_dir(),
            plugins_dir.clone(),
            Some("super-secret-node-token".to_string()),
        );

        // Health endpoint stays readable for readiness probe
        let health = app
            .clone()
            .oneshot(Request::builder().uri("/api/v1/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);

        // Unauthenticated summary request must be rejected (401)
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/summary")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Authenticated summary & files requests succeed (200)
        let auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/summary")
                    .header(header::AUTHORIZATION, "Bearer super-secret-node-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(auth.status(), StatusCode::OK);

        let files_auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/files")
                    .header(header::AUTHORIZATION, "Bearer super-secret-node-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(files_auth.status(), StatusCode::OK);

        // Root `/` returns 404 because agent has 0 KB WebUI
        let root = app
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(root.status(), StatusCode::NOT_FOUND);

        let _ = std::fs::remove_dir_all(&plugins_dir);
    }
}
