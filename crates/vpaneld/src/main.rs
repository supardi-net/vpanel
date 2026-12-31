mod alerting;
mod billing;
mod db;
mod embed;
mod fleet;
mod fleet_ca;
mod ops;
mod passkey;
mod portal;
mod portal_apps;
mod portal_backups;
mod portal_parity;
mod routes;
mod timeseries;
mod updater;

use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;
use vpanel_core::{
    serve_axum_with_rustls, AuthManager, ControlPlaneConfig, MetricsCollector, PluginEngine,
    TlsServerConfigPaths,
};

use crate::db::ControlPlaneDb;
use crate::embed::ui_is_compiled;
use crate::routes::{build_admin_router, build_customer_portal_router};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = ControlPlaneConfig::from_env();
    let collector = MetricsCollector::new(cfg.region.clone(), env!("CARGO_PKG_VERSION"));
    collector.spawn_background_ticker(cfg.metrics_interval_secs);

    let auth = AuthManager::with_persistence(
        cfg.admin_username.clone(),
        &cfg.admin_password,
        cfg.totp_secret.as_deref(),
        cfg.require_auth,
        &cfg.data_dir,
    );

    let db = ControlPlaneDb::open(&cfg.data_dir)
        .unwrap_or_else(|e| panic!("failed to initialize SQLite state DB: {e}"));
    db.append_audit(
        "system",
        "localhost",
        "system",
        &format!("vpaneld v{} started", env!("CARGO_PKG_VERSION")),
        "vpaneld",
        "ok",
    );

    let plugins = PluginEngine::init(cfg.plugins_dir.clone());
    let admin_app = build_admin_router(
        collector.clone(),
        cfg.files_root.clone(),
        cfg.plugins_dir.clone(),
        plugins.clone(),
        db.clone(),
        auth,
        cfg.headless,
    );
    let admin_listener = TcpListener::bind(cfg.admin_addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind admin listener on {}: {e}", cfg.admin_addr));

    let tls_paths = TlsServerConfigPaths::from_env();
    info!(
        addr = %cfg.admin_addr,
        ui_embedded = ui_is_compiled() && !cfg.headless,
        headless = cfg.headless,
        require_auth = cfg.require_auth,
        native_tls = tls_paths.is_some(),
        totp_enabled = cfg.totp_secret.is_some(),
        files_root = %cfg.files_root.display(),
        plugins_dir = %cfg.plugins_dir.display(),
        data_dir = %cfg.data_dir.display(),
        version = env!("CARGO_PKG_VERSION"),
        "vpaneld Admin Control Plane listening"
    );

    let portal_tls = tls_paths.clone();
    let portal_handle = if !cfg.headless {
        if let Some(portal_addr) = cfg.portal_addr {
            if portal_addr != cfg.admin_addr {
                let portal_app = build_customer_portal_router(
                    collector.clone(),
                    db.clone(),
                    cfg.files_root.clone(),
                    plugins.clone(),
                );
                let portal_listener = TcpListener::bind(portal_addr).await.unwrap_or_else(|e| {
                    panic!("failed to bind customer portal listener on {portal_addr}: {e}")
                });
                info!(
                    addr = %portal_addr,
                    native_tls = portal_tls.is_some(),
                    "vpaneld Customer Hosting Portal listening (isolated from Admin APIs)"
                );
                Some(tokio::spawn(async move {
                    if let Some(tls) = portal_tls {
                        if let Err(err) = serve_axum_with_rustls(portal_listener, portal_app, &tls).await {
                            tracing::error!(error = %err, "customer portal TLS server exited with error");
                        }
                    } else if let Err(err) = axum::serve(portal_listener, portal_app).await {
                        tracing::error!(error = %err, "customer portal server exited with error");
                    }
                }))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        info!("running in --headless mode (WebUI & Customer Portal listeners disabled)");
        None
    };

    if let Some(tls) = tls_paths {
        serve_axum_with_rustls(admin_listener, admin_app, &tls)
            .await
            .expect("vpaneld native TLS server error");
    } else {
        axum::serve(admin_listener, admin_app)
            .with_graceful_shutdown(shutdown_signal())
            .await
            .expect("vpaneld admin server error");
    }

    if let Some(handle) = portal_handle {
        handle.abort();
    }
    info!("vpaneld shutdown complete");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("received Ctrl+C, shutting down vpaneld gracefully...");
}
