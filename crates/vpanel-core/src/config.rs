use std::net::SocketAddr;

#[derive(Debug, Clone)]
pub struct ControlPlaneConfig {
    pub admin_addr: SocketAddr,
    pub portal_addr: Option<SocketAddr>,
    pub headless: bool,
    pub region: String,
    pub metrics_interval_secs: u64,
}

impl ControlPlaneConfig {
    pub fn from_env() -> Self {
        let admin_addr = std::env::var("VPANEL_ADMIN_ADDR")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8443)));

        let portal_disabled = matches!(
            std::env::var("VPANEL_DISABLE_PORTAL").ok().as_deref(),
            Some("1" | "true" | "TRUE")
        );

        let portal_addr = if portal_disabled {
            None
        } else {
            Some(
                std::env::var("VPANEL_PORTAL_ADDR")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 2083))),
            )
        };

        let headless_env = matches!(
            std::env::var("VPANEL_HEADLESS").ok().as_deref(),
            Some("1" | "true" | "TRUE")
        );
        let headless_arg = std::env::args().any(|a| a == "--headless");

        let region = std::env::var("VPANEL_REGION").unwrap_or_else(|_| "Local Node".to_string());
        let metrics_interval_secs = std::env::var("VPANEL_METRICS_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(|s| s.clamp(1, 30))
            .unwrap_or(2);

        Self {
            admin_addr,
            portal_addr,
            headless: headless_env || headless_arg,
            region,
            metrics_interval_secs,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub bind_addr: SocketAddr,
    pub auth_token: Option<String>,
    pub region: String,
    pub metrics_interval_secs: u64,
}

impl AgentConfig {
    pub fn from_env() -> Self {
        let bind_addr = std::env::var("VPANEL_AGENT_ADDR")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 9443)));

        let auth_token = std::env::var("VPANEL_AGENT_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let region = std::env::var("VPANEL_REGION").unwrap_or_else(|_| "Target VPS Node".to_string());
        let metrics_interval_secs = std::env::var("VPANEL_METRICS_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(|s| s.clamp(1, 30))
            .unwrap_or(2);

        Self {
            bind_addr,
            auth_token,
            region,
            metrics_interval_secs,
        }
    }
}
