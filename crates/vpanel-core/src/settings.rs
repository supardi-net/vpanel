use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use sysinfo::System;

/// Persisted per-node host & panel settings (`settings.json`, `0600`).
/// Matches `PanelSettings` in `web/src/lib/api/types.ts`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersistedNodeSettings {
    pub hostname: String,
    pub timezone: String,
    pub panel_port: u16,
    pub customer_portal_port: u16,
    pub registry_url: String,
    pub registry_channel: String,
    pub auto_verify_signatures: bool,
    pub auto_clean_plugin_cache: bool,
    pub firewall_enabled: bool,
    pub default_inbound_policy: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNodeSettingsRequest {
    pub hostname: Option<String>,
    pub timezone: Option<String>,
    pub panel_port: Option<u16>,
    pub customer_portal_port: Option<u16>,
    pub registry_url: Option<String>,
    pub registry_channel: Option<String>,
    pub auto_verify_signatures: Option<bool>,
    pub auto_clean_plugin_cache: Option<bool>,
    pub firewall_enabled: Option<bool>,
    pub default_inbound_policy: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNodeSettingsResponse {
    pub ok: bool,
    pub settings: PersistedNodeSettings,
    pub applied_host_actions: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct NodeSettingsStore {
    path: PathBuf,
}

impl NodeSettingsStore {
    pub fn new(base_dir: &Path) -> Self {
        let _ = fs::create_dir_all(base_dir);
        Self {
            path: base_dir.join("settings.json"),
        }
    }

    pub fn load(&self) -> PersistedNodeSettings {
        if let Ok(raw) = fs::read_to_string(&self.path) {
            if let Ok(mut saved) = serde_json::from_str::<PersistedNodeSettings>(&raw) {
                if saved.registry_url == "https://registry.vpanel.dev/v1/index.json" {
                    saved.registry_url =
                        crate::plugins::DEFAULT_REMOTE_REGISTRY_URL.to_string();
                }
                return saved;
            }
        }
        default_node_settings()
    }

    pub fn update(
        &self,
        req: UpdateNodeSettingsRequest,
    ) -> Result<UpdateNodeSettingsResponse, String> {
        let prev = self.load();
        let mut next = prev.clone();
        let mut applied_host_actions = Vec::new();

        if let Some(raw_host) = req.hostname {
            let host = raw_host.trim().to_string();
            validate_hostname(&host)?;
            next.hostname = host;
        }

        if let Some(raw_tz) = req.timezone {
            let tz = raw_tz.trim().to_string();
            validate_timezone(&tz)?;
            next.timezone = tz;
        }

        if let Some(p) = req.panel_port {
            if p == 0 {
                return Err("Panel port must be between 1 and 65535".to_string());
            }
            next.panel_port = p;
        }

        if let Some(cp) = req.customer_portal_port {
            if cp == 0 {
                return Err("Customer Portal port must be between 1 and 65535".to_string());
            }
            next.customer_portal_port = cp;
        }

        if next.panel_port == next.customer_portal_port {
            return Err(
                "Admin panel port and Customer Portal port must be different for network isolation"
                    .to_string(),
            );
        }

        if let Some(raw_url) = req.registry_url {
            let url = raw_url.trim().to_string();
            if !url.is_empty() && !url.starts_with("https://") && !url.starts_with("http://") {
                return Err("Plugin registry URL must start with https:// or http://".to_string());
            }
            next.registry_url = url;
        }

        if let Some(ch) = req.registry_channel {
            let ch = ch.trim().to_lowercase();
            if ch != "stable" && ch != "beta" {
                return Err("Registry channel must be 'stable' or 'beta'".to_string());
            }
            next.registry_channel = ch;
        }

        if let Some(v) = req.auto_verify_signatures {
            next.auto_verify_signatures = v;
        }
        if let Some(v) = req.auto_clean_plugin_cache {
            next.auto_clean_plugin_cache = v;
        }
        if let Some(v) = req.firewall_enabled {
            next.firewall_enabled = v;
        }

        if let Some(pol) = req.default_inbound_policy {
            let pol = pol.trim().to_lowercase();
            if pol != "deny" && pol != "allow" {
                return Err("Default inbound policy must be 'deny' or 'allow'".to_string());
            }
            next.default_inbound_policy = pol;
        }

        // Best-effort host OS application (gracefully skipped in unprivileged/container setups)
        if next.timezone != prev.timezone {
            if try_apply_timezone(&next.timezone) {
                applied_host_actions.push(format!("OS timezone -> {}", next.timezone));
            }
        }
        if next.hostname != prev.hostname {
            if try_apply_hostname(&next.hostname) {
                applied_host_actions.push(format!("OS hostname -> {}", next.hostname));
            }
        }

        self.persist(&next)?;

        let mut notes = vec!["Saved to settings.json (chmod 600)".to_string()];
        if !applied_host_actions.is_empty() {
            notes.push(format!("Applied: {}", applied_host_actions.join(", ")));
        }
        if next.panel_port != prev.panel_port
            || next.customer_portal_port != prev.customer_portal_port
        {
            notes.push(
                "Port changes take effect on next daemon restart (update bind config if managed by systemd)".to_string(),
            );
        }

        Ok(UpdateNodeSettingsResponse {
            ok: true,
            settings: next,
            applied_host_actions,
            message: notes.join(" · "),
        })
    }

    fn persist(&self, settings: &PersistedNodeSettings) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create settings dir: {e}"))?;
        }
        let body = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        fs::write(&self.path, body).map_err(|e| format!("Failed to write settings.json: {e}"))?;
        #[cfg(unix)]
        {
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

fn default_node_settings() -> PersistedNodeSettings {
    let hostname = System::host_name().unwrap_or_else(|| "vpanel-node".to_string());
    let timezone = probe_host_timezone();
    let panel_port = std::env::var("VPANEL_BIND")
        .ok()
        .and_then(|s| s.rsplit(':').next()?.parse::<u16>().ok())
        .unwrap_or(8443);
    let customer_portal_port = std::env::var("VPANEL_PORTAL_BIND")
        .ok()
        .and_then(|s| s.rsplit(':').next()?.parse::<u16>().ok())
        .unwrap_or(2083);

    PersistedNodeSettings {
        hostname,
        timezone,
        panel_port,
        customer_portal_port,
        registry_url: crate::plugins::DEFAULT_REMOTE_REGISTRY_URL.to_string(),
        registry_channel: "stable".to_string(),
        auto_verify_signatures: true,
        auto_clean_plugin_cache: true,
        firewall_enabled: true,
        default_inbound_policy: "deny".to_string(),
    }
}

fn probe_host_timezone() -> String {
    if let Ok(tz) = std::env::var("TZ") {
        let trimmed = tz.trim();
        if !trimmed.is_empty() && validate_timezone(trimmed).is_ok() {
            return trimmed.to_string();
        }
    }
    if let Ok(raw) = fs::read_to_string("/etc/timezone") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && validate_timezone(trimmed).is_ok() {
            return trimmed.to_string();
        }
    }
    if let Ok(link) = fs::read_link("/etc/localtime") {
        let s = link.to_string_lossy();
        if let Some((_, tz)) = s.split_once("zoneinfo/") {
            if validate_timezone(tz).is_ok() {
                return tz.to_string();
            }
        }
    }
    "UTC".to_string()
}

pub fn validate_hostname(host: &str) -> Result<(), String> {
    if host.is_empty() || host.len() > 253 {
        return Err("Hostname must be between 1 and 253 characters".to_string());
    }
    if host.starts_with('-') || host.ends_with('-') || host.starts_with('.') || host.ends_with('.')
    {
        return Err("Hostname cannot start or end with '-' or '.'".to_string());
    }
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return Err("Hostname may only contain ASCII letters, digits, hyphens, and dots".to_string());
    }
    Ok(())
}

pub fn validate_timezone(tz: &str) -> Result<(), String> {
    if tz.is_empty() || tz.len() > 64 || tz.contains("..") || tz.starts_with('/') {
        return Err("Invalid timezone identifier".to_string());
    }
    if !tz
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+' | '.'))
    {
        return Err("Timezone contains disallowed characters".to_string());
    }
    Ok(())
}

fn is_running_as_root() -> bool {
    #[cfg(unix)]
    {
        if let Ok(status) = fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("Uid:") {
                    if let Some(euid) = rest.split_whitespace().nth(1) {
                        return euid == "0";
                    }
                }
            }
        }
        false
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn try_apply_timezone(tz: &str) -> bool {
    if cfg!(test) || !is_running_as_root() {
        return false;
    }
    let zone_file = Path::new("/usr/share/zoneinfo").join(tz);
    if !zone_file.exists() {
        return false;
    }
    if let Ok(out) = Command::new("timedatectl")
        .args(["--no-ask-password", "set-timezone", tz])
        .output()
    {
        if out.status.success() {
            return true;
        }
    }
    // Fallback for minimal containers without systemd-timedated
    if fs::write("/etc/timezone", format!("{tz}\n")).is_ok() {
        let _ = fs::remove_file("/etc/localtime");
        #[cfg(unix)]
        {
            if std::os::unix::fs::symlink(&zone_file, "/etc/localtime").is_ok() {
                return true;
            }
        }
    }
    false
}

fn try_apply_hostname(host: &str) -> bool {
    if cfg!(test) || !is_running_as_root() {
        return false;
    }
    if let Ok(out) = Command::new("hostnamectl")
        .args(["--no-ask-password", "set-hostname", host])
        .output()
    {
        return out.status.success();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_persist_and_reject_invalid_values() {
        let dir = std::env::temp_dir().join(format!(
            "vpanel-settings-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let store = NodeSettingsStore::new(&dir);

        let initial = store.load();
        assert_eq!(initial.panel_port, 8443);
        assert_eq!(initial.customer_portal_port, 2083);

        // Same port for admin & portal must fail
        let bad_port = store.update(UpdateNodeSettingsRequest {
            panel_port: Some(8443),
            customer_portal_port: Some(8443),
            ..Default::default()
        });
        assert!(bad_port.is_err());

        // Command injection in hostname must fail
        let bad_host = store.update(UpdateNodeSettingsRequest {
            hostname: Some("vps; rm -rf /".to_string()),
            ..Default::default()
        });
        assert!(bad_host.is_err());

        // Valid update persists across store instances
        let ok = store
            .update(UpdateNodeSettingsRequest {
                hostname: Some("prod-jkt-01.vpanel.test".to_string()),
                timezone: Some("Asia/Jakarta".to_string()),
                registry_channel: Some("beta".to_string()),
                auto_clean_plugin_cache: Some(false),
                ..Default::default()
            })
            .expect("valid settings update should succeed");
        assert!(ok.ok);
        assert_eq!(ok.settings.hostname, "prod-jkt-01.vpanel.test");
        assert_eq!(ok.settings.timezone, "Asia/Jakarta");
        assert_eq!(ok.settings.registry_channel, "beta");
        assert!(!ok.settings.auto_clean_plugin_cache);

        let reloaded = NodeSettingsStore::new(&dir).load();
        assert_eq!(reloaded, ok.settings);

        let _ = fs::remove_dir_all(&dir);
    }
}
