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
