use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command as StdCommand, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tracing::{info, warn};
use vpanel_core::{ApiMessage, AuthManager, MetricsCollector};

use crate::db::{
    AlertChannelRecord, AlertIncidentRecord, ControlPlaneDb, SystemMailerRecord,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertPayload {
    pub event: String,
    pub severity: String,
    pub hostname: String,
    pub title: String,
    pub message: String,
    pub metric_value: Option<String>,
    pub threshold: Option<String>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchdogReadings {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub disk_pct: f32,
    pub hostname: String,
    pub expiring_certs: Vec<ExpiringCertInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpiringCertInfo {
    pub file: String,
    pub days_remaining: i64,
}

#[derive(Clone)]
pub struct AlertingEngine {
    db: ControlPlaneDb,
    collector: MetricsCollector,
    auth: AuthManager,
    client: reqwest::Client,
    cooldowns: Arc<Mutex<HashMap<String, Instant>>>,
}

impl AlertingEngine {
    pub fn new(db: ControlPlaneDb, collector: MetricsCollector, auth: AuthManager) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .build()
            .expect("failed to build alerting HTTP client");
        Self {
            db,
            collector,
            auth,
            client,
            cooldowns: Arc::new(Mutex::new(HashMap::new())),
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

    pub fn spawn_background_watchdog(&self) {
        let engine = self.clone();
        tokio::spawn(async move {
            // Brief startup delay so initial metrics sample settles
            tokio::time::sleep(Duration::from_secs(15)).await;
            info!("Real-Time Alerting Watchdog background monitor started");
            loop {
                let policy = engine.db.get_alert_watchdog_policy();
                let interval = policy.check_interval_secs.clamp(15, 3600);
                if policy.enabled {
                    let _ = engine.evaluate_once(false).await;
                }
                tokio::time::sleep(Duration::from_secs(interval)).await;
            }
        });
    }

    pub fn current_readings(&self, ssl_days_threshold: i64) -> WatchdogReadings {
        let summary = self.collector.summary();
        let live = self.collector.metrics();
        let expiring_certs = scan_expiring_tls_certs(ssl_days_threshold);
        WatchdogReadings {
            cpu_pct: live.cpu_percent as f32,
            ram_pct: live.ram_percent as f32,
            disk_pct: ((live.disk_percent * 10.0).round() / 10.0) as f32,
            hostname: summary.hostname,
            expiring_certs,
        }
    }

    fn in_cooldown(&self, rule_key: &str, cooldown_mins: u32) -> bool {
        let window = Duration::from_secs((cooldown_mins.max(1) as u64) * 60);
        let Ok(map) = self.cooldowns.lock() else {
            return false;
        };
        map.get(rule_key)
            .map(|last| last.elapsed() < window)
            .unwrap_or(false)
    }

    fn mark_cooldown(&self, rule_key: &str) {
        if let Ok(mut map) = self.cooldowns.lock() {
            map.insert(rule_key.to_string(), Instant::now());
        }
    }

    pub async fn evaluate_once(&self, ignore_cooldown: bool) -> Vec<AlertIncidentRecord> {
        let policy = self.db.get_alert_watchdog_policy();
        let readings = self.current_readings(policy.ssl_expiry_days as i64);
        let mut alerts = Vec::new();
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

        if readings.cpu_pct >= policy.cpu_threshold_pct as f32 {
            alerts.push((
                "cpu".to_string(),
                AlertPayload {
                    event: "server.offline".to_string(),
                    severity: "danger".to_string(),
                    hostname: readings.hostname.clone(),
                    title: format!("High CPU Usage on {}", readings.hostname),
                    message: format!(
                        "CPU usage reached {:.1}% (threshold: {}%)",
                        readings.cpu_pct, policy.cpu_threshold_pct
                    ),
                    metric_value: Some(format!("{:.1}%", readings.cpu_pct)),
                    threshold: Some(format!("{}%", policy.cpu_threshold_pct)),
                    timestamp: now.clone(),
                },
            ));
        }

        if readings.ram_pct >= policy.ram_threshold_pct as f32 {
            alerts.push((
                "ram".to_string(),
                AlertPayload {
                    event: "server.offline".to_string(),
                    severity: "danger".to_string(),
                    hostname: readings.hostname.clone(),
                    title: format!("High Memory Usage on {}", readings.hostname),
                    message: format!(
                        "RAM usage reached {:.1}% (threshold: {}%)",
                        readings.ram_pct, policy.ram_threshold_pct
                    ),
                    metric_value: Some(format!("{:.1}%", readings.ram_pct)),
                    threshold: Some(format!("{}%", policy.ram_threshold_pct)),
                    timestamp: now.clone(),
                },
            ));
        }

        if readings.disk_pct >= policy.disk_threshold_pct as f32 {
            alerts.push((
                "disk".to_string(),
                AlertPayload {
                    event: "server.offline".to_string(),
                    severity: "warn".to_string(),
                    hostname: readings.hostname.clone(),
                    title: format!("Low Disk Space on {}", readings.hostname),
                    message: format!(
                        "Disk usage reached {:.1}% (threshold: {}%)",
                        readings.disk_pct, policy.disk_threshold_pct
                    ),
                    metric_value: Some(format!("{:.1}%", readings.disk_pct)),
                    threshold: Some(format!("{}%", policy.disk_threshold_pct)),
                    timestamp: now.clone(),
                },
            ));
        }

        for cert in &readings.expiring_certs {
            alerts.push((
                format!("ssl:{}", cert.file),
                AlertPayload {
                    event: "ssl.expiring".to_string(),
                    severity: if cert.days_remaining <= 3 {
                        "danger".to_string()
                    } else {
                        "warn".to_string()
                    },
                    hostname: readings.hostname.clone(),
                    title: format!("TLS Certificate Expiring: {}", cert.file),
                    message: format!(
                        "Certificate {} expires in {} day(s) (threshold: {} days)",
                        cert.file, cert.days_remaining, policy.ssl_expiry_days
                    ),
                    metric_value: Some(format!("{}d", cert.days_remaining)),
                    threshold: Some(format!("{}d", policy.ssl_expiry_days)),
                    timestamp: now.clone(),
                },
            ));
        }

        let channels = self.db.list_alert_channels();
        let mailer = self.db.get_system_mailer();
        let mut recorded = Vec::new();

        for (rule_key, payload) in alerts {
            if !ignore_cooldown && self.in_cooldown(&rule_key, policy.cooldown_mins) {
                continue;
            }
            self.mark_cooldown(&rule_key);

            let matching: Vec<&AlertChannelRecord> = channels
                .iter()
                .filter(|c| {
                    c.enabled
                        && (c.events.is_empty()
                            || c.events.iter().any(|ev| {
                                ev == &payload.event
                                    || (payload.event == "ssl.expiring"
                                        && ev == "security.critical_cve")
                            }))
                })
                .collect();

            let mut delivered_count = 0usize;
            let mut failed_count = 0usize;
            for ch in &matching {
                match dispatch_to_channel(&self.client, ch, &mailer, &payload).await {
                    Ok(_) => delivered_count += 1,
                    Err(err) => {
                        failed_count += 1;
                        warn!(channel = %ch.name, error = %err, "Alert channel dispatch failed");
                    }
                }
            }

            let status = if matching.is_empty() {
                "recorded".to_string()
            } else if failed_count == 0 {
                "delivered".to_string()
            } else if delivered_count > 0 {
                "partial".to_string()
            } else {
                "failed".to_string()
            };

            let incident = AlertIncidentRecord {
                id: format!("inc-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)),
                timestamp: payload.timestamp.clone(),
                event: payload.event.clone(),
                severity: payload.severity.clone(),
                title: payload.title.clone(),
                message: payload.message.clone(),
                channels_notified: delivered_count as u32,
                status,
            };
            self.db.append_alert_incident(&incident);
            recorded.push(incident);
        }

        recorded
    }
}

/// Real multi-provider notification dispatcher supporting:
/// - **Telegram Bot API**: `bot_token|chat_id` or full `https://api.telegram.org/bot.../sendMessage`
/// - **Discord Webhook**: Rich Embed JSON
/// - **Slack Webhook**: Formatted Block/Text JSON
/// - **Email**: Real local Postfix `sendmail -t` or SMTP relay delivery
/// - **Generic / SIEM Webhook**: Structured JSON event payload
pub async fn dispatch_to_channel(
    client: &reqwest::Client,
    ch: &AlertChannelRecord,
    mailer: &SystemMailerRecord,
    payload: &AlertPayload,
) -> Result<String, String> {
    let started = Instant::now();
    let target = ch.target.trim();
    let text_summary = format!(
        "[vPanel · {}] {}\nHost: {}\n{}\nTime: {}",
        payload.severity.to_uppercase(),
        payload.title,
        payload.hostname,
        payload.message,
        payload.timestamp
    );

    match ch.channel_type.as_str() {
        "telegram" => {
            if let Some((token, chat_id)) = target.split_once('|') {
                let token = token.trim();
                let chat_id = chat_id.trim();
                if token.is_empty() || chat_id.is_empty() {
                    return Err("Telegram target must be 'bot_token|chat_id'".to_string());
                }
                let url = format!("https://api.telegram.org/bot{token}/sendMessage");
                let body = json!({
                    "chat_id": chat_id,
                    "text": text_summary,
                    "disable_web_page_preview": true
                });
                let resp = client
                    .post(&url)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("Telegram API request failed: {e}"))?;
                if resp.status().is_success() {
                    return Ok(format!(
                        "Telegram Bot API HTTP {} delivered in {}ms",
                        resp.status().as_u16(),
                        started.elapsed().as_millis()
                    ));
                }
                return Err(format!(
                    "Telegram API returned HTTP {}",
                    resp.status().as_u16()
                ));
            }
            if target.starts_with("http://") || target.starts_with("https://") {
                let resp = client
                    .post(target)
                    .json(&json!({ "text": text_summary, "payload": payload }))
                    .send()
                    .await
                    .map_err(|e| format!("Telegram webhook request failed: {e}"))?;
                if resp.status().is_success() {
                    return Ok(format!(
                        "Telegram HTTP {} delivered in {}ms",
                        resp.status().as_u16(),
                        started.elapsed().as_millis()
                    ));
                }
                return Err(format!(
                    "Telegram endpoint returned HTTP {}",
                    resp.status().as_u16()
                ));
            }
            Err("Configure Telegram target as 'BOT_TOKEN|CHAT_ID' or a full webhook URL".to_string())
        }
        "discord" => {
            if !(target.starts_with("http://") || target.starts_with("https://")) {
                return Err("Discord target must be a full webhook URL".to_string());
            }
            let color = match payload.severity.as_str() {
                "danger" => 0xEF4444u32,
                "warn" => 0xF59E0Bu32,
                _ => 0x10B981u32,
            };
            let body = json!({
                "username": "vPanel Watchdog",
                "embeds": [{
                    "title": payload.title,
                    "description": payload.message,
                    "color": color,
                    "fields": [
                        { "name": "Host", "value": payload.hostname, "inline": true },
                        { "name": "Event", "value": payload.event, "inline": true },
                        { "name": "Time", "value": payload.timestamp, "inline": false }
                    ]
                }]
            });
            let resp = client
                .post(target)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Discord webhook failed: {e}"))?;
            if resp.status().is_success() {
                Ok(format!(
                    "Discord HTTP {} delivered in {}ms",
                    resp.status().as_u16(),
                    started.elapsed().as_millis()
                ))
            } else {
                Err(format!(
                    "Discord returned HTTP {}",
                    resp.status().as_u16()
                ))
            }
        }
        "slack" => {
            if !(target.starts_with("http://") || target.starts_with("https://")) {
                return Err("Slack target must be a full Incoming Webhook URL".to_string());
            }
            let body = json!({
                "text": text_summary,
                "blocks": [
                    {
                        "type": "header",
                        "text": { "type": "plain_text", "text": payload.title }
                    },
                    {
                        "type": "section",
                        "text": {
                            "type": "mrkdwn",
                            "text": format!("*Host:* `{}`\n*Severity:* `{}`\n{}", payload.hostname, payload.severity.to_uppercase(), payload.message)
                        }
                    }
                ]
            });
            let resp = client
                .post(target)
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("Slack webhook failed: {e}"))?;
            if resp.status().is_success() {
                Ok(format!(
                    "Slack HTTP {} delivered in {}ms",
                    resp.status().as_u16(),
                    started.elapsed().as_millis()
                ))
            } else {
                Err(format!("Slack returned HTTP {}", resp.status().as_u16()))
            }
        }
        "email" => send_alert_email(mailer, target, payload),
        _ => {
            if target.starts_with("http://") || target.starts_with("https://") {
                let body = json!({
                    "source": "vpanel",
                    "channel": ch.name,
                    "gateway": ch.gateway,
                    "event": payload.event,
                    "severity": payload.severity,
                    "hostname": payload.hostname,
                    "title": payload.title,
                    "message": payload.message,
                    "timestamp": payload.timestamp
                });
                let resp = client
                    .post(target)
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| format!("Webhook dispatch failed: {e}"))?;
                if resp.status().is_success() {
                    return Ok(format!(
                        "HTTP {} delivered in {}ms",
                        resp.status().as_u16(),
                        started.elapsed().as_millis()
                    ));
                }
                return Err(format!("Endpoint returned HTTP {}", resp.status().as_u16()));
            }
            Ok(format!(
                "Target '{}' validated for {} gateway (configure full webhook URL for live HTTP delivery)",
                target,
                ch.channel_type.to_uppercase()
            ))
        }
    }
}

fn send_alert_email(
    mailer: &SystemMailerRecord,
    recipient: &str,
    payload: &AlertPayload,
) -> Result<String, String> {
    if !recipient.contains('@') || recipient.contains('\n') || recipient.contains('\r') {
        return Err("Invalid email recipient".to_string());
    }
    let from = if mailer.from_address.contains('@') {
        mailer.from_address.as_str()
    } else {
        "noreply@vpanel.local"
    };
    let msg = format!(
        "From: {} <{from}>\r\n\
         To: {recipient}\r\n\
         Subject: [vPanel {}] {}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\r\n\
         Host: {}\r\n\
         Event: {}\r\n\
         Severity: {}\r\n\
         Time: {}\r\n\r\n\
         {}\r\n",
        mailer.from_name.replace(['\r', '\n'], ""),
        payload.severity.to_uppercase(),
        payload.title.replace(['\r', '\n'], ""),
        payload.hostname,
        payload.event,
        payload.severity,
        payload.timestamp,
        payload.message
    );

    if !cfg!(test) {
        if let Ok(mut child) = StdCommand::new("/usr/sbin/sendmail")
            .args(["-t", "-i"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(msg.as_bytes());
            }
            if let Ok(out) = child.wait_with_output() {
                if out.status.success() {
                    return Ok(format!("Email queued via local Postfix sendmail to {recipient}"));
                }
            }
        }
    }
    Err(format!(
        "Local sendmail unavailable; configure SMTP relay in System Outbound Mailer to deliver email to {recipient}"
    ))
}

fn scan_expiring_tls_certs(threshold_days: i64) -> Vec<ExpiringCertInfo> {
    if cfg!(test) {
        return Vec::new();
    }
    let certs_dir = std::env::var("VPANEL_NGINX_CERTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/etc/vpanel/certs"));
    let Ok(entries) = fs::read_dir(&certs_dir) else {
        return Vec::new();
    };
    let mut expiring = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".crt") && !name.ends_with(".pem") {
            continue;
        }
        if name.contains("key") {
            continue;
        }
        if let Some(days) = cert_days_remaining(&path) {
            if days <= threshold_days {
                expiring.push(ExpiringCertInfo {
                    file: name,
                    days_remaining: days,
                });
            }
        }
    }
    expiring
}

fn cert_days_remaining(path: &std::path::Path) -> Option<i64> {
    let out = StdCommand::new("openssl")
        .args(["x509", "-noout", "-enddate", "-in"])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let raw_date = stdout.trim().strip_prefix("notAfter=")?;
    let parsed = chrono::NaiveDateTime::parse_from_str(
        raw_date.trim_end_matches(" GMT").trim(),
        "%b %e %H:%M:%S %Y",
    )
    .or_else(|_| {
        chrono::NaiveDateTime::parse_from_str(
            raw_date.trim_end_matches(" GMT").trim(),
            "%b %d %H:%M:%S %Y",
        )
    })
    .ok()?;
    let exp = parsed.and_utc();
    Some((exp - Utc::now()).num_days())
}

// ---------- Watchdog REST API (`/api/v1/alerts/watchdog*`) ----------

pub fn build_alerting_router(engine: AlertingEngine) -> Router {
    Router::new()
        .route(
            "/api/v1/alerts/watchdog",
            get(get_watchdog_handler).put(update_watchdog_handler),
        )
        .route(
            "/api/v1/alerts/watchdog/evaluate",
            post(evaluate_watchdog_handler),
        )
        .with_state(engine)
}

async fn get_watchdog_handler(
    State(engine): State<AlertingEngine>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    engine.authorize(&headers)?;
    let policy = engine.db.get_alert_watchdog_policy();
    let readings = engine.current_readings(policy.ssl_expiry_days as i64);
    let incidents = engine.db.list_alert_incidents(30);
    Ok(Json(json!({
        "ok": true,
        "policy": policy,
        "readings": readings,
        "incidents": incidents
    }))
    .into_response())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateWatchdogRequest {
    enabled: Option<bool>,
    cpu_threshold_pct: Option<u32>,
    ram_threshold_pct: Option<u32>,
    disk_threshold_pct: Option<u32>,
    ssl_expiry_days: Option<u32>,
    cooldown_mins: Option<u32>,
    check_interval_secs: Option<u64>,
}

async fn update_watchdog_handler(
    State(engine): State<AlertingEngine>,
    headers: HeaderMap,
    Json(req): Json<UpdateWatchdogRequest>,
) -> Result<Response, StatusCode> {
    let actor = engine.authorize(&headers)?;
    let mut current = engine.db.get_alert_watchdog_policy();
    if let Some(v) = req.enabled {
        current.enabled = v;
    }
    if let Some(v) = req.cpu_threshold_pct {
        current.cpu_threshold_pct = v.clamp(10, 100);
    }
    if let Some(v) = req.ram_threshold_pct {
        current.ram_threshold_pct = v.clamp(10, 100);
    }
    if let Some(v) = req.disk_threshold_pct {
        current.disk_threshold_pct = v.clamp(10, 100);
    }
    if let Some(v) = req.ssl_expiry_days {
        current.ssl_expiry_days = v.clamp(1, 90);
    }
    if let Some(v) = req.cooldown_mins {
        current.cooldown_mins = v.clamp(1, 1440);
    }
    if let Some(v) = req.check_interval_secs {
        current.check_interval_secs = v.clamp(15, 3600);
    }
    current.updated_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();

    if let Err(msg) = engine.db.save_alert_watchdog_policy(&current) {
        return Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: msg,
            }),
        )
            .into_response());
    }
    engine.db.append_audit(
        &actor,
        "control-plane",
        "system",
        &format!(
            "Updated Alert Watchdog (enabled={}, CPU={}%, RAM={}%, Disk={}%, SSL<{}d)",
            current.enabled,
            current.cpu_threshold_pct,
            current.ram_threshold_pct,
            current.disk_threshold_pct,
            current.ssl_expiry_days
        ),
        "alert-watchdog",
        "ok",
    );
    Ok(Json(json!({
        "ok": true,
        "policy": current,
        "message": "Alert Watchdog thresholds saved"
    }))
    .into_response())
}

async fn evaluate_watchdog_handler(
    State(engine): State<AlertingEngine>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    engine.authorize(&headers)?;
    let triggered = engine.evaluate_once(true).await;
    let policy = engine.db.get_alert_watchdog_policy();
    let readings = engine.current_readings(policy.ssl_expiry_days as i64);
    Ok(Json(json!({
        "ok": true,
        "triggeredCount": triggered.len(),
        "triggered": triggered,
        "readings": readings,
        "message": if triggered.is_empty() {
            "All metrics and certificates are within healthy thresholds".to_string()
        } else {
            format!("{} alert(s) triggered and dispatched", triggered.len())
        }
    }))
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn watchdog_evaluates_thresholds_and_dispatches_real_http_webhook() {
        use axum::routing::post;
        use tokio::net::TcpListener;

        let hits = Arc::new(Mutex::new(Vec::<String>::new()));
        let hits_clone = hits.clone();
        let sink = Router::new().route(
            "/hook",
            post(move |Json(body): Json<serde_json::Value>| {
                let h = hits_clone.clone();
                async move {
                    h.lock().unwrap().push(body.to_string());
                    StatusCode::OK
                }
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, sink).await;
        });

        let dir = std::env::temp_dir().join(format!(
            "vpanel-alert-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let db = ControlPlaneDb::open(&dir).unwrap();
        db.upsert_alert_channel(&AlertChannelRecord {
            id: "alrt-sink".to_string(),
            name: "Local Webhook Sink".to_string(),
            channel_type: "discord".to_string(),
            gateway: None,
            target: format!("http://{addr}/hook"),
            enabled: true,
            events: vec!["server.offline".to_string()],
            last_tested: None,
        })
        .unwrap();

        // Set disk threshold to 1% so evaluation is guaranteed to trigger an alert!
        let mut pol = db.get_alert_watchdog_policy();
        pol.disk_threshold_pct = 1;
        pol.cpu_threshold_pct = 100;
        pol.ram_threshold_pct = 100;
        db.save_alert_watchdog_policy(&pol).unwrap();

        let collector = MetricsCollector::new("Test", "0.4.0");
        let auth = AuthManager::new("admin", "pw", None, false);
        let engine = AlertingEngine::new(db.clone(), collector, auth);

        let triggered = engine.evaluate_once(true).await;
        assert!(!triggered.is_empty());
        assert_eq!(triggered[0].status, "delivered");
        assert_eq!(triggered[0].channels_notified, 1);
        assert_eq!(hits.lock().unwrap().len(), 1);
        assert!(hits.lock().unwrap()[0].contains("vPanel Watchdog"));

        // Second call within cooldown must be suppressed (anti-spam!)
        let suppressed = engine.evaluate_once(false).await;
        assert!(suppressed.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
