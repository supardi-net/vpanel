use serde::{Deserialize, Serialize};

/// Matches `SystemSummary` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSummary {
    pub hostname: String,
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub ipv4: String,
    pub ipv6: String,
    pub region: String,
    pub uptime_seconds: u64,
    pub core_version: String,
    pub core_binary_mb: f64,
    pub core_memory_mb: f64,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub total_memory_gb: f64,
    pub total_disk_gb: f64,
    pub used_disk_gb: f64,
}

/// Matches `MetricSample` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricSample {
    pub time: String,
    pub cpu: u8,
    pub ram: u8,
    pub net_in_mbps: f64,
    pub net_out_mbps: f64,
}

/// Matches `LiveMetrics` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMetrics {
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f64,
    pub disk_percent: f64,
    pub disk_used_gb: f64,
    pub net_in_mbps: f64,
    pub net_out_mbps: f64,
    pub load_avg: [f64; 3],
    pub history: Vec<MetricSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
    pub server: String,
    pub role: String,
    pub version: String,
    pub ui_embedded: bool,
    pub hostname: String,
    pub uptime_seconds: u64,
}

/// Matches `SystemService` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemService {
    pub name: String,
    pub description: String,
    pub status: String,
    pub enabled_at_boot: bool,
    pub memory_mb: f64,
    pub cpu_percent: f64,
    pub pid: Option<u32>,
    pub uptime: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub managed_by_plugin: Option<String>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceActionResponse {
    pub unit: String,
    pub action: String,
    pub ok: bool,
    pub message: String,
}

/// Matches `FileEntry` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub parent: String,
    #[serde(rename = "type")]
    pub entry_type: String,
    pub size_bytes: u64,
    pub permissions: String,
    pub owner: String,
    pub modified_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileListResponse {
    pub root: String,
    pub path: String,
    pub entries: Vec<FileEntry>,
}

/// Matches `FirewallRule` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallRule {
    pub id: String,
    pub port: String,
    pub protocol: String,
    pub direction: String,
    pub action: String,
    pub source: String,
    pub comment: String,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub managed_by_plugin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallStatusResponse {
    pub backend: String,
    pub active: bool,
    pub default_inbound: String,
    pub rules: Vec<FirewallRule>,
}

/// Matches `CronJob` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJob {
    pub id: String,
    pub name: String,
    pub schedule: String,
    pub human_schedule: String,
    pub command: String,
    pub user: String,
    pub enabled: bool,
    pub last_run: String,
    pub last_status: String,
    pub next_run: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSessionInfo {
    pub id: String,
    pub username: String,
    pub role: String,
    pub created_at: String,
    pub last_active: String,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthMeResponse {
    pub authenticated: bool,
    pub auth_required: bool,
    pub totp_enabled: bool,
    pub user: Option<AuthSessionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiMessage {
    pub ok: bool,
    pub message: String,
}
