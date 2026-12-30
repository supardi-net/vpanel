//! vPanel Official Sidecar Plugin #11: Uptime & Endpoint Monitor (`uptime-monitor`).
//!
//! Lightweight Uptime Kuma-style HTTP/HTTPS & TCP endpoint monitor running over
//! Unix Domain Socket (`--socket /path/to/uptime-monitor.sock`). Completely
//! independent of Nginx — monitors ANY external website/API or internal service!

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::net::{TcpStream, UnixListener};
use tracing::info;
use tracing_subscriber::EnvFilter;

const PLUGIN_ID: &str = "uptime-monitor";
const MAX_CHECKS_PER_MONITOR: usize = 720;
const MAX_INCIDENTS: usize = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeCheckSample {
    pub ts: i64,
    pub label: String,
    pub ok: bool,
    pub latency_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeMonitor {
    pub id: String,
    pub name: String,
    /// "http" | "tcp"
    pub kind: String,
    /// Full URL (https://...) for http, or host:port for tcp
    pub target: String,
    /// "GET" | "HEAD" (http only)
    #[serde(default = "default_method")]
    pub method: String,
    /// Expected HTTP status code (e.g. 200; 0 means any 2xx/3xx)
    #[serde(default = "default_expected_status")]
    pub expected_status: u16,
    #[serde(default)]
    pub keyword: String,
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    #[serde(default = "default_retries")]
    pub max_retries: u8,
    #[serde(default)]
    pub ignore_tls_errors: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// "up" | "down" | "pending" | "paused"
    #[serde(default = "default_pending")]
    pub status: String,
    #[serde(default)]
    pub consecutive_failures: u8,
    #[serde(default)]
    pub last_latency_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_status_code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_checked_ts: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_status_changed_at: Option<String>,
    #[serde(default = "default_uptime")]
    pub uptime_24h_pct: f64,
    #[serde(default = "default_uptime")]
    pub uptime_7d_pct: f64,
    #[serde(default = "default_uptime")]
    pub uptime_30d_pct: f64,
    #[serde(default)]
    pub avg_latency_ms: u64,
    #[serde(default)]
    pub checks: Vec<UptimeCheckSample>,
}

fn default_method() -> String {
    "GET".to_string()
}
fn default_expected_status() -> u16 {
    200
}
fn default_interval() -> u64 {
    60
}
fn default_timeout() -> u64 {
    10
}
fn default_retries() -> u8 {
    2
}
fn default_true() -> bool {
    true
}
fn default_pending() -> String {
    "pending".to_string()
}
fn default_uptime() -> f64 {
    100.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeIncident {
    pub id: String,
    pub monitor_id: String,
    pub monitor_name: String,
    pub target: String,
    /// "down" | "recovered"
    pub event: String,
    pub message: String,
    pub timestamp: String,
    pub notified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeAlertConfig {
    pub enabled: bool,
    /// "webhook" | "telegram" | "discord" | "slack"
    pub channel_type: String,
    pub notify_on_down: bool,
    pub notify_on_recovery: bool,
    #[serde(default)]
    pub has_target: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_preview: Option<String>,
}

impl Default for UptimeAlertConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            channel_type: "telegram".to_string(),
            notify_on_down: true,
            notify_on_recovery: true,
            has_target: false,
            target_preview: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UptimeStateData {
    pub monitors: Vec<UptimeMonitor>,
    pub incidents: Vec<UptimeIncident>,
    pub alert_config: UptimeAlertConfig,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UptimeSummary {
    total: usize,
    up: usize,
    down: usize,
    paused: usize,
    overall_uptime_24h: f64,
    avg_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UptimeStateResponse {
    monitors: Vec<UptimeMonitor>,
    incidents: Vec<UptimeIncident>,
    alert_config: UptimeAlertConfig,
    summary: UptimeSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiError {
    ok: bool,
    message: String,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    inner: Arc<RwLock<UptimeStateData>>,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let state_path = data_dir.join("uptime-state.json");
        let mut loaded = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<UptimeStateData>(&s).ok())
            .unwrap_or_default();

        // Sync secret target preview from 0600 file if present
        let secret_path = data_dir.join("alert-target.secret");
        if let Ok(raw) = fs::read_to_string(&secret_path) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                loaded.alert_config.has_target = true;
                loaded.alert_config.target_preview = Some(mask_secret(trimmed));
            }
        }

        Self {
            data_dir,
            inner: Arc::new(RwLock::new(loaded)),
        }
    }

    fn secret_path(&self) -> PathBuf {
        self.data_dir.join("alert-target.secret")
    }

    fn read_alert_target(&self) -> Option<String> {
        fs::read_to_string(self.secret_path())
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn save_alert_target(&self, target: &str) -> Result<String, String> {
        let p = self.secret_path();
        fs::write(&p, format!("{}\n", target.trim()))
            .map_err(|e| format!("Failed saving alert secret: {e}"))?;
        let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o600));
        Ok(mask_secret(target.trim()))
    }

    fn persist(&self) {
        if let Ok(guard) = self.inner.read() {
            if let Ok(json) = serde_json::to_vec_pretty(&*guard) {
                let tmp = self.data_dir.join("uptime-state.json.tmp");
                let dst = self.data_dir.join("uptime-state.json");
                if fs::write(&tmp, json).is_ok() {
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
    }

    fn state_response(&self) -> UptimeStateResponse {
        let data = self
            .inner
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        let total = data.monitors.len();
        let up = data.monitors.iter().filter(|m| m.status == "up").count();
        let down = data.monitors.iter().filter(|m| m.status == "down").count();
        let paused = data
            .monitors
            .iter()
            .filter(|m| !m.enabled || m.status == "paused")
            .count();
        let active: Vec<&UptimeMonitor> = data.monitors.iter().filter(|m| m.enabled).collect();
        let overall_uptime_24h = if active.is_empty() {
            100.0
        } else {
            let sum: f64 = active.iter().map(|m| m.uptime_24h_pct).sum();
            ((sum / active.len() as f64) * 100.0).round() / 100.0
        };
        let avg_latency_ms = if active.is_empty() {
            0
        } else {
            let sum: u64 = active.iter().map(|m| m.avg_latency_ms).sum();
            sum / active.len() as u64
        };
        UptimeStateResponse {
            monitors: data.monitors,
            incidents: data.incidents,
            alert_config: data.alert_config,
            summary: UptimeSummary {
                total,
                up,
                down,
                paused,
                overall_uptime_24h,
                avg_latency_ms,
            },
        }
    }
}

fn mask_secret(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 10 {
        return "********".to_string();
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}...{tail}")
}

pub fn validate_monitor_target(kind: &str, raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 || trimmed.contains('\n') || trimmed.contains('\r') {
        return Err("Target must be a non-empty URL or host:port under 512 chars");
    }
    match kind {
        "http" => {
            if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
                return Err("HTTP monitor target must start with http:// or https://");
            }
            Ok(trimmed.to_string())
        }
        "tcp" => {
            let clean = trimmed
                .trim_start_matches("tcp://")
                .trim_start_matches("http://")
                .trim_start_matches("https://");
            let Some((host, port_str)) = clean.rsplit_once(':') else {
                return Err("TCP monitor target must be in host:port format (e.g. 1.1.1.1:443)");
            };
            let port: u16 = port_str
                .parse()
                .map_err(|_| "TCP port must be a valid number between 1 and 65535")?;
            if host.trim().is_empty() || port == 0 {
                return Err("TCP host and non-zero port are required");
            }
            Ok(format!("{}:{port}", host.trim()))
        }
        _ => Err("Monitor kind must be 'http' or 'tcp'"),
    }
}

fn compute_window_uptime(checks: &[UptimeCheckSample], now_ts: i64, window_secs: i64) -> f64 {
    let cutoff = now_ts - window_secs;
    let mut total = 0usize;
    let mut ok = 0usize;
    for c in checks {
        if c.ts >= cutoff {
            total += 1;
            if c.ok {
                ok += 1;
            }
        }
    }
    if total == 0 {
        return 100.0;
    }
    ((ok as f64 / total as f64) * 10000.0).round() / 100.0
}

async fn execute_probe(monitor: &UptimeMonitor) -> UptimeCheckSample {
    let now = Utc::now();
    let ts = now.timestamp();
    let label = now.format("%H:%M").to_string();
    let timeout = Duration::from_secs(monitor.timeout_secs.clamp(2, 30));
    let started = Instant::now();

    if monitor.kind == "tcp" {
        let res = tokio::time::timeout(timeout, TcpStream::connect(&monitor.target)).await;
        let latency_ms = started.elapsed().as_millis() as u64;
        return match res {
            Ok(Ok(_stream)) => UptimeCheckSample {
                ts,
                label,
                ok: true,
                latency_ms,
                status_code: None,
                error: None,
            },
            Ok(Err(e)) => UptimeCheckSample {
                ts,
                label,
                ok: false,
                latency_ms,
                status_code: None,
                error: Some(format!("TCP connect failed: {e}")),
            },
            Err(_) => UptimeCheckSample {
                ts,
                label,
                ok: false,
                latency_ms,
                status_code: None,
                error: Some(format!("TCP timeout after {}s", monitor.timeout_secs)),
            },
        };
    }

    // HTTP / HTTPS real request via reqwest (rustls-tls)
    let client = match reqwest::Client::builder()
        .timeout(timeout)
        .danger_accept_invalid_certs(monitor.ignore_tls_errors)
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("vPanel-UptimeMonitor/1.0")
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return UptimeCheckSample {
                ts,
                label,
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                status_code: None,
                error: Some(format!("HTTP client error: {e}")),
            };
        }
    };

    let req = if monitor.method.eq_ignore_ascii_case("HEAD") {
        client.head(&monitor.target)
    } else {
        client.get(&monitor.target)
    };

    match req.send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let status_ok = if monitor.expected_status == 0 {
                (200..400).contains(&code)
            } else {
                code == monitor.expected_status
            };
            let mut kw_ok = true;
            let mut err_msg: Option<String> = None;

            if !status_ok {
                err_msg = Some(format!(
                    "Unexpected HTTP {} (expected {})",
                    code,
                    if monitor.expected_status == 0 {
                        "2xx/3xx".to_string()
                    } else {
                        monitor.expected_status.to_string()
                    }
                ));
            } else if !monitor.keyword.trim().is_empty() && !monitor.method.eq_ignore_ascii_case("HEAD") {
                match resp.text().await {
                    Ok(body) => {
                        if !body.contains(monitor.keyword.trim()) {
                            kw_ok = false;
                            err_msg = Some(format!("Response missing keyword '{}'", monitor.keyword.trim()));
                        }
                    }
                    Err(e) => {
                        kw_ok = false;
                        err_msg = Some(format!("Failed reading body: {e}"));
                    }
                }
            }

            let latency_ms = started.elapsed().as_millis() as u64;
            UptimeCheckSample {
                ts,
                label,
                ok: status_ok && kw_ok,
                latency_ms,
                status_code: Some(code),
                error: err_msg,
            }
        }
        Err(e) => UptimeCheckSample {
            ts,
            label,
            ok: false,
            latency_ms: started.elapsed().as_millis() as u64,
            status_code: None,
            error: Some(format!("HTTP error: {e}")),
        },
    }
}

async fn dispatch_uptime_alert(
    channel_type: &str,
    target: &str,
    title: &str,
    body: &str,
    is_down: bool,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    match channel_type {
        "telegram" => {
            let Some((bot_token, chat_id)) = target.split_once('|') else {
                return Err("Telegram target must be BOT_TOKEN|CHAT_ID".to_string());
            };
            let url = format!("https://api.telegram.org/bot{}/sendMessage", bot_token.trim());
            let resp = client
                .post(url)
                .json(&serde_json::json!({
                    "chat_id": chat_id.trim(),
                    "text": format!("[vPanel Uptime] {title}\n{body}")
                }))
                .send()
                .await
                .map_err(|e| format!("Telegram request failed: {e}"))?;
            if resp.status().is_success() {
                Ok("Delivered to Telegram".to_string())
            } else {
                Err(format!("Telegram HTTP {}", resp.status().as_u16()))
            }
        }
        "discord" => {
            let color = if is_down { 0xEF4444 } else { 0x10B981 };
            let resp = client
                .post(target)
                .json(&serde_json::json!({
                    "embeds": [{
                        "title": title,
                        "description": body,
                        "color": color
                    }]
                }))
                .send()
                .await
                .map_err(|e| format!("Discord webhook failed: {e}"))?;
            if resp.status().is_success() {
                Ok("Delivered to Discord".to_string())
            } else {
                Err(format!("Discord HTTP {}", resp.status().as_u16()))
            }
        }
        "slack" => {
            let resp = client
                .post(target)
                .json(&serde_json::json!({
                    "text": format!("*{title}*\n{body}")
                }))
                .send()
                .await
                .map_err(|e| format!("Slack webhook failed: {e}"))?;
            if resp.status().is_success() {
                Ok("Delivered to Slack".to_string())
            } else {
                Err(format!("Slack HTTP {}", resp.status().as_u16()))
            }
        }
        _ => {
            let resp = client
                .post(target)
                .json(&serde_json::json!({
                    "source": "vpanel-uptime-monitor",
                    "event": if is_down { "monitor.down" } else { "monitor.recovered" },
                    "title": title,
                    "message": body,
                    "timestamp": Utc::now().to_rfc3339()
                }))
                .send()
                .await
                .map_err(|e| format!("Webhook failed: {e}"))?;
            if resp.status().is_success() {
                Ok(format!("Delivered webhook (HTTP {})", resp.status().as_u16()))
            } else {
                Err(format!("Webhook HTTP {}", resp.status().as_u16()))
            }
        }
    }
}

async fn run_single_monitor_probe(state: &AppState, monitor_id: &str) -> Option<UptimeMonitor> {
    let snapshot = state
        .inner
        .read()
        .ok()
        .and_then(|g| g.monitors.iter().find(|m| m.id == monitor_id).cloned())?;

    let sample = execute_probe(&snapshot).await;
    let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

    let mut transition_alert: Option<(String, String, bool, UptimeIncident)> = None;
    let updated = {
        let mut guard = state.inner.write().ok()?;
        let alert_cfg = guard.alert_config.clone();
        let mut new_incident: Option<UptimeIncident> = None;
        let updated_mon = {
            let Some(mon) = guard.monitors.iter_mut().find(|m| m.id == monitor_id) else {
                return None;
            };

            let prev_status = mon.status.clone();
            mon.last_checked_ts = sample.ts;
            mon.last_checked_at = Some(now_str.clone());
            mon.last_latency_ms = sample.latency_ms;
            mon.last_status_code = sample.status_code;
            mon.last_error = sample.error.clone();

            mon.checks.push(sample.clone());
            if mon.checks.len() > MAX_CHECKS_PER_MONITOR {
                let drain_n = mon.checks.len() - MAX_CHECKS_PER_MONITOR;
                mon.checks.drain(0..drain_n);
            }

            if sample.ok {
                mon.consecutive_failures = 0;
                mon.status = "up".to_string();
                if prev_status == "down" {
                    mon.last_status_changed_at = Some(now_str.clone());
                    let msg = format!(
                        "{} ({}) RECOVERED — {}ms",
                        mon.name, mon.target, sample.latency_ms
                    );
                    let inc = UptimeIncident {
                        id: format!("inc-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)),
                        monitor_id: mon.id.clone(),
                        monitor_name: mon.name.clone(),
                        target: mon.target.clone(),
                        event: "recovered".to_string(),
                        message: msg.clone(),
                        timestamp: now_str.clone(),
                        notified: false,
                    };
                    if alert_cfg.enabled && alert_cfg.notify_on_recovery {
                        transition_alert = Some((
                            format!("RECOVERED: {}", mon.name),
                            msg,
                            false,
                            inc.clone(),
                        ));
                    }
                    new_incident = Some(inc);
                } else if prev_status == "pending" {
                    mon.last_status_changed_at = Some(now_str.clone());
                }
            } else {
                mon.consecutive_failures = mon.consecutive_failures.saturating_add(1);
                let threshold = mon.max_retries.max(1);
                if mon.consecutive_failures >= threshold {
                    mon.status = "down".to_string();
                    if prev_status != "down" {
                        mon.last_status_changed_at = Some(now_str.clone());
                        let reason = sample
                            .error
                            .clone()
                            .unwrap_or_else(|| "Endpoint unreachable".to_string());
                        let msg = format!("{} ({}) is DOWN: {reason}", mon.name, mon.target);
                        let inc = UptimeIncident {
                            id: format!("inc-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)),
                            monitor_id: mon.id.clone(),
                            monitor_name: mon.name.clone(),
                            target: mon.target.clone(),
                            event: "down".to_string(),
                            message: msg.clone(),
                            timestamp: now_str.clone(),
                            notified: false,
                        };
                        if alert_cfg.enabled && alert_cfg.notify_on_down {
                            transition_alert =
                                Some((format!("DOWN: {}", mon.name), msg, true, inc.clone()));
                        }
                        new_incident = Some(inc);
                    }
                }
            }

            // Recompute rolling 24h / 7d / 30d uptime & average latency
            mon.uptime_24h_pct = compute_window_uptime(&mon.checks, sample.ts, 86_400);
            mon.uptime_7d_pct = compute_window_uptime(&mon.checks, sample.ts, 7 * 86_400);
            mon.uptime_30d_pct = compute_window_uptime(&mon.checks, sample.ts, 30 * 86_400);
            let ok_lat: Vec<u64> = mon
                .checks
                .iter()
                .rev()
                .take(50)
                .filter(|c| c.ok)
                .map(|c| c.latency_ms)
                .collect();
            mon.avg_latency_ms = if ok_lat.is_empty() {
                sample.latency_ms
            } else {
                ok_lat.iter().sum::<u64>() / ok_lat.len() as u64
            };

            mon.clone()
        };

        if let Some(inc) = new_incident {
            guard.incidents.insert(0, inc);
            guard.incidents.truncate(MAX_INCIDENTS);
        }
        updated_mon
    };

    if let Some((title, body, is_down, inc)) = transition_alert {
        if let Some(target) = state.read_alert_target() {
            let channel = state
                .inner
                .read()
                .map(|g| g.alert_config.channel_type.clone())
                .unwrap_or_else(|_| "webhook".to_string());
            if dispatch_uptime_alert(&channel, &target, &title, &body, is_down)
                .await
                .is_ok()
            {
                if let Ok(mut guard) = state.inner.write() {
                    if let Some(slot) = guard.incidents.iter_mut().find(|i| i.id == inc.id) {
                        slot.notified = true;
                    }
                }
            }
        }
    }

    state.persist();
    Some(updated)
}

// ---------- Axum HTTP Handlers over Unix Domain Socket ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateMonitorRequest {
    name: String,
    kind: String,
    target: String,
    method: Option<String>,
    expected_status: Option<u16>,
    keyword: Option<String>,
    interval_secs: Option<u64>,
    timeout_secs: Option<u64>,
    max_retries: Option<u8>,
    #[serde(default)]
    ignore_tls_errors: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateMonitorRequest {
    name: Option<String>,
    target: Option<String>,
    method: Option<String>,
    expected_status: Option<u16>,
    keyword: Option<String>,
    interval_secs: Option<u64>,
    timeout_secs: Option<u64>,
    max_retries: Option<u8>,
    ignore_tls_errors: Option<bool>,
    enabled: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateAlertConfigRequest {
    enabled: Option<bool>,
    channel_type: Option<String>,
    target: Option<String>,
    notify_on_down: Option<bool>,
    notify_on_recovery: Option<bool>,
}

async fn health_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let summary = state.state_response().summary;
    Json(serde_json::json!({
        "ok": true,
        "plugin": PLUGIN_ID,
        "version": env!("CARGO_PKG_VERSION"),
        "monitors": summary.total,
        "up": summary.up,
        "down": summary.down
    }))
}

async fn state_handler(State(state): State<AppState>) -> Json<UptimeStateResponse> {
    Json(state.state_response())
}

async fn create_monitor_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateMonitorRequest>,
) -> Response {
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 80 {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "Monitor name is required (max 80 chars)".into(),
            }),
        )
            .into_response();
    }
    let kind = req.kind.trim().to_ascii_lowercase();
    let target = match validate_monitor_target(&kind, &req.target) {
        Ok(t) => t,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiError {
                    ok: false,
                    message: msg.into(),
                }),
            )
                .into_response();
        }
    };
    let method = match req.method.as_deref().unwrap_or("GET").to_ascii_uppercase().as_str() {
        "HEAD" => "HEAD".to_string(),
        _ => "GET".to_string(),
    };

    let id = format!("mon-{}", Utc::now().timestamp_millis());
    let monitor = UptimeMonitor {
        id: id.clone(),
        name,
        kind,
        target,
        method,
        expected_status: req.expected_status.unwrap_or(200),
        keyword: req.keyword.unwrap_or_default().trim().to_string(),
        interval_secs: req.interval_secs.unwrap_or(60).clamp(30, 3600),
        timeout_secs: req.timeout_secs.unwrap_or(10).clamp(2, 30),
        max_retries: req.max_retries.unwrap_or(2).clamp(1, 5),
        ignore_tls_errors: req.ignore_tls_errors,
        enabled: true,
        status: "pending".to_string(),
        consecutive_failures: 0,
        last_latency_ms: 0,
        last_status_code: None,
        last_error: None,
        last_checked_ts: 0,
        last_checked_at: None,
        last_status_changed_at: None,
        uptime_24h_pct: 100.0,
        uptime_7d_pct: 100.0,
        uptime_30d_pct: 100.0,
        avg_latency_ms: 0,
        checks: Vec::new(),
    };

    if let Ok(mut guard) = state.inner.write() {
        guard.monitors.insert(0, monitor.clone());
    }
    state.persist();

    // Run immediate initial probe so user sees real latency/status immediately!
    let probed = run_single_monitor_probe(&state, &id)
        .await
        .unwrap_or(monitor);

    (
        StatusCode::CREATED,
        Json(serde_json::json!({
            "ok": true,
            "monitor": probed,
            "state": state.state_response()
        })),
    )
        .into_response()
}

async fn update_monitor_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateMonitorRequest>,
) -> Response {
    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiError {
                    ok: false,
                    message: "State lock poisoned".into(),
                }),
            )
                .into_response();
        };
        let Some(mon) = guard.monitors.iter_mut().find(|m| m.id == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(ApiError {
                    ok: false,
                    message: format!("Monitor '{id}' not found"),
                }),
            )
                .into_response();
        };

        if let Some(name) = req.name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            mon.name = name;
        }
        if let Some(raw_target) = req.target {
            match validate_monitor_target(&mon.kind, &raw_target) {
                Ok(valid) => mon.target = valid,
                Err(msg) => {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(ApiError {
                            ok: false,
                            message: msg.into(),
                        }),
                    )
                        .into_response();
                }
            }
        }
        if let Some(m) = req.method {
            mon.method = if m.eq_ignore_ascii_case("HEAD") {
                "HEAD".to_string()
            } else {
                "GET".to_string()
            };
        }
        if let Some(code) = req.expected_status {
            mon.expected_status = code;
        }
        if let Some(kw) = req.keyword {
            mon.keyword = kw.trim().to_string();
        }
        if let Some(iv) = req.interval_secs {
            mon.interval_secs = iv.clamp(30, 3600);
        }
        if let Some(to) = req.timeout_secs {
            mon.timeout_secs = to.clamp(2, 30);
        }
        if let Some(rt) = req.max_retries {
            mon.max_retries = rt.clamp(1, 5);
        }
        if let Some(ign) = req.ignore_tls_errors {
            mon.ignore_tls_errors = ign;
        }
        if let Some(en) = req.enabled {
            mon.enabled = en;
            if !en {
                mon.status = "paused".to_string();
            } else if mon.status == "paused" {
                mon.status = "pending".to_string();
            }
        }
        mon.clone()
    };

    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "monitor": updated,
        "state": state.state_response()
    }))
    .into_response()
}

async fn delete_monitor_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let removed = state
        .inner
        .write()
        .ok()
        .map(|mut g| {
            let before = g.monitors.len();
            g.monitors.retain(|m| m.id != id);
            g.monitors.len() < before
        })
        .unwrap_or(false);
    if !removed {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Monitor '{id}' not found"),
            }),
        )
            .into_response();
    }
    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "message": "Monitor removed",
        "state": state.state_response()
    }))
    .into_response()
}

async fn check_monitor_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    match run_single_monitor_probe(&state, &id).await {
        Some(mon) => Json(serde_json::json!({
            "ok": true,
            "monitor": mon,
            "state": state.state_response()
        }))
        .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ApiError {
                ok: false,
                message: format!("Monitor '{id}' not found"),
            }),
        )
            .into_response(),
    }
}

async fn check_all_handler(State(state): State<AppState>) -> Response {
    let ids: Vec<String> = state
        .inner
        .read()
        .map(|g| {
            g.monitors
                .iter()
                .filter(|m| m.enabled)
                .map(|m| m.id.clone())
                .collect()
        })
        .unwrap_or_default();

    let mut handles = Vec::with_capacity(ids.len());
    for id in ids {
        let st = state.clone();
        handles.push(tokio::spawn(async move {
            let _ = run_single_monitor_probe(&st, &id).await;
        }));
    }
    for h in handles {
        let _ = h.await;
    }

    Json(serde_json::json!({
        "ok": true,
        "message": "Probed all active monitors",
        "state": state.state_response()
    }))
    .into_response()
}

async fn update_alerts_handler(
    State(state): State<AppState>,
    Json(req): Json<UpdateAlertConfigRequest>,
) -> Response {
    let mut next_preview: Option<String> = None;
    if let Some(ref raw_target) = req.target {
        let trimmed = raw_target.trim();
        if !trimmed.is_empty() {
            match state.save_alert_target(trimmed) {
                Ok(preview) => next_preview = Some(preview),
                Err(msg) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(ApiError { ok: false, message: msg }),
                    )
                        .into_response();
                }
            }
        }
    }

    if let Ok(mut guard) = state.inner.write() {
        if let Some(en) = req.enabled {
            guard.alert_config.enabled = en;
        }
        if let Some(ch) = req.channel_type {
            let clean = ch.trim().to_ascii_lowercase();
            if matches!(clean.as_str(), "telegram" | "discord" | "slack" | "webhook") {
                guard.alert_config.channel_type = clean;
            }
        }
        if let Some(v) = req.notify_on_down {
            guard.alert_config.notify_on_down = v;
        }
        if let Some(v) = req.notify_on_recovery {
            guard.alert_config.notify_on_recovery = v;
        }
        if let Some(prev) = next_preview {
            guard.alert_config.has_target = true;
            guard.alert_config.target_preview = Some(prev);
        }
    }
    state.persist();
    Json(serde_json::json!({
        "ok": true,
        "message": "Uptime alert settings saved",
        "state": state.state_response()
    }))
    .into_response()
}

async fn test_alerts_handler(State(state): State<AppState>) -> Response {
    let Some(target) = state.read_alert_target() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiError {
                ok: false,
                message: "No alert webhook / Telegram token configured yet".into(),
            }),
        )
            .into_response();
    };
    let channel = state
        .inner
        .read()
        .map(|g| g.alert_config.channel_type.clone())
        .unwrap_or_else(|_| "webhook".to_string());
    match dispatch_uptime_alert(
        &channel,
        &target,
        "Test Alert — vPanel Uptime Monitor",
        "Uptime & Endpoint Monitor alert delivery is configured and healthy.",
        false,
    )
    .await
    {
        Ok(msg) => Json(serde_json::json!({ "ok": true, "message": msg })).into_response(),
        Err(msg) => (StatusCode::BAD_GATEWAY, Json(ApiError { ok: false, message: msg })).into_response(),
    }
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/monitors", post(create_monitor_handler))
        .route(
            "/monitors/{id}",
            patch(update_monitor_handler).delete(delete_monitor_handler),
        )
        .route("/monitors/{id}/check", post(check_monitor_handler))
        .route("/check-all", post(check_all_handler))
        .route("/alerts", put(update_alerts_handler))
        .route("/alerts/test", post(test_alerts_handler))
        .with_state(state)
}

fn parse_arg(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next();
        }
    }
    None
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let socket_path = PathBuf::from(
        parse_arg("--socket")
            .or_else(|| std::env::var("VPANEL_PLUGIN_SOCKET").ok())
            .unwrap_or_else(|| "/tmp/vpanel-uptime-monitor.sock".to_string()),
    );
    let data_dir = PathBuf::from(
        parse_arg("--data-dir")
            .or_else(|| std::env::var("VPANEL_PLUGIN_DATA_DIR").ok())
            .unwrap_or_else(|| "/tmp/vpanel-plugin-uptime-data".to_string()),
    );

    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir);

    // Background monitor scheduler (ticks every 10s, probes monitors whose interval has elapsed)
    let bg_state = state.clone();
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(10));
        loop {
            ticker.tick().await;
            let now = Utc::now().timestamp();
            let due_ids: Vec<String> = bg_state
                .inner
                .read()
                .map(|g| {
                    g.monitors
                        .iter()
                        .filter(|m| {
                            m.enabled && (now - m.last_checked_ts >= m.interval_secs as i64)
                        })
                        .map(|m| m.id.clone())
                        .collect()
                })
                .unwrap_or_default();

            for id in due_ids {
                let st = bg_state.clone();
                tokio::spawn(async move {
                    let _ = run_single_monitor_probe(&st, &id).await;
                });
            }
        }
    });

    let listener = UnixListener::bind(&socket_path)
        .unwrap_or_else(|e| panic!("failed to bind Unix socket {}: {e}", socket_path.display()));
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));

    info!(
        socket = %socket_path.display(),
        version = env!("CARGO_PKG_VERSION"),
        "vpanel-plugin-uptime sidecar listening on Unix Domain Socket"
    );

    axum::serve(listener, build_router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-uptime server error");

    let _ = fs::remove_file(&socket_path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Method, Request};
    use std::time::{SystemTime, UNIX_EPOCH};
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;
    use tower::ServiceExt;

    #[test]
    fn validates_http_and_tcp_targets() {
        assert!(validate_monitor_target("http", "https://example.com/health").is_ok());
        assert!(validate_monitor_target("http", "example.com").is_err());
        assert_eq!(
            validate_monitor_target("tcp", "1.1.1.1:443").unwrap(),
            "1.1.1.1:443"
        );
        assert!(validate_monitor_target("tcp", "missing-port").is_err());
    }

    #[tokio::test]
    async fn probes_real_http_keyword_and_tcp_endpoints_and_persists_0600_alert_secret() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 19\r\nConnection: close\r\n\r\n{\"status\":\"healthy\"}",
                    )
                    .await;
            }
        });

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vpanel-uptime-test-{nanos}"));
        let state = AppState::new(root.clone());
        let app = build_router(state.clone());

        // 1. Create HTTP monitor pointing to ephemeral external-style endpoint with keyword check
        let create_http = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/monitors")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(
                        r#"{{"name":"External API","kind":"http","target":"http://{addr}/health","expectedStatus":200,"keyword":"healthy"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_http.status(), StatusCode::CREATED);

        // 2. Create TCP monitor pointing to same open port
        let create_tcp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/monitors")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(
                        r#"{{"name":"External TCP","kind":"tcp","target":"{addr}"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_tcp.status(), StatusCode::CREATED);

        let st = state.state_response();
        assert_eq!(st.summary.total, 2);
        assert_eq!(st.summary.up, 2);
        assert_eq!(st.summary.down, 0);

        // 3. Save alert target -> verify chmod 0600 & masked preview
        let alert_res = app
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/alerts")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"enabled":true,"channelType":"telegram","target":"123456:ABCDEF_SECRET_TOKEN|987654321"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(alert_res.status(), StatusCode::OK);
        let meta = fs::metadata(state.secret_path()).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        let after = state.state_response();
        assert!(after.alert_config.has_target);
        assert!(!after
            .alert_config
            .target_preview
            .unwrap_or_default()
            .contains("ABCDEF_SECRET"));

        let _ = fs::remove_dir_all(&root);
    }
}
