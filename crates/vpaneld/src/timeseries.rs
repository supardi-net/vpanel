use std::path::PathBuf;
use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tracing::debug;
use vpanel_core::{AuthManager, MetricsCollector};

use crate::db::{ControlPlaneDb, MetricsTimeSeriesPoint, TenantUsagePoint};
use crate::portal::enrich_tenant_real_disk;

pub const RETENTION_DAYS: i64 = 30;

#[derive(Clone)]
pub struct TimeSeriesEngine {
    db: ControlPlaneDb,
    collector: MetricsCollector,
    auth: AuthManager,
    files_root: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryQuery {
    range: Option<String>,
    tenant_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsHistorySummary {
    pub avg_cpu_pct: f64,
    pub peak_cpu_pct: f64,
    pub avg_ram_pct: f64,
    pub peak_ram_pct: f64,
    pub avg_disk_pct: f64,
    pub peak_disk_pct: f64,
    pub avg_net_in_mbps: f64,
    pub avg_net_out_mbps: f64,
    pub peak_net_mbps: f64,
    pub estimated_transfer_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsHistoryResponse {
    pub ok: bool,
    pub range: String,
    pub resolution_secs: i64,
    pub retention_days: i64,
    pub sample_count: usize,
    pub storage_kb: u64,
    pub summary: MetricsHistorySummary,
    pub points: Vec<MetricsTimeSeriesPoint>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TenantUsageSeriesView {
    pub tenant_id: String,
    pub username: String,
    pub primary_domain: String,
    pub package_name: String,
    pub status: String,
    pub disk_used_mb: f64,
    pub disk_quota_mb: u64,
    pub delta_disk_mb: f64,
    pub inodes_used: u64,
    pub max_inodes: u64,
    pub bandwidth_used_gb: f64,
    pub bandwidth_quota_gb: u32,
    pub points: Vec<TenantUsagePoint>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TenantUsageHistoryResponse {
    pub ok: bool,
    pub range: String,
    pub retention_days: i64,
    pub tenants: Vec<TenantUsageSeriesView>,
}

fn parse_range(raw: Option<&str>) -> (&'static str, i64, i64) {
    match raw.unwrap_or("24h").trim().to_ascii_lowercase().as_str() {
        "7d" | "7days" | "week" => ("7d", 7 * 86_400, 7_200),
        "30d" | "30days" | "month" => ("30d", 30 * 86_400, 21_600),
        _ => ("24h", 86_400, 900),
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl TimeSeriesEngine {
    pub fn new(
        db: ControlPlaneDb,
        collector: MetricsCollector,
        auth: AuthManager,
        files_root: PathBuf,
    ) -> Self {
        Self {
            db,
            collector,
            auth,
            files_root,
        }
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        if !self.auth.require_auth() {
            return Ok("admin".to_string());
        }
        let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
        if let Some(session) = self.auth.verify_cookie_header(cookie) {
            return Ok(session.username);
        }
        let bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        if let Some(raw) = bearer {
            if let Some(tok) = self.auth.verify_api_token(raw) {
                return Ok(format!("token:{}", tok.name));
            }
        }
        Err(StatusCode::UNAUTHORIZED)
    }

    /// Captures a single real host metrics point into SQLite.
    pub fn record_host_sample(&self) -> MetricsTimeSeriesPoint {
        let m = self.collector.metrics();
        let now = Utc::now();
        let point = MetricsTimeSeriesPoint {
            ts: now.timestamp(),
            label: now.format("%m-%d %H:%M").to_string(),
            cpu_pct: round1(f64::from(m.cpu_percent)),
            cpu_peak_pct: round1(f64::from(m.cpu_percent)),
            ram_pct: round1(f64::from(m.ram_percent)),
            ram_peak_pct: round1(f64::from(m.ram_percent)),
            disk_pct: round1(m.disk_percent),
            load_1m: round2(m.load_avg.first().copied().unwrap_or(0.0)),
            net_in_mbps: round2(m.net_in_mbps),
            net_out_mbps: round2(m.net_out_mbps),
            ram_used_gb: round2(m.ram_used_gb),
            disk_used_gb: round2(m.disk_used_gb),
        };
        self.db.insert_metrics_sample(&point);
        point
    }

    /// Captures real disk, inode, and bandwidth usage for every hosting tenant into SQLite.
    pub fn record_tenant_samples(&self) -> usize {
        let now = Utc::now().timestamp();
        let tenants = self.db.list_hosting_tenants();
        let mut count = 0usize;
        for mut tenant in tenants {
            enrich_tenant_real_disk(&mut tenant, &self.files_root);
            let disk_mb = round2(tenant.disk_used_gb * 1024.0);
            self.db.insert_tenant_usage_sample(
                now,
                &tenant.id,
                &tenant.username,
                disk_mb,
                tenant.inodes_used,
                round2(tenant.bandwidth_used_gb),
            );
            count += 1;
        }
        count
    }

    /// Spawns lightweight background recorder (1m host metrics, 15m tenant quota, 1h 30-day retention prune).
    pub fn spawn_background_recorder(&self) {
        let engine = self.clone();
        tokio::spawn(async move {
            // Immediate initial snapshot so dashboard never starts empty after restart
            let _ = engine.record_host_sample();
            let _ = engine.record_tenant_samples();
            let _ = engine.db.prune_old_time_series(RETENTION_DAYS);

            let mut minute_tick: u64 = 0;
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            ticker.tick().await; // skip instant tick
            loop {
                ticker.tick().await;
                minute_tick = minute_tick.wrapping_add(1);
                let _ = engine.record_host_sample();
                if minute_tick % 15 == 0 {
                    let n = engine.record_tenant_samples();
                    debug!(tenants = n, "recorded per-tenant quota time-series samples");
                }
                if minute_tick % 60 == 0 {
                    let pruned = engine.db.prune_old_time_series(RETENTION_DAYS);
                    if pruned > 0 {
                        debug!(pruned, "pruned expired SQLite time-series rows (>30d)");
                    }
                }
            }
        });
    }

    pub fn query_host_history(&self, range_raw: Option<&str>) -> MetricsHistoryResponse {
        let (range, window_secs, bucket_secs) = parse_range(range_raw);
        let since_ts = Utc::now().timestamp() - window_secs;
        let (mut points, sample_count, storage_kb) =
            self.db.query_metrics_series(since_ts, bucket_secs);

        // Ensure at least 1 current point is returned even if background recorder hasn't ticked yet
        if points.is_empty() {
            points.push(self.record_host_sample());
        }

        let n = points.len().max(1) as f64;
        let mut sum_cpu = 0.0;
        let mut peak_cpu = 0.0_f64;
        let mut sum_ram = 0.0;
        let mut peak_ram = 0.0_f64;
        let mut sum_disk = 0.0;
        let mut peak_disk = 0.0_f64;
        let mut sum_in = 0.0;
        let mut sum_out = 0.0;
        let mut peak_net = 0.0_f64;

        for p in &points {
            sum_cpu += p.cpu_pct;
            peak_cpu = peak_cpu.max(p.cpu_peak_pct);
            sum_ram += p.ram_pct;
            peak_ram = peak_ram.max(p.ram_peak_pct);
            sum_disk += p.disk_pct;
            peak_disk = peak_disk.max(p.disk_pct);
            sum_in += p.net_in_mbps;
            sum_out += p.net_out_mbps;
            peak_net = peak_net.max(p.net_in_mbps + p.net_out_mbps);
        }

        // Compute covered duration between first and last point (min 60s) to estimate GB transferred
        let covered_secs = if points.len() >= 2 {
            (points.last().unwrap().ts - points.first().unwrap().ts).max(60) as f64
        } else {
            60.0
        };
        let avg_total_mbps = (sum_in + sum_out) / n;
        // Mbps * seconds / 8 = Megabytes; / 1024 = Gigabytes
        let estimated_transfer_gb = round2((avg_total_mbps * covered_secs) / 8192.0);

        MetricsHistoryResponse {
            ok: true,
            range: range.to_string(),
            resolution_secs: if sample_count <= 120 { 60 } else { bucket_secs },
            retention_days: RETENTION_DAYS,
            sample_count: sample_count.max(points.len()),
            storage_kb,
            summary: MetricsHistorySummary {
                avg_cpu_pct: round1(sum_cpu / n),
                peak_cpu_pct: round1(peak_cpu),
                avg_ram_pct: round1(sum_ram / n),
                peak_ram_pct: round1(peak_ram),
                avg_disk_pct: round1(sum_disk / n),
                peak_disk_pct: round1(peak_disk),
                avg_net_in_mbps: round2(sum_in / n),
                avg_net_out_mbps: round2(sum_out / n),
                peak_net_mbps: round2(peak_net),
                estimated_transfer_gb,
            },
            points,
        }
    }

    pub fn query_tenant_history(
        &self,
        range_raw: Option<&str>,
        tenant_filter: Option<&str>,
    ) -> TenantUsageHistoryResponse {
        let (range, window_secs, bucket_secs) = parse_range(range_raw);
        let since_ts = Utc::now().timestamp() - window_secs;
        let packages = self.db.list_hosting_packages();
        let mut tenants = self.db.list_hosting_tenants();
        if let Some(tid) = tenant_filter.map(str::trim).filter(|s| !s.is_empty()) {
            tenants.retain(|t| t.id == tid || t.username.eq_ignore_ascii_case(tid));
        }

        let mut out = Vec::with_capacity(tenants.len());
        for mut tenant in tenants {
            enrich_tenant_real_disk(&mut tenant, &self.files_root);
            let pkg = packages.iter().find(|p| p.id == tenant.package_id);
            let disk_used_mb = round2(tenant.disk_used_gb * 1024.0);
            let mut points =
                self.db
                    .query_tenant_usage_series(&tenant.id, since_ts, bucket_secs);
            if points.is_empty() {
                let now = Utc::now();
                let pt = TenantUsagePoint {
                    ts: now.timestamp(),
                    label: now.format("%m-%d %H:%M").to_string(),
                    disk_used_mb,
                    inodes_used: tenant.inodes_used,
                    bandwidth_gb: round2(tenant.bandwidth_used_gb),
                };
                self.db.insert_tenant_usage_sample(
                    pt.ts,
                    &tenant.id,
                    &tenant.username,
                    pt.disk_used_mb,
                    pt.inodes_used,
                    pt.bandwidth_gb,
                );
                points.push(pt);
            }
            let delta_disk_mb = if points.len() >= 2 {
                round2(points.last().unwrap().disk_used_mb - points.first().unwrap().disk_used_mb)
            } else {
                0.0
            };

            out.push(TenantUsageSeriesView {
                tenant_id: tenant.id,
                username: tenant.username,
                primary_domain: tenant.primary_domain,
                package_name: pkg
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| tenant.package_id.clone()),
                status: tenant.status,
                disk_used_mb,
                disk_quota_mb: pkg.map(|p| u64::from(p.disk_quota_gb) * 1024).unwrap_or(10_240),
                delta_disk_mb,
                inodes_used: tenant.inodes_used,
                max_inodes: pkg.map(|p| p.max_inodes).unwrap_or(150_000),
                bandwidth_used_gb: round2(tenant.bandwidth_used_gb),
                bandwidth_quota_gb: pkg.map(|p| p.bandwidth_gb).unwrap_or(250),
                points,
            });
        }

        TenantUsageHistoryResponse {
            ok: true,
            range: range.to_string(),
            retention_days: RETENTION_DAYS,
            tenants: out,
        }
    }
}

pub fn build_timeseries_router(engine: TimeSeriesEngine) -> Router {
    Router::new()
        .route("/api/v1/metrics/history", get(get_metrics_history_handler))
        .route(
            "/api/v1/metrics/history/sample",
            post(trigger_metrics_sample_handler),
        )
        .route(
            "/api/v1/hosting/usage-history",
            get(get_tenant_usage_history_handler),
        )
        .with_state(engine)
}

async fn get_metrics_history_handler(
    State(engine): State<TimeSeriesEngine>,
    headers: HeaderMap,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<MetricsHistoryResponse>, StatusCode> {
    engine.authorize(&headers)?;
    Ok(Json(engine.query_host_history(q.range.as_deref())))
}

async fn trigger_metrics_sample_handler(
    State(engine): State<TimeSeriesEngine>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    engine.authorize(&headers)?;
    let point = engine.record_host_sample();
    let tenants = engine.record_tenant_samples();
    Ok(Json(serde_json::json!({
        "ok": true,
        "point": point,
        "tenantsSampled": tenants,
        "message": format!("Recorded host metrics & {} tenant quota snapshot(s) to SQLite", tenants)
    })))
}

async fn get_tenant_usage_history_handler(
    State(engine): State<TimeSeriesEngine>,
    headers: HeaderMap,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<TenantUsageHistoryResponse>, StatusCode> {
    engine.authorize(&headers)?;
    Ok(Json(
        engine.query_tenant_history(q.range.as_deref(), q.tenant_id.as_deref()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn sqlite_time_series_records_aggregates_prunes_and_serves_history() {
        let db = ControlPlaneDb::open_in_memory().unwrap();
        let collector = MetricsCollector::new("Test", "0.4.0");
        let auth = AuthManager::new("admin", "secret-pass", None, false);
        let temp_root = std::env::temp_dir().join("vpanel-ts-test");
        let engine = TimeSeriesEngine::new(db.clone(), collector, auth, temp_root);

        let now = Utc::now().timestamp();
        // Seed 3 historical points in last 24h + 1 expired point (>35 days ago)
        for (offset, cpu, ram, net_in) in [
            (-7200, 22.0, 40.0, 12.5),
            (-3600, 78.5, 65.0, 48.0),
            (-60, 31.0, 45.0, 15.0),
        ] {
            db.insert_metrics_sample(&MetricsTimeSeriesPoint {
                ts: now + offset,
                label: String::new(),
                cpu_pct: cpu,
                cpu_peak_pct: cpu,
                ram_pct: ram,
                ram_peak_pct: ram,
                disk_pct: 54.2,
                load_1m: 1.25,
                net_in_mbps: net_in,
                net_out_mbps: 6.0,
                ram_used_gb: 3.2,
                disk_used_gb: 42.0,
            });
        }
        db.insert_metrics_sample(&MetricsTimeSeriesPoint {
            ts: now - 35 * 86_400,
            label: String::new(),
            cpu_pct: 99.0,
            cpu_peak_pct: 99.0,
            ram_pct: 99.0,
            ram_peak_pct: 99.0,
            disk_pct: 99.0,
            load_1m: 9.0,
            net_in_mbps: 100.0,
            net_out_mbps: 100.0,
            ram_used_gb: 8.0,
            disk_used_gb: 80.0,
        });

        // Retention pruning removes only the 35-day-old row
        let pruned = db.prune_old_time_series(RETENTION_DAYS);
        assert_eq!(pruned, 1);

        let hist = engine.query_host_history(Some("24h"));
        assert!(hist.ok);
        assert_eq!(hist.points.len(), 3);
        assert_eq!(hist.summary.peak_cpu_pct, 78.5);
        assert!(hist.summary.estimated_transfer_gb > 0.0);

        // Tenant quota history works via HTTP router too
        let app = build_timeseries_router(engine);
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/metrics/history/sample")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let t_res = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/hosting/usage-history?range=7d")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(t_res.status(), StatusCode::OK);
    }
}
