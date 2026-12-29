use std::net::SocketAddr;
use std::path::PathBuf;

fn default_files_root() -> PathBuf {
    if let Ok(val) = std::env::var("VPANEL_FILES_ROOT") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home);
        }
    }
    PathBuf::from("/")
}

fn default_plugins_dir() -> PathBuf {
    if let Ok(val) = std::env::var("VPANEL_PLUGINS_DIR") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".local/share/vpanel/plugins");
        }
    }
    PathBuf::from("/var/lib/vpanel/plugins")
}

fn default_data_dir() -> PathBuf {
    if let Ok(val) = std::env::var("VPANEL_DATA_DIR") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".local/share/vpanel");
        }
    }
    PathBuf::from("/var/lib/vpanel")
}

#[derive(Debug, Clone)]
pub struct ControlPlaneConfig {
    pub admin_addr: SocketAddr,
    pub portal_addr: Option<SocketAddr>,
    pub headless: bool,
    pub region: String,
    pub metrics_interval_secs: u64,
    pub files_root: PathBuf,
    pub plugins_dir: PathBuf,
    pub data_dir: PathBuf,
    pub admin_username: String,
    pub admin_password: String,
    pub totp_secret: Option<String>,
    pub require_auth: bool,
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

        let admin_username = std::env::var("VPANEL_ADMIN_USER")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "supardi".to_string());

        let admin_password = std::env::var("VPANEL_ADMIN_PASSWORD")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "vpanel-admin".to_string());

        let totp_secret = std::env::var("VPANEL_TOTP_SECRET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let require_auth = matches!(
            std::env::var("VPANEL_REQUIRE_AUTH").ok().as_deref(),
            Some("1" | "true" | "TRUE")
        );

        Self {
            admin_addr,
            portal_addr,
            headless: headless_env || headless_arg,
            region,
            metrics_interval_secs,
            files_root: default_files_root(),
            plugins_dir: default_plugins_dir(),
            data_dir: default_data_dir(),
            admin_username,
            admin_password,
            totp_secret,
            require_auth,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub bind_addr: SocketAddr,
    pub auth_token: Option<String>,
    pub region: String,
    pub metrics_interval_secs: u64,
    pub files_root: PathBuf,
    pub plugins_dir: PathBuf,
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

        let region =
            std::env::var("VPANEL_REGION").unwrap_or_else(|_| "Target VPS Node".to_string());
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
            files_root: default_files_root(),
            plugins_dir: default_plugins_dir(),
        }
    }
}
