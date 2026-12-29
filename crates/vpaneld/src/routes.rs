use axum::{routing::get, Json, Router};
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};
use vpanel_core::{build_core_api_router, CoreApiState, HealthResponse, MetricsCollector};

use crate::embed::{admin_spa_fallback, customer_portal_fallback, ui_is_compiled};

pub fn build_admin_router(collector: MetricsCollector, headless: bool) -> Router {
    let ui_active = ui_is_compiled() && !headless;
    let state = CoreApiState {
        collector,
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

    let mut router = build_core_api_router(state);
    if ui_active {
        router = router.fallback(admin_spa_fallback);
    }

    router
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

pub fn build_customer_portal_router(collector: MetricsCollector) -> Router {
    let summary = collector.summary();
    let version = env!("CARGO_PKG_VERSION").to_string();
    let ui_embedded = ui_is_compiled();
    let hostname = summary.hostname;

    Router::new()
        .route(
            "/api/v1/health",
            get(move || {
                let version = version.clone();
                let hostname = hostname.clone();
                let collector = collector.clone();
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
        .fallback(customer_portal_fallback)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::{Request, StatusCode}};
    use tower::ServiceExt;

    #[tokio::test]
    async fn admin_router_serves_health_summary_and_metrics() {
        let collector = MetricsCollector::new("Test", "0.2.0-test");
        let app = build_admin_router(collector, false);

        let health_res = app
            .clone()
            .oneshot(Request::builder().uri("/api/v1/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(health_res.status(), StatusCode::OK);

        let summary_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/summary")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(summary_res.status(), StatusCode::OK);

        let metrics_res = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/metrics")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(metrics_res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn customer_portal_isolates_admin_apis_and_redirects_root() {
        let collector = MetricsCollector::new("Test", "0.2.0-test");
        let app = build_customer_portal_router(collector);

        // Root redirects to /portal/login
        let root_res = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(root_res.status(), StatusCode::TEMPORARY_REDIRECT);

        // Admin APIs must NOT be exposed on the Customer Portal listener!
        let admin_api_res = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/system/summary")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(admin_api_res.status(), StatusCode::NOT_FOUND);
    }
}
