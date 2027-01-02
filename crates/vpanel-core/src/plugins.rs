use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Read};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command as StdCommand, Stdio};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use chrono::Utc;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

pub const SDK_API_VERSION: u32 = 1;
pub const DEFAULT_REMOTE_REGISTRY_URL: &str =
    "https://raw.githubusercontent.com/supardi-net/vpanel/main/registry/index.json";

// ---------- Manifest (`plugin.toml`) matching docs/PLUGIN_SPEC.md ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginToml {
    pub plugin: PluginMetaSection,
    pub runtime: PluginRuntimeSection,
    pub permissions: PluginPermissionsToml,
    pub ui: PluginUiSection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetaSection {
    pub id: String,
    pub name: String,
    pub version: String,
    pub sdk_api: u32,
    pub min_core_version: String,
    pub author: String,
    pub category: String,
    pub description: String,
    pub download_size_mb: f64,
    pub installed_size_mb: f64,
    pub ui_bundle_kb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginRuntimeSection {
    pub entrypoint: String,
    pub ipc: String,
    pub systemd_unit: String,
    #[serde(default)]
    pub os_packages: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPermissionsSpec {
    #[serde(default)]
    pub filesystem: Vec<String>,
    #[serde(default)]
    pub systemd_units: Vec<String>,
    #[serde(default)]
    pub network_ports: Vec<u16>,
    #[serde(default)]
    pub os_packages: Vec<String>,
    #[serde(default)]
    pub require_root_helper: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginPermissionsToml {
    #[serde(default)]
    pub filesystem: Vec<String>,
    #[serde(default)]
    pub systemd_units: Vec<String>,
    #[serde(default)]
    pub network_ports: Vec<u16>,
    #[serde(default)]
    pub require_root_helper: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginUiSection {
    pub nav_label: String,
    pub nav_icon: String,
    pub route: String,
    pub entry: String,
    #[serde(default)]
    pub dashboard_widget: bool,
}

// ---------- Registry & Persisted State DTOs ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryReleaseEntry {
    pub version: String,
    pub sdk_api: u32,
    pub filename: String,
    pub sha256: String,
    pub signature_hex: String,
    pub download_size_mb: f64,
    pub installed_size_mb: f64,
    pub ui_bundle_kb: u32,
    pub changelog: Vec<String>,
    pub permissions: PluginPermissionsSpec,
    #[serde(default)]
    pub download_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPluginEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub category: String,
    pub description: String,
    pub verified: bool,
    pub default_install_version: String,
    pub latest_version: String,
    pub releases: Vec<RegistryReleaseEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryIndex {
    pub schema_version: u32,
    pub public_key_hex: String,
    pub plugins: Vec<RegistryPluginEntry>,
}

/// Remote signed plugin catalog fetched from an external registry URL (e.g. GitHub / CDN).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRegistryIndex {
    pub schema_version: u32,
    #[serde(default = "default_registry_channel")]
    pub channel: String,
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default)]
    pub public_key_hex: Option<String>,
    #[serde(default)]
    pub signature_hex: Option<String>,
    pub plugins: Vec<RegistryPluginEntry>,
}

fn default_registry_channel() -> String {
    "stable".to_string()
}

/// Live status of the Plugin Registry (remote signed sync + embedded local fallback).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrySyncStatus {
    pub registry_url: String,
    pub channel: String,
    pub source: String, // "remote-verified" | "remote-unsigned" | "remote-cached" | "embedded-local"
    pub last_synced_at: Option<String>,
    pub plugin_count: usize,
    pub signature_verified: bool,
    pub public_key_fingerprint: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPluginState {
    pub id: String,
    pub version: String,
    pub previous_version: Option<String>,
    pub enabled: bool,
    pub installed_at: String,
    pub updated_at: String,
    pub sha256: String,
    pub verified: bool,
    pub granted_permissions: PluginPermissionsSpec,
    pub restart_count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionDiff {
    pub filesystem: Vec<String>,
    pub systemd_units: Vec<String>,
    pub network_ports: Vec<u16>,
    pub os_packages: Vec<String>,
    pub escalated_root_helper: bool,
}

impl PermissionDiff {
    pub fn is_empty(&self) -> bool {
        self.filesystem.is_empty()
            && self.systemd_units.is_empty()
            && self.network_ports.is_empty()
            && self.os_packages.is_empty()
            && !self.escalated_root_helper
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginStatusView {
    pub id: String,
    pub name: String,
    pub author: String,
    pub category: String,
    pub description: String,
    pub verified: bool,
    pub status: String, // "available" | "installed"
    pub enabled: bool,
    pub version: String,
    pub latest_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_version: Option<String>,
    pub sdk_api: u32,
    pub download_size_mb: f64,
    pub installed_size_mb: f64,
    pub ui_bundle_kb: u32,
    pub sha256_short: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_at: Option<String>,
    pub permissions: PluginPermissionsSpec,
    pub update_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending_permission_diff: Option<PermissionDiff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui_entry_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginActionResponse {
    pub ok: bool,
    pub plugin_id: String,
    pub action: String,
    pub version: Option<String>,
    pub sha256_short: Option<String>,
    pub verified_ed25519: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permission_diff: Option<PermissionDiff>,
}

#[derive(Debug)]
pub enum PluginError {
    NotFound(String),
    BadRequest(String),
    VerificationFailed(String),
    PermissionApprovalRequired {
        plugin_id: String,
        target_version: String,
        diff: PermissionDiff,
    },
    Internal(String),
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(m)
            | Self::BadRequest(m)
            | Self::VerificationFailed(m)
            | Self::Internal(m) => write!(f, "{m}"),
            Self::PermissionApprovalRequired {
                plugin_id,
                target_version,
                ..
            } => write!(
                f,
                "Update to {plugin_id}@{target_version} requires explicit approval for newly requested permissions"
            ),
        }
    }
}

// ---------- Core Plugin Engine ----------

struct RunningSidecar {
    child: Child,
    socket_path: PathBuf,
}

impl Drop for RunningSidecar {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.socket_path);
    }
}

#[derive(Clone)]
pub struct PluginEngine {
    base_dir: PathBuf,
    registry_dir: PathBuf,
    installed_dir: PathBuf,
    run_dir: PathBuf,
    verifying_key: VerifyingKey,
    registry: Arc<RwLock<RegistryIndex>>,
    registry_meta: Arc<RwLock<RegistrySyncStatus>>,
    sidecars: Arc<Mutex<HashMap<String, RunningSidecar>>>,
}

/// Full HTTP response returned from an isolated plugin sidecar over Unix Domain Socket.
#[derive(Debug, Clone)]
pub struct SidecarHttpResponse {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl PluginEngine {
    pub fn init(base_dir: PathBuf) -> Self {
        let registry_dir = base_dir.join("registry");
        let installed_dir = base_dir.join("installed");
        let run_dir = base_dir.join("run");
        let _ = fs::create_dir_all(&registry_dir);
        let _ = fs::create_dir_all(&installed_dir);
        let _ = fs::create_dir_all(&run_dir);

        let (verifying_key, mut index) = load_or_seed_local_registry(&registry_dir);
        let pub_hex = hex::encode(verifying_key.to_bytes());
        let pk_fp: String = pub_hex.chars().take(16).collect();
        let default_url = std::env::var("VPANEL_PLUGIN_REGISTRY_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_REMOTE_REGISTRY_URL.to_string());

        // Restore previously synced remote catalog overlay if cached on disk
        let remote_cache_path = registry_dir.join("remote-cache.json");
        let meta_path = registry_dir.join("remote-sync-meta.json");
        let mut meta = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<RegistrySyncStatus>(&raw).ok())
            .unwrap_or_else(|| RegistrySyncStatus {
                registry_url: default_url,
                channel: "stable".to_string(),
                source: "embedded-local".to_string(),
                last_synced_at: None,
                plugin_count: index.plugins.len(),
                signature_verified: true,
                public_key_fingerprint: pk_fp.clone(),
                last_error: None,
            });
        if meta.registry_url == "https://registry.vpanel.dev/v1/index.json" {
            meta.registry_url = DEFAULT_REMOTE_REGISTRY_URL.to_string();
        }
        if let Ok(raw) = fs::read_to_string(&remote_cache_path) {
            if let Ok(cached) = serde_json::from_str::<RemoteRegistryIndex>(&raw) {
                merge_remote_catalog(&mut index, &cached.plugins);
                meta.plugin_count = index.plugins.len();
                if meta.source == "embedded-local" {
                    meta.source = "remote-cached".to_string();
                }
            }
        }

        Self {
            base_dir,
            registry_dir,
            installed_dir,
            run_dir,
            verifying_key,
            registry: Arc::new(RwLock::new(index)),
            registry_meta: Arc::new(RwLock::new(meta)),
            sidecars: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn registry_status(&self) -> RegistrySyncStatus {
        let count = self.registry.read().map(|g| g.plugins.len()).unwrap_or(0);
        let mut meta = self
            .registry_meta
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| RegistrySyncStatus {
                registry_url: DEFAULT_REMOTE_REGISTRY_URL.to_string(),
                channel: "stable".to_string(),
                source: "embedded-local".to_string(),
                last_synced_at: None,
                plugin_count: count,
                signature_verified: true,
                public_key_fingerprint: self.public_key_hex().chars().take(16).collect(),
                last_error: None,
            });
        meta.plugin_count = count;
        meta
    }

    /// Synchronizes the plugin catalog from a remote signed `index.json` URL (HTTPS only,
    /// with localhost permitted for testing). Falls back safely to the embedded catalog on error.
    pub async fn sync_remote_registry(
        &self,
        registry_url: Option<&str>,
        channel: Option<&str>,
    ) -> Result<RegistrySyncStatus, String> {
        let current = self.registry_status();
        let raw_url = registry_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&current.registry_url);
        let raw_url = if raw_url == "https://registry.vpanel.dev/v1/index.json" {
            DEFAULT_REMOTE_REGISTRY_URL
        } else {
            raw_url
        };
        let target_url = if raw_url.ends_with(".json") {
            raw_url.to_string()
        } else {
            format!("{}/index.json", raw_url.trim_end_matches('/'))
        };
        let target_channel = channel
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&current.channel)
            .to_string();

        if !is_safe_registry_url(&target_url) {
            let err = "Registry URL must use HTTPS (or http://127.0.0.1 for local testing)".to_string();
            self.record_registry_error(&target_url, &target_channel, &err);
            return Err(err);
        }

        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .user_agent(format!("vpanel-registry/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| format!("Failed building registry HTTP client: {e}"))?;

        let resp = http
            .get(&target_url)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|e| {
                let msg = format!("Could not reach remote registry {target_url}: {e}");
                self.record_registry_error(&target_url, &target_channel, &msg);
                msg
            })?;

        if !resp.status().is_success() {
            let msg = format!("Remote registry returned HTTP {}", resp.status());
            self.record_registry_error(&target_url, &target_channel, &msg);
            return Err(msg);
        }

        let remote: RemoteRegistryIndex = resp.json().await.map_err(|e| {
            let msg = format!("Invalid remote registry JSON: {e}");
            self.record_registry_error(&target_url, &target_channel, &msg);
            msg
        })?;

        if remote.schema_version != 1 || remote.plugins.is_empty() {
            let msg = "Remote registry has unsupported schemaVersion or empty plugin catalog".to_string();
            self.record_registry_error(&target_url, &target_channel, &msg);
            return Err(msg);
        }

        // Verify Ed25519 signature if signatureHex is present (strict rejection on tampering!)
        let (signature_verified, pk_fp) = verify_remote_registry_signature(&remote).map_err(|e| {
            self.record_registry_error(&target_url, &target_channel, &e);
            e
        })?;

        // Merge remote catalog into live RegistryIndex (preserving local signed .vpkg fallback)
        let plugin_count = {
            let mut guard = self
                .registry
                .write()
                .map_err(|_| "Registry lock poisoned".to_string())?;
            merge_remote_catalog(&mut guard, &remote.plugins);
            guard.plugins.len()
        };

        let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let meta = RegistrySyncStatus {
            registry_url: target_url,
            channel: target_channel,
            source: if signature_verified {
                "remote-verified".to_string()
            } else {
                "remote-unsigned".to_string()
            },
            last_synced_at: Some(now),
            plugin_count,
            signature_verified,
            public_key_fingerprint: pk_fp
                .unwrap_or_else(|| self.public_key_hex().chars().take(16).collect()),
            last_error: None,
        };

        if let Ok(raw) = serde_json::to_string_pretty(&remote) {
            let _ = fs::write(self.registry_dir.join("remote-cache.json"), raw);
        }
        if let Ok(raw) = serde_json::to_string_pretty(&meta) {
            let _ = fs::write(self.registry_dir.join("remote-sync-meta.json"), raw);
        }
        if let Ok(mut guard) = self.registry_meta.write() {
            *guard = meta.clone();
        }
        Ok(meta)
    }

    fn record_registry_error(&self, url: &str, channel: &str, err: &str) {
        if let Ok(mut guard) = self.registry_meta.write() {
            guard.registry_url = url.to_string();
            guard.channel = channel.to_string();
            guard.last_error = Some(err.to_string());
            if let Ok(raw) = serde_json::to_string_pretty(&*guard) {
                let _ = fs::write(self.registry_dir.join("remote-sync-meta.json"), raw);
            }
        }
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn public_key_hex(&self) -> String {
        hex::encode(self.verifying_key.to_bytes())
    }

    pub fn list_plugins(&self) -> Vec<PluginStatusView> {
        let index = self
            .registry
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| RegistryIndex {
                schema_version: 1,
                public_key_hex: self.public_key_hex(),
                plugins: Vec::new(),
            });

        let installed_map = self.load_all_installed_states();

        index
            .plugins
            .into_iter()
            .filter_map(|entry| {
                let latest = entry
                    .releases
                    .iter()
                    .find(|r| r.version == entry.latest_version)
                    .or_else(|| entry.releases.last())?;

                if let Some(inst) = installed_map.get(&entry.id) {
                    let current_rel = entry
                        .releases
                        .iter()
                        .find(|r| r.version == inst.version)
                        .unwrap_or(latest);
                    let update_available = compare_semver(&entry.latest_version, &inst.version)
                        == std::cmp::Ordering::Greater;
                    let diff = if update_available {
                        let d = compute_permission_diff(&inst.granted_permissions, &latest.permissions);
                        if d.is_empty() { None } else { Some(d) }
                    } else {
                        None
                    };

                    Some(PluginStatusView {
                        id: entry.id.clone(),
                        name: entry.name,
                        author: entry.author,
                        category: entry.category,
                        description: entry.description,
                        verified: inst.verified,
                        status: "installed".to_string(),
                        enabled: inst.enabled,
                        version: inst.version.clone(),
                        latest_version: entry.latest_version,
                        previous_version: inst.previous_version.clone(),
                        sdk_api: current_rel.sdk_api,
                        download_size_mb: current_rel.download_size_mb,
                        installed_size_mb: current_rel.installed_size_mb,
                        ui_bundle_kb: current_rel.ui_bundle_kb,
                        sha256_short: inst.sha256.chars().take(12).collect(),
                        installed_at: Some(inst.installed_at.clone()),
                        permissions: inst.granted_permissions.clone(),
                        update_available,
                        pending_permission_diff: diff,
                        ui_entry_url: Some(format!(
                            "/api/v1/plugins/{}/assets/{}/entry.js",
                            entry.id, inst.version
                        )),
                    })
                } else {
                    let default_rel = entry
                        .releases
                        .iter()
                        .find(|r| r.version == entry.default_install_version)
                        .unwrap_or(latest);

                    Some(PluginStatusView {
                        id: entry.id,
                        name: entry.name,
                        author: entry.author,
                        category: entry.category,
                        description: entry.description,
                        verified: entry.verified,
                        status: "available".to_string(),
                        enabled: false,
                        version: default_rel.version.clone(),
                        latest_version: entry.latest_version,
                        previous_version: None,
                        sdk_api: default_rel.sdk_api,
                        download_size_mb: default_rel.download_size_mb,
                        installed_size_mb: default_rel.installed_size_mb,
                        ui_bundle_kb: default_rel.ui_bundle_kb,
                        sha256_short: default_rel.sha256.chars().take(12).collect(),
                        installed_at: None,
                        permissions: default_rel.permissions.clone(),
                        update_available: false,
                        pending_permission_diff: None,
                        ui_entry_url: None,
                    })
                }
            })
            .collect()
    }

    /// Installs a plugin from the verified `.vpkg` registry (defaults to `default_install_version`,
    /// or a specific `version` if provided).
    pub fn install_plugin(
        &self,
        plugin_id: &str,
        requested_version: Option<&str>,
    ) -> Result<PluginActionResponse, PluginError> {
        validate_plugin_id(plugin_id)?;
        let entry = self.find_registry_plugin(plugin_id)?;
        let target_ver = requested_version.unwrap_or(&entry.default_install_version);
        let release = entry
            .releases
            .iter()
            .find(|r| r.version == target_ver)
            .ok_or_else(|| {
                PluginError::NotFound(format!("Release {plugin_id}@{target_ver} not found"))
            })?;

        let (manifest, sha256) = self.verify_and_extract_release(plugin_id, release)?;
        self.atomic_activate_release(plugin_id, &manifest.plugin.version)?;

        let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let state = InstalledPluginState {
            id: plugin_id.to_string(),
            version: manifest.plugin.version.clone(),
            previous_version: None,
            enabled: true,
            installed_at: now.clone(),
            updated_at: now,
            sha256: sha256.clone(),
            verified: true,
            granted_permissions: release.permissions.clone(),
            restart_count: 0,
        };
        self.save_installed_state(&state)?;

        Ok(PluginActionResponse {
            ok: true,
            plugin_id: plugin_id.to_string(),
            action: "install".to_string(),
            version: Some(state.version),
            sha256_short: Some(sha256.chars().take(12).collect()),
            verified_ed25519: true,
            message: format!(
                "Installed {} v{} (SHA-256 & Ed25519 verified)",
                entry.name, release.version
            ),
            permission_diff: None,
        })
    }

    /// Atomically updates an installed plugin to its latest registry release, enforcing
    /// version monotonicity and the Permission Diff Guard.
    pub fn update_plugin(
        &self,
        plugin_id: &str,
        approve_permission_diff: bool,
    ) -> Result<PluginActionResponse, PluginError> {
        validate_plugin_id(plugin_id)?;
        let mut state = self.load_installed_state(plugin_id).ok_or_else(|| {
            PluginError::BadRequest(format!("Plugin '{plugin_id}' is not installed"))
        })?;
        let entry = self.find_registry_plugin(plugin_id)?;
        let latest = entry
            .releases
            .iter()
            .find(|r| r.version == entry.latest_version)
            .ok_or_else(|| PluginError::NotFound("Latest release missing from registry".into()))?;

        // Anti-downgrade protection (TUF monotonic version check)
        if compare_semver(&latest.version, &state.version) != std::cmp::Ordering::Greater {
            return Err(PluginError::BadRequest(format!(
                "Plugin '{plugin_id}' is already at version {} (latest {})",
                state.version, latest.version
            )));
        }

        // Permission Diff Guard
        let diff = compute_permission_diff(&state.granted_permissions, &latest.permissions);
        if !diff.is_empty() && !approve_permission_diff {
            return Err(PluginError::PermissionApprovalRequired {
                plugin_id: plugin_id.to_string(),
                target_version: latest.version.clone(),
                diff,
            });
        }

        let (manifest, sha256) = self.verify_and_extract_release(plugin_id, latest)?;
        let previous = state.version.clone();
        self.atomic_activate_release(plugin_id, &manifest.plugin.version)?;

        state.previous_version = Some(previous.clone());
        state.version = manifest.plugin.version.clone();
        state.updated_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        state.sha256 = sha256.clone();
        state.granted_permissions = latest.permissions.clone();
        state.verified = true;
        self.save_installed_state(&state)?;

        Ok(PluginActionResponse {
            ok: true,
            plugin_id: plugin_id.to_string(),
            action: "update".to_string(),
            version: Some(state.version.clone()),
            sha256_short: Some(sha256.chars().take(12).collect()),
            verified_ed25519: true,
            message: format!(
                "Atomically updated {plugin_id} v{previous} -> v{} (Ed25519 verified; 1-click rollback ready)",
                state.version
            ),
            permission_diff: if diff.is_empty() { None } else { Some(diff) },
        })
    }

    /// 1-click atomic symlink rollback to the retained previous release.
    pub fn rollback_plugin(&self, plugin_id: &str) -> Result<PluginActionResponse, PluginError> {
        validate_plugin_id(plugin_id)?;
        let mut state = self.load_installed_state(plugin_id).ok_or_else(|| {
            PluginError::BadRequest(format!("Plugin '{plugin_id}' is not installed"))
        })?;
        let Some(prev) = state.previous_version.clone() else {
            return Err(PluginError::BadRequest(format!(
                "No previous release snapshot retained for '{plugin_id}'"
            )));
        };

        let prev_dir = self
            .installed_dir
            .join(plugin_id)
            .join("releases")
            .join(&prev);
        if !prev_dir.is_dir() {
            return Err(PluginError::Internal(format!(
                "Previous release directory missing for {plugin_id}@{prev}"
            )));
        }

        let from_ver = state.version.clone();
        self.atomic_activate_release(plugin_id, &prev)?;

        // Restore granted permissions from previous release manifest if available
        if let Ok(entry) = self.find_registry_plugin(plugin_id) {
            if let Some(rel) = entry.releases.iter().find(|r| r.version == prev) {
                state.granted_permissions = rel.permissions.clone();
                state.sha256 = rel.sha256.clone();
            }
        }
        state.version = prev.clone();
        state.previous_version = None;
        state.updated_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        self.save_installed_state(&state)?;

        Ok(PluginActionResponse {
            ok: true,
            plugin_id: plugin_id.to_string(),
            action: "rollback".to_string(),
            version: Some(prev.clone()),
            sha256_short: Some(state.sha256.chars().take(12).collect()),
            verified_ed25519: true,
            message: format!("Rolled back {plugin_id} atomically from v{from_ver} -> v{prev}"),
            permission_diff: None,
        })
    }

    pub fn toggle_plugin(
        &self,
        plugin_id: &str,
        enabled: Option<bool>,
    ) -> Result<PluginActionResponse, PluginError> {
        validate_plugin_id(plugin_id)?;
        let mut state = self.load_installed_state(plugin_id).ok_or_else(|| {
            PluginError::BadRequest(format!("Plugin '{plugin_id}' is not installed"))
        })?;
        let next = enabled.unwrap_or(!state.enabled);
        state.enabled = next;
        state.updated_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        self.save_installed_state(&state)?;
        if !next {
            self.stop_sidecar(plugin_id);
        }

        Ok(PluginActionResponse {
            ok: true,
            plugin_id: plugin_id.to_string(),
            action: if next { "enable" } else { "disable" }.to_string(),
            version: Some(state.version),
            sha256_short: Some(state.sha256.chars().take(12).collect()),
            verified_ed25519: state.verified,
            message: format!(
                "Plugin '{plugin_id}' {}",
                if next { "enabled" } else { "disabled" }
            ),
            permission_diff: None,
        })
    }

    pub fn restart_plugin(&self, plugin_id: &str) -> Result<PluginActionResponse, PluginError> {
        validate_plugin_id(plugin_id)?;
        let mut state = self.load_installed_state(plugin_id).ok_or_else(|| {
            PluginError::BadRequest(format!("Plugin '{plugin_id}' is not installed"))
        })?;
        if !state.enabled {
            return Err(PluginError::BadRequest(format!(
                "Cannot restart disabled plugin '{plugin_id}'"
            )));
        }
        state.restart_count += 1;
        state.updated_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        self.save_installed_state(&state)?;
        self.stop_sidecar(plugin_id);

        Ok(PluginActionResponse {
            ok: true,
            plugin_id: plugin_id.to_string(),
            action: "restart".to_string(),
            version: Some(state.version),
            sha256_short: Some(state.sha256.chars().take(12).collect()),
            verified_ed25519: state.verified,
            message: format!(
                "Restarted isolated plugin daemon for '{plugin_id}' (restart #{})",
                state.restart_count
            ),
            permission_diff: None,
        })
    }

    pub fn uninstall_plugin(&self, plugin_id: &str) -> Result<PluginActionResponse, PluginError> {
        validate_plugin_id(plugin_id)?;
        let dir = self.installed_dir.join(plugin_id);
        if !dir.exists() {
            return Err(PluginError::NotFound(format!(
                "Plugin '{plugin_id}' is not installed"
            )));
        }
        self.stop_sidecar(plugin_id);
        fs::remove_dir_all(&dir)
            .map_err(|e| PluginError::Internal(format!("Failed to clean plugin files: {e}")))?;

        Ok(PluginActionResponse {
            ok: true,
            plugin_id: plugin_id.to_string(),
            action: "uninstall".to_string(),
            version: None,
            sha256_short: None,
            verified_ed25519: true,
            message: format!("Uninstalled '{plugin_id}' and reclaimed release disk space"),
            permission_diff: None,
        })
    }

    /// Stops a running plugin sidecar process and cleans its Unix Domain Socket.
    pub fn stop_sidecar(&self, plugin_id: &str) {
        if let Ok(mut guard) = self.sidecars.lock() {
            guard.remove(plugin_id);
        }
        let sock = self.run_dir.join(format!("{plugin_id}.sock"));
        let _ = fs::remove_file(sock);
    }

    /// Ensures an installed & enabled plugin sidecar binary is running on its isolated
    /// Unix Domain Socket and returns the socket path.
    pub async fn ensure_sidecar_running(&self, plugin_id: &str) -> Result<PathBuf, PluginError> {
        validate_plugin_id(plugin_id)?;
        let state = self.load_installed_state(plugin_id).ok_or_else(|| {
            PluginError::NotFound(format!("Plugin '{plugin_id}' is not installed"))
        })?;
        if !state.enabled {
            return Err(PluginError::BadRequest(format!(
                "Plugin '{plugin_id}' is disabled"
            )));
        }

        let socket_path = self.run_dir.join(format!("{plugin_id}.sock"));

        // Reuse already-running sidecar if child is still alive and socket exists
        {
            let mut guard = self
                .sidecars
                .lock()
                .map_err(|_| PluginError::Internal("Sidecar lock poisoned".into()))?;
            if let Some(running) = guard.get_mut(plugin_id) {
                match running.child.try_wait() {
                    Ok(None) if socket_path.exists() => return Ok(socket_path),
                    _ => {
                        guard.remove(plugin_id);
                    }
                }
            }
        }

        // Locate executable sidecar binary inside `installed/<id>/current/<entrypoint>`
        let current_dir = self.installed_dir.join(plugin_id).join("current");
        let manifest_str = fs::read_to_string(current_dir.join("plugin.toml")).map_err(|e| {
            PluginError::Internal(format!("Missing plugin.toml for '{plugin_id}': {e}"))
        })?;
        let manifest: PluginToml = toml::from_str(&manifest_str).map_err(|e| {
            PluginError::Internal(format!("Invalid plugin.toml for '{plugin_id}': {e}"))
        })?;

        let bin_path = current_dir.join(&manifest.runtime.entrypoint);
        let resolved_bin = if bin_path.is_file() {
            bin_path
        } else if let Some(fallback) = locate_sidecar_binary(plugin_id) {
            fallback
        } else {
            return Err(PluginError::NotFound(format!(
                "No executable sidecar binary bundled for plugin '{plugin_id}' yet"
            )));
        };

        let _ = fs::create_dir_all(&self.run_dir);
        let _ = fs::remove_file(&socket_path);
        let data_dir = self.installed_dir.join(plugin_id).join("data");
        let _ = fs::create_dir_all(&data_dir);

        let child = StdCommand::new(&resolved_bin)
            .arg("--socket")
            .arg(&socket_path)
            .arg("--data-dir")
            .arg(&data_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                PluginError::Internal(format!(
                    "Failed to spawn sidecar {}: {e}",
                    resolved_bin.display()
                ))
            })?;

        {
            let mut guard = self
                .sidecars
                .lock()
                .map_err(|_| PluginError::Internal("Sidecar lock poisoned".into()))?;
            guard.insert(
                plugin_id.to_string(),
                RunningSidecar {
                    child,
                    socket_path: socket_path.clone(),
                },
            );
        }

        // Wait up to 3 seconds for Unix Domain Socket readiness
        for _ in 0..60 {
            if socket_path.exists() && UnixStream::connect(&socket_path).await.is_ok() {
                return Ok(socket_path);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        self.stop_sidecar(plugin_id);
        Err(PluginError::Internal(format!(
            "Timed out waiting for plugin sidecar socket {}",
            socket_path.display()
        )))
    }

    /// Forwards an HTTP/1.1 request to a plugin sidecar over its isolated Unix Domain Socket.
    pub async fn proxy_sidecar_request(
        &self,
        plugin_id: &str,
        method: &str,
        path_and_query: &str,
        content_type: Option<&str>,
        body: &[u8],
    ) -> Result<(u16, String, Vec<u8>), PluginError> {
        let resp = self
            .proxy_sidecar_request_with_headers(
                plugin_id,
                method,
                path_and_query,
                content_type,
                &[],
                body,
            )
            .await?;
        Ok((resp.status, resp.content_type, resp.body))
    }

    /// Forwards an HTTP/1.1 request with explicit allowlisted headers (e.g. standalone Webmail
    /// `Cookie` header) and preserves allowlisted response headers (`Set-Cookie`,
    /// `Content-Disposition`, `X-Content-Type-Options`, `Cache-Control`).
    pub async fn proxy_sidecar_request_with_headers(
        &self,
        plugin_id: &str,
        method: &str,
        path_and_query: &str,
        content_type: Option<&str>,
        extra_headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<SidecarHttpResponse, PluginError> {
        let socket_path = self.ensure_sidecar_running(plugin_id).await?;
        proxy_unix_socket_http(
            &socket_path,
            method,
            path_and_query,
            content_type,
            extra_headers,
            body,
        )
        .await
    }

    /// Serves a versioned UI bundle asset (`ui/entry.js`, `ui/style.css`) for an installed release.
    pub fn read_ui_asset(
        &self,
        plugin_id: &str,
        version: &str,
        rel_asset_path: &str,
    ) -> Result<(Vec<u8>, String), PluginError> {
        validate_plugin_id(plugin_id)?;
        validate_version_str(version)?;
        let clean_rel = rel_asset_path.trim_start_matches('/');
        if clean_rel.is_empty() || clean_rel.contains("..") || clean_rel.contains('\0') {
            return Err(PluginError::BadRequest("Invalid plugin asset path".into()));
        }

        let ui_root = self
            .installed_dir
            .join(plugin_id)
            .join("releases")
            .join(version)
            .join("ui");
        let canonical_root = fs::canonicalize(&ui_root)
            .map_err(|_| PluginError::NotFound("Plugin UI bundle not found".into()))?;
        let candidate = fs::canonicalize(canonical_root.join(clean_rel))
            .map_err(|_| PluginError::NotFound("Plugin asset not found".into()))?;

        if !candidate.starts_with(&canonical_root) || !candidate.is_file() {
            return Err(PluginError::BadRequest("Asset escapes plugin UI directory".into()));
        }

        let bytes = fs::read(&candidate)
            .map_err(|e| PluginError::Internal(format!("Failed to read asset: {e}")))?;
        let mime = mime_guess::from_path(&candidate)
            .first_or_octet_stream()
            .to_string();
        Ok((bytes, mime))
    }

    // ---------- Internal helpers ----------

    fn find_registry_plugin(&self, plugin_id: &str) -> Result<RegistryPluginEntry, PluginError> {
        let guard = self
            .registry
            .read()
            .map_err(|_| PluginError::Internal("Registry lock poisoned".into()))?;
        guard
            .plugins
            .iter()
            .find(|p| p.id == plugin_id)
            .cloned()
            .ok_or_else(|| PluginError::NotFound(format!("Plugin '{plugin_id}' not in registry")))
    }

    fn verify_and_extract_release(
        &self,
        plugin_id: &str,
        release: &RegistryReleaseEntry,
    ) -> Result<(PluginToml, String), PluginError> {
        let archive_path = self.registry_dir.join(&release.filename);
        let bytes = fs::read(&archive_path).map_err(|e| {
            PluginError::NotFound(format!(
                "Package archive '{}' not found in registry: {e}",
                release.filename
            ))
        })?;

        verify_vpkg_bytes(
            &bytes,
            &release.sha256,
            &release.signature_hex,
            &self.verifying_key,
        )?;

        let target_dir = self
            .installed_dir
            .join(plugin_id)
            .join("releases")
            .join(&release.version);
        if target_dir.exists() {
            let _ = fs::remove_dir_all(&target_dir);
        }
        fs::create_dir_all(&target_dir)
            .map_err(|e| PluginError::Internal(format!("Failed to create release dir: {e}")))?;

        safe_extract_tar_gz(&bytes, &target_dir)?;

        let manifest_str = fs::read_to_string(target_dir.join("plugin.toml")).map_err(|e| {
            PluginError::VerificationFailed(format!("Missing plugin.toml inside .vpkg: {e}"))
        })?;
        let manifest: PluginToml = toml::from_str(&manifest_str).map_err(|e| {
            PluginError::VerificationFailed(format!("Invalid plugin.toml manifest: {e}"))
        })?;

        if manifest.plugin.id != plugin_id {
            return Err(PluginError::VerificationFailed(format!(
                "Manifest ID '{}' does not match requested plugin '{plugin_id}'",
                manifest.plugin.id
            )));
        }
        if manifest.plugin.sdk_api != SDK_API_VERSION {
            return Err(PluginError::VerificationFailed(format!(
                "Incompatible plugin sdk_api {} (core supports sdk_api {})",
                manifest.plugin.sdk_api, SDK_API_VERSION
            )));
        }

        Ok((manifest, release.sha256.clone()))
    }

    fn atomic_activate_release(&self, plugin_id: &str, version: &str) -> Result<(), PluginError> {
        let plugin_dir = self.installed_dir.join(plugin_id);
        let tmp_link = plugin_dir.join(".current.tmp");
        let final_link = plugin_dir.join("current");
        let _ = fs::remove_file(&tmp_link);

        let relative_target = Path::new("releases").join(version);
        symlink(&relative_target, &tmp_link)
            .map_err(|e| PluginError::Internal(format!("Failed to create atomic symlink: {e}")))?;
        fs::rename(&tmp_link, &final_link)
            .map_err(|e| PluginError::Internal(format!("Failed to swap current symlink: {e}")))?;
        Ok(())
    }

    fn load_installed_state(&self, plugin_id: &str) -> Option<InstalledPluginState> {
        let path = self.installed_dir.join(plugin_id).join("state.json");
        let raw = fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn load_all_installed_states(&self) -> HashMap<String, InstalledPluginState> {
        let mut map = HashMap::new();
        let Ok(entries) = fs::read_dir(&self.installed_dir) else {
            return map;
        };
        for item in entries.flatten() {
            if let Some(name) = item.file_name().to_str() {
                if let Some(st) = self.load_installed_state(name) {
                    map.insert(name.to_string(), st);
                }
            }
        }
        map
    }

    fn save_installed_state(&self, state: &InstalledPluginState) -> Result<(), PluginError> {
        let dir = self.installed_dir.join(&state.id);
        fs::create_dir_all(&dir)
            .map_err(|e| PluginError::Internal(format!("Failed to create plugin state dir: {e}")))?;
        let tmp = dir.join("state.json.tmp");
        let final_path = dir.join("state.json");
        let payload = serde_json::to_vec_pretty(state)
            .map_err(|e| PluginError::Internal(format!("Failed to serialize state: {e}")))?;
        fs::write(&tmp, payload)
            .map_err(|e| PluginError::Internal(format!("Failed to write state tmp: {e}")))?;
        fs::rename(&tmp, &final_path)
            .map_err(|e| PluginError::Internal(format!("Failed to atomically persist state: {e}")))?;
        Ok(())
    }
}

// ---------- Cryptographic & Archive Primitives ----------

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn verify_vpkg_bytes(
    bytes: &[u8],
    expected_sha256: &str,
    signature_hex: &str,
    verifying_key: &VerifyingKey,
) -> Result<(), PluginError> {
    let actual_sha256 = sha256_hex(bytes);
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256.trim()) {
        return Err(PluginError::VerificationFailed(format!(
            "SHA-256 checksum mismatch (expected {}, got {})",
            expected_sha256, actual_sha256
        )));
    }

    let sig_bytes = hex::decode(signature_hex.trim())
        .map_err(|_| PluginError::VerificationFailed("Malformed Ed25519 signature hex".into()))?;
    let sig_array: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| PluginError::VerificationFailed("Invalid Ed25519 signature length".into()))?;
    let signature = Signature::from_bytes(&sig_array);

    verifying_key
        .verify(actual_sha256.as_bytes(), &signature)
        .map_err(|_| {
            PluginError::VerificationFailed(
                "Ed25519 signature verification failed (untrusted or tampered .vpkg)".into(),
            )
        })
}

pub fn safe_extract_tar_gz(bytes: &[u8], dest_dir: &Path) -> Result<(), PluginError> {
    let decoder = GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|e| PluginError::VerificationFailed(format!("Corrupt .vpkg archive: {e}")))?;

    for entry in entries {
        let mut entry = entry.map_err(|e| {
            PluginError::VerificationFailed(format!("Failed reading .vpkg entry: {e}"))
        })?;
        let rel = entry
            .path()
            .map_err(|e| PluginError::VerificationFailed(format!("Invalid archive path: {e}")))?
            .into_owned();

        // Reject Zip-Slip / path traversal / absolute paths
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            return Err(PluginError::VerificationFailed(format!(
                "Path traversal detected inside .vpkg: {}",
                rel.display()
            )));
        }

        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            return Err(PluginError::VerificationFailed(
                "Symlinks/hardlinks inside .vpkg archive are forbidden".into(),
            ));
        }

        let target_path = dest_dir.join(&rel);
        if entry_type.is_dir() {
            fs::create_dir_all(&target_path)
                .map_err(|e| PluginError::Internal(format!("mkdir failed: {e}")))?;
        } else if entry_type.is_file() {
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| PluginError::Internal(format!("mkdir parent failed: {e}")))?;
            }
            let mut content = Vec::new();
            entry
                .read_to_end(&mut content)
                .map_err(|e| PluginError::Internal(format!("extract read failed: {e}")))?;
            fs::write(&target_path, content)
                .map_err(|e| PluginError::Internal(format!("extract write failed: {e}")))?;
            if rel.starts_with("bin") {
                let _ = fs::set_permissions(&target_path, fs::Permissions::from_mode(0o755));
            }
        }
    }
    Ok(())
}

pub fn compute_permission_diff(
    current: &PluginPermissionsSpec,
    incoming: &PluginPermissionsSpec,
) -> PermissionDiff {
    PermissionDiff {
        filesystem: incoming
            .filesystem
            .iter()
            .filter(|p| !current.filesystem.contains(p))
            .cloned()
            .collect(),
        systemd_units: incoming
            .systemd_units
            .iter()
            .filter(|u| !current.systemd_units.contains(u))
            .cloned()
            .collect(),
        network_ports: incoming
            .network_ports
            .iter()
            .filter(|p| !current.network_ports.contains(p))
            .copied()
            .collect(),
        os_packages: incoming
            .os_packages
            .iter()
            .filter(|p| !current.os_packages.contains(p))
            .cloned()
            .collect(),
        escalated_root_helper: !current.require_root_helper && incoming.require_root_helper,
    }
}

pub fn compare_semver(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut parts = s.trim_start_matches('v').split('.');
        let major = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let minor = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let patch = parts
            .next()
            .and_then(|n| n.split('-').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        (major, minor, patch)
    };
    parse(a).cmp(&parse(b))
}

fn validate_plugin_id(id: &str) -> Result<(), PluginError> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(PluginError::BadRequest(format!("Invalid plugin id: '{id}'")));
    }
    Ok(())
}

fn validate_version_str(ver: &str) -> Result<(), PluginError> {
    if ver.is_empty()
        || ver.len() > 32
        || !ver
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
    {
        return Err(PluginError::BadRequest(format!("Invalid version: '{ver}'")));
    }
    Ok(())
}

// ---------- Signed Local Registry Builder (Real .vpkg + Ed25519 + SHA-256) ----------

pub fn pack_and_sign_vpkg(
    manifest: &PluginToml,
    ui_entry_js: &str,
    signing_key: &SigningKey,
) -> Result<(Vec<u8>, String, String), PluginError> {
    let toml_bytes = toml::to_string_pretty(manifest)
        .map_err(|e| PluginError::Internal(format!("TOML encode error: {e}")))?
        .into_bytes();

    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    {
        let mut builder = tar::Builder::new(&mut enc);

        let mut append_file = |path: &str, data: &[u8]| -> Result<(), PluginError> {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, path, data)
                .map_err(|e| PluginError::Internal(format!("tar append failed: {e}")))
        };

        append_file("plugin.toml", &toml_bytes)?;
        append_file("ui/entry.js", ui_entry_js.as_bytes())?;
        let health_stub = format!(
            "#!/bin/sh\necho \"vpanel-plugin {} v{} healthy\"\n",
            manifest.plugin.id, manifest.plugin.version
        );
        append_file("bin/healthcheck.sh", health_stub.as_bytes())?;

        // If a real compiled sidecar binary exists for this plugin, bundle & sign it inside .vpkg!
        if let Some(sidecar_path) = locate_sidecar_binary(&manifest.plugin.id) {
            if let Ok(bin_bytes) = fs::read(&sidecar_path) {
                let mut header = tar::Header::new_gnu();
                header.set_size(bin_bytes.len() as u64);
                header.set_mode(0o755);
                header.set_cksum();
                builder
                    .append_data(&mut header, &manifest.runtime.entrypoint, bin_bytes.as_slice())
                    .map_err(|e| PluginError::Internal(format!("tar append bin failed: {e}")))?;
            }
        }
        builder
            .finish()
            .map_err(|e| PluginError::Internal(format!("tar finish failed: {e}")))?;
    }

    let archive_bytes = enc
        .finish()
        .map_err(|e| PluginError::Internal(format!("gzip finish failed: {e}")))?;
    let digest = sha256_hex(&archive_bytes);
    let signature = signing_key.sign(digest.as_bytes());
    let sig_hex = hex::encode(signature.to_bytes());
    Ok((archive_bytes, digest, sig_hex))
}

fn locate_sidecar_binary(plugin_id: &str) -> Option<PathBuf> {
    let bin_name = match plugin_id {
        "nginx-proxy" => "vpanel-plugin-nginx",
        "docker-engine" => "vpanel-plugin-docker",
        "postgres-db" => "vpanel-plugin-postgres",
        "s3-backup" => "vpanel-plugin-backup",
        "mail-suite" => "vpanel-plugin-mail",
        "powerdns" => "vpanel-plugin-dns",
        "redis-cache" => "vpanel-plugin-redis",
        "fail2ban-shield" => "vpanel-plugin-fail2ban",
        "mariadb-db" => "vpanel-plugin-mariadb",
        "php-wordpress" => "vpanel-plugin-php",
        "uptime-monitor" => "vpanel-plugin-uptime",
        "git-apps" => "vpanel-plugin-git-apps",
        _ => return None,
    };

    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("VPANEL_PLUGIN_BINS_DIR") {
        candidates.push(PathBuf::from(dir).join(bin_name));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join(bin_name));
        }
    }
    candidates.push(PathBuf::from("/usr/local/lib/vpanel/plugin-bins").join(bin_name));
    candidates.push(PathBuf::from("/usr/local/bin").join(bin_name));

    candidates.into_iter().find(|p| p.is_file())
}

async fn proxy_unix_socket_http(
    socket_path: &Path,
    method: &str,
    path_and_query: &str,
    content_type: Option<&str>,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) -> Result<SidecarHttpResponse, PluginError> {
    let mut stream = UnixStream::connect(socket_path).await.map_err(|e| {
        PluginError::Internal(format!(
            "Failed connecting to plugin IPC socket {}: {e}",
            socket_path.display()
        ))
    })?;

    let target = if path_and_query.starts_with('/') {
        path_and_query.to_string()
    } else {
        format!("/{path_and_query}")
    };

    let mut req = format!(
        "{method} {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(ct) = content_type {
        req.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    for (name, value) in extra_headers {
        // Strip CR/LF defensively before serializing HTTP/1.1 IPC headers
        let clean_name = name.replace(['\r', '\n'], "");
        let clean_val = value.replace(['\r', '\n'], "");
        if !clean_name.is_empty() {
            req.push_str(&format!("{clean_name}: {clean_val}\r\n"));
        }
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| PluginError::Internal(format!("IPC write headers failed: {e}")))?;
    if !body.is_empty() {
        stream
            .write_all(body)
            .await
            .map_err(|e| PluginError::Internal(format!("IPC write body failed: {e}")))?;
    }
    stream
        .flush()
        .await
        .map_err(|e| PluginError::Internal(format!("IPC flush failed: {e}")))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|e| PluginError::Internal(format!("IPC read failed: {e}")))?;

    let split_idx = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| PluginError::Internal("Malformed HTTP response from plugin sidecar".into()))?;
    let header_str = String::from_utf8_lossy(&raw[..split_idx]);
    let resp_body = raw[split_idx + 4..].to_vec();

    let status_code = header_str
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(502);

    let mut resp_ct = "application/json".to_string();
    let mut is_chunked = false;
    let mut preserved_headers = Vec::new();
    for line in header_str.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            let key_lower = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key_lower == "content-type" {
                resp_ct = val;
            } else if key_lower == "transfer-encoding" && val.to_ascii_lowercase().contains("chunked") {
                is_chunked = true;
            } else if matches!(
                key_lower.as_str(),
                "set-cookie" | "content-disposition" | "x-content-type-options" | "cache-control"
            ) {
                preserved_headers.push((key_lower, val));
            }
        }
    }

    let decoded_body = if is_chunked {
        decode_chunked_body(&resp_body)
    } else {
        resp_body
    };

    Ok(SidecarHttpResponse {
        status: status_code,
        content_type: resp_ct,
        headers: preserved_headers,
        body: decoded_body,
    })
}

fn decode_chunked_body(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        let Some(crlf) = input[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&input[pos..pos + crlf]);
        let size = usize::from_str_radix(size_str.trim().split(';').next().unwrap_or("0"), 16)
            .unwrap_or(0);
        pos += crlf + 2;
        if size == 0 || pos + size > input.len() {
            break;
        }
        out.extend_from_slice(&input[pos..pos + size]);
        pos += size + 2;
    }
    out
}

fn load_or_seed_local_registry(registry_dir: &Path) -> (VerifyingKey, RegistryIndex) {
    let key_path = registry_dir.join("registry.ed25519.key");
    let index_path = registry_dir.join("index.json");

    // Reuse existing seeded registry if both signing key and index.json exist AND catalog is up-to-date
    let mut existing_signing_key: Option<SigningKey> = None;
    if let (Ok(key_bytes), Ok(index_raw)) = (fs::read(&key_path), fs::read_to_string(&index_path)) {
        if key_bytes.len() == 32 {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&key_bytes);
            let signing_key = SigningKey::from_bytes(&arr);
            if let Ok(index) = serde_json::from_str::<RegistryIndex>(&index_raw) {
                if index.plugins.iter().any(|p| p.id == "git-apps") {
                    return (signing_key.verifying_key(), index);
                }
            }
            existing_signing_key = Some(signing_key);
        }
    }

    let signing_key = existing_signing_key.unwrap_or_else(generate_signing_key);
    let _ = fs::write(&key_path, signing_key.to_bytes());
    let verifying_key = signing_key.verifying_key();

    let mut plugins = Vec::new();

    // Helper to pack & write a real signed .vpkg into `registry_dir`
    let make_release = |id: &str,
                            name: &str,
                            category: &str,
                            icon: &str,
                            desc: &str,
                            version: &str,
                            dl_mb: f64,
                            inst_mb: f64,
                            ui_kb: u32,
                            perms: PluginPermissionsSpec,
                            changelog: Vec<&str>|
     -> RegistryReleaseEntry {
        let manifest = PluginToml {
            plugin: PluginMetaSection {
                id: id.to_string(),
                name: name.to_string(),
                version: version.to_string(),
                sdk_api: SDK_API_VERSION,
                min_core_version: "0.2.0".to_string(),
                author: "vPanel Official".to_string(),
                category: category.to_string(),
                description: desc.to_string(),
                download_size_mb: dl_mb,
                installed_size_mb: inst_mb,
                ui_bundle_kb: ui_kb,
            },
            runtime: PluginRuntimeSection {
                entrypoint: format!("bin/vpanel-{id}d"),
                ipc: "unix-socket".to_string(),
                systemd_unit: format!("vpanel-plugin-{id}.service"),
                os_packages: perms.os_packages.clone(),
            },
            permissions: PluginPermissionsToml {
                filesystem: perms.filesystem.clone(),
                systemd_units: perms.systemd_units.clone(),
                network_ports: perms.network_ports.clone(),
                require_root_helper: perms.require_root_helper,
            },
            ui: PluginUiSection {
                nav_label: name.to_string(),
                nav_icon: icon.to_string(),
                route: format!("/plugins/{id}"),
                entry: "ui/entry.js".to_string(),
                dashboard_widget: true,
            },
        };

        let ui_js = format!(
            "// vPanel Signed Plugin UI Bundle ({id} v{version})\nexport function mount(target, ctx) {{\n  target.dataset.vpanelPlugin = '{id}@{version}';\n}}\nexport function unmount() {{}}\n"
        );
        let (bytes, sha256, sig_hex) =
            pack_and_sign_vpkg(&manifest, &ui_js, &signing_key).expect("pack signed vpkg");
        let filename = format!("vpanel-plugin-{id}-{version}.vpkg");
        let _ = fs::write(registry_dir.join(&filename), &bytes);

        RegistryReleaseEntry {
            version: version.to_string(),
            sdk_api: SDK_API_VERSION,
            filename,
            sha256,
            signature_hex: sig_hex,
            download_size_mb: dl_mb,
            installed_size_mb: inst_mb,
            ui_bundle_kb: ui_kb,
            changelog: changelog.into_iter().map(ToString::to_string).collect(),
            permissions: perms,
            download_url: None,
        }
    };

    // 1. Mail Server Suite (2 releases: v1.4.2 default + v1.5.0 with real Permission Diff!)
    let mail_142 = make_release(
        "mail-suite",
        "Mail Server Suite",
        "mail",
        "mail",
        "Full mail stack with Postfix, Dovecot, Rspamd, DKIM/SPF/DMARC & Webmail SSO.",
        "1.4.2",
        18.4,
        64.0,
        46,
        PluginPermissionsSpec {
            filesystem: vec!["/etc/postfix".into(), "/etc/dovecot".into(), "/var/mail/vhosts".into()],
            systemd_units: vec!["postfix.service".into(), "dovecot.service".into()],
            network_ports: vec![25, 465, 587, 993],
            os_packages: vec!["postfix".into(), "dovecot-core".into(), "rspamd".into()],
            require_root_helper: true,
        },
        vec!["Initial enterprise mail suite release"],
    );
    let mail_150 = make_release(
        "mail-suite",
        "Mail Server Suite",
        "mail",
        "mail",
        "Full mail stack with Postfix, Dovecot, Rspamd, DKIM/SPF/DMARC & Webmail SSO.",
        "1.5.0",
        19.1,
        66.0,
        48,
        PluginPermissionsSpec {
            filesystem: vec![
                "/etc/postfix".into(),
                "/etc/dovecot".into(),
                "/var/mail/vhosts".into(),
                "/etc/rspamd".into(),
            ],
            systemd_units: vec![
                "postfix.service".into(),
                "dovecot.service".into(),
                "rspamd.service".into(),
            ],
            network_ports: vec![25, 465, 587, 993, 4190],
            os_packages: vec!["postfix".into(), "dovecot-core".into(), "rspamd".into()],
            require_root_helper: true,
        },
        vec![
            "Added Sieve ManageSieve filtering on port 4190",
            "Added Rspamd strict ruleset & MTA-STS enforcement",
        ],
    );
    plugins.push(RegistryPluginEntry {
        id: "mail-suite".into(),
        name: "Mail Server Suite".into(),
        author: "vPanel Official".into(),
        category: "mail".into(),
        description: "Full mail stack with Postfix, Dovecot, Rspamd, DKIM/SPF/DMARC & Webmail SSO.".into(),
        verified: true,
        default_install_version: "1.5.0".into(),
        latest_version: "1.5.0".into(),
        releases: vec![mail_142, mail_150],
    });

    // 2..11 Official Plugin Catalog
    let singles: Vec<(&str, &str, &str, &str, &str, &str, f64, f64, u32, Vec<u16>, Vec<&str>)> = vec![
        ("nginx-proxy", "Nginx & Auto-SSL", "web", "globe", "Reverse proxy, virtual hosts, HTTP/3, WAF & Let's Encrypt ACME.", "1.8.0", 9.2, 28.0, 38, vec![80, 443], vec!["nginx"]),
        ("postgres-db", "PostgreSQL Studio", "database", "database", "PostgreSQL databases, roles, pg_hba, tuning & backups.", "1.5.0", 14.5, 48.0, 42, vec![5432], vec!["postgresql"]),
        ("mariadb-db", "MariaDB / MySQL Studio", "database", "database", "MariaDB/MySQL databases, InnoDB presets & Adminer SSO.", "1.4.0", 13.8, 45.0, 40, vec![3306], vec!["mariadb-server"]),
        ("php-wordpress", "PHP & WordPress Toolkit", "web", "layers", "Multi-PHP FPM 8.2-8.4, 1-click WordPress installer & Staging.", "1.6.0", 12.6, 42.0, 44, vec![9000], vec!["php8.3-fpm"]),
        ("hosting-tenants", "Hosting Accounts & WHM", "security", "users", "Multi-tenant hosting packages, cgroups quotas & Customer Portal.", "1.3.0", 11.2, 34.0, 52, vec![2083], vec![]),
        ("docker-engine", "Docker & Compose + Trivy", "containers", "container", "Containers, Compose stacks, Trivy image CVE scanner & CIS hardening.", "2.1.0", 15.6, 52.0, 50, vec![2375], vec!["docker-ce"]),
        ("powerdns", "PowerDNS Authoritative", "network", "network", "Authoritative DNS zones, DNSSEC & AXFR replication.", "1.2.0", 8.4, 24.0, 34, vec![53], vec!["pdns-server"]),
        ("s3-backup", "S3 / R2 Cloud Backup", "backup", "archive", "AES-256 incremental Restic snapshots to S3, Cloudflare R2 & SFTP.", "1.3.0", 10.1, 29.0, 32, vec![], vec!["restic"]),
        ("redis-cache", "Redis In-Memory Cache", "database", "zap", "Redis 7 ACL users, localhost binding & memory eviction policies.", "1.2.0", 6.8, 18.0, 28, vec![6379], vec!["redis-server"]),
        ("fail2ban-shield", "Fail2Ban Intrusion Shield", "security", "shield-alert", "Automated IP banning jails for SSH, Nginx & Mail with allowlist.", "1.1.0", 5.4, 14.0, 26, vec![], vec!["fail2ban"]),
        ("uptime-monitor", "Uptime & Endpoint Monitor", "network", "activity", "Uptime Kuma-lite HTTP/HTTPS & TCP monitor for any external or internal endpoint with alerts.", "1.0.0", 4.8, 12.0, 24, vec![], vec![]),
        ("git-apps", "Git Deploy & App Manager", "web", "git-branch", "Zero-Dockerfile Git deploy for Node.js, Next.js, SvelteKit, Python & Go with .env, systemd, Nginx SSL & push webhooks.", "1.0.0", 5.6, 15.0, 32, vec![80, 443], vec!["git"]),
    ];

    for (id, name, cat, icon, desc, ver, dl, inst, ui_kb, ports, pkgs) in singles {
        let rel = make_release(
            id,
            name,
            cat,
            icon,
            desc,
            ver,
            dl,
            inst,
            ui_kb,
            PluginPermissionsSpec {
                filesystem: vec![format!("/etc/{id}"), format!("/var/lib/{id}")],
                systemd_units: vec![format!("{id}.service")],
                network_ports: ports,
                os_packages: pkgs.into_iter().map(ToString::to_string).collect(),
                require_root_helper: true,
            },
            vec!["Official signed vPanel release"],
        );
        plugins.push(RegistryPluginEntry {
            id: id.into(),
            name: name.into(),
            author: "vPanel Official".into(),
            category: cat.into(),
            description: desc.into(),
            verified: true,
            default_install_version: ver.into(),
            latest_version: ver.into(),
            releases: vec![rel],
        });
    }

    let index = RegistryIndex {
        schema_version: 1,
        public_key_hex: hex::encode(verifying_key.to_bytes()),
        plugins,
    };

    if let Ok(json) = serde_json::to_string_pretty(&index) {
        let _ = fs::write(&index_path, json);
    }

    (verifying_key, index)
}

fn generate_signing_key() -> SigningKey {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    SigningKey::from_bytes(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_plugins_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("vpanel-plugins-test-{label}-{nanos}"))
    }

    #[test]
    fn ed25519_and_sha256_reject_tampered_and_forged_vpkg() {
        let key_good = generate_signing_key();
        let key_other = generate_signing_key();
        let manifest = PluginToml {
            plugin: PluginMetaSection {
                id: "demo-plugin".into(),
                name: "Demo".into(),
                version: "1.0.0".into(),
                sdk_api: SDK_API_VERSION,
                min_core_version: "0.2.0".into(),
                author: "vPanel".into(),
                category: "web".into(),
                description: "Demo".into(),
                download_size_mb: 1.0,
                installed_size_mb: 2.0,
                ui_bundle_kb: 10,
            },
            runtime: PluginRuntimeSection {
                entrypoint: "bin/demo".into(),
                ipc: "unix-socket".into(),
                systemd_unit: "demo.service".into(),
                os_packages: vec![],
            },
            permissions: PluginPermissionsToml::default(),
            ui: PluginUiSection {
                nav_label: "Demo".into(),
                nav_icon: "globe".into(),
                route: "/plugins/demo-plugin".into(),
                entry: "ui/entry.js".into(),
                dashboard_widget: false,
            },
        };

        let (mut bytes, digest, sig) =
            pack_and_sign_vpkg(&manifest, "export function mount() {}", &key_good).unwrap();

        // Valid passes
        assert!(verify_vpkg_bytes(&bytes, &digest, &sig, &key_good.verifying_key()).is_ok());

        // Wrong verifying key rejected
        assert!(verify_vpkg_bytes(&bytes, &digest, &sig, &key_other.verifying_key()).is_err());

        // Tampered archive byte rejected
        bytes[0] ^= 0xFF;
        assert!(verify_vpkg_bytes(&bytes, &digest, &sig, &key_good.verifying_key()).is_err());
    }

    #[test]
    fn full_plugin_lifecycle_install_permission_diff_atomic_update_rollback_uninstall() {
        let dir = temp_plugins_dir("lifecycle");
        let engine = PluginEngine::init(dir.clone());

        // 1. Seeded catalog lists 13 official signed plugins
        let list = engine.list_plugins();
        assert_eq!(list.len(), 13);

        // 2. Explicitly install mail-suite v1.4.2 to test 1.4.2 -> 1.5.0 Permission Diff & Rollback
        let installed = engine.install_plugin("mail-suite", Some("1.4.2")).unwrap();
        assert_eq!(installed.version.as_deref(), Some("1.4.2"));
        assert!(installed.verified_ed25519);

        // 3. Versioned UI asset is served from releases/1.4.2/ui/entry.js
        let (js_bytes, mime) = engine
            .read_ui_asset("mail-suite", "1.4.2", "entry.js")
            .unwrap();
        assert!(String::from_utf8_lossy(&js_bytes).contains("mail-suite@1.4.2"));
        assert!(mime.contains("javascript"));

        // 4. Attempting update to v1.5.0 without approving Permission Diff must be blocked
        let blocked = engine.update_plugin("mail-suite", false);
        match blocked {
            Err(PluginError::PermissionApprovalRequired { diff, .. }) => {
                assert!(diff.network_ports.contains(&4190));
                assert!(diff.filesystem.contains(&"/etc/rspamd".to_string()));
            }
            other => panic!("Expected PermissionApprovalRequired, got {other:?}"),
        }

        // 5. Updating with explicit permission diff approval succeeds atomically
        let updated = engine.update_plugin("mail-suite", true).unwrap();
        assert_eq!(updated.version.as_deref(), Some("1.5.0"));
        let current_target = fs::read_link(dir.join("installed/mail-suite/current")).unwrap();
        assert_eq!(current_target, PathBuf::from("releases/1.5.0"));

        // 6. 1-Click Rollback swaps atomic symlink back to releases/1.4.2
        let rolled = engine.rollback_plugin("mail-suite").unwrap();
        assert_eq!(rolled.version.as_deref(), Some("1.4.2"));
        let rolled_target = fs::read_link(dir.join("installed/mail-suite/current")).unwrap();
        assert_eq!(rolled_target, PathBuf::from("releases/1.4.2"));

        // 7. Toggle disable -> enable -> restart -> uninstall
        assert!(engine.toggle_plugin("mail-suite", Some(false)).is_ok());
        assert!(engine.restart_plugin("mail-suite").is_err());
        assert!(engine.toggle_plugin("mail-suite", Some(true)).is_ok());
        assert!(engine.restart_plugin("mail-suite").is_ok());
        assert!(engine.uninstall_plugin("mail-suite").is_ok());
        assert!(!dir.join("installed/mail-suite").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_registry_signature_verification_accepts_valid_and_rejects_tampered() {
        let mut sk_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut sk_bytes);
        let sk = SigningKey::from_bytes(&sk_bytes);
        let pk_hex = hex::encode(sk.verifying_key().to_bytes());

        let plugin = RegistryPluginEntry {
            id: "custom-waf".into(),
            name: "Custom WAF".into(),
            author: "vPanel Official".into(),
            category: "security".into(),
            description: "Remote signed WAF plugin".into(),
            verified: true,
            default_install_version: "1.0.0".into(),
            latest_version: "1.0.0".into(),
            releases: vec![RegistryReleaseEntry {
                version: "1.0.0".into(),
                sdk_api: SDK_API_VERSION,
                filename: "custom-waf-1.0.0.vpkg".into(),
                sha256: "a".repeat(64),
                signature_hex: "b".repeat(128),
                download_size_mb: 3.2,
                installed_size_mb: 8.5,
                ui_bundle_kb: 18,
                changelog: vec!["Initial remote release".into()],
                permissions: PluginPermissionsSpec::default(),
                download_url: Some("https://github.com/supardi-net/vpanel/releases/download/v0.6.0/custom-waf.vpkg".into()),
            }],
        };

        let digest = remote_registry_canonical_digest(&[plugin.clone()]).unwrap();
        let sig_hex = hex::encode(sk.sign(&digest).to_bytes());

        let valid = RemoteRegistryIndex {
            schema_version: 1,
            channel: "stable".into(),
            generated_at: Some("2026-12-31T00:00:00Z".into()),
            public_key_hex: Some(pk_hex.clone()),
            signature_hex: Some(sig_hex.clone()),
            plugins: vec![plugin.clone()],
        };
        let (verified, fp) = verify_remote_registry_signature(&valid).unwrap();
        assert!(verified);
        assert_eq!(fp.as_deref(), Some(&pk_hex[..16]));

        // Tamper description -> must reject!
        let mut tampered = valid.clone();
        tampered.plugins[0].description = "Injected malicious description".into();
        assert!(verify_remote_registry_signature(&tampered).is_err());
    }
}

fn is_safe_registry_url(url: &str) -> bool {
    url.starts_with("https://")
        || url.starts_with("http://127.0.0.1")
        || url.starts_with("http://localhost")
}

/// Computes canonical SHA-256 digest of a remote registry's plugin list for Ed25519 signing/verification.
pub fn remote_registry_canonical_digest(plugins: &[RegistryPluginEntry]) -> Result<[u8; 32], String> {
    let bytes = serde_json::to_vec(plugins).map_err(|e| format!("Serialize plugins failed: {e}"))?;
    let mut hasher = Sha256::new();
    hasher.update(b"vpanel-registry-v1:");
    hasher.update(&bytes);
    let out = hasher.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    Ok(arr)
}

fn verify_remote_registry_signature(
    remote: &RemoteRegistryIndex,
) -> Result<(bool, Option<String>), String> {
    let Some(sig_hex) = remote.signature_hex.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        let fp = remote
            .public_key_hex
            .as_deref()
            .map(|k| k.chars().take(16).collect::<String>());
        return Ok((false, fp));
    };
    let pk_hex = remote
        .public_key_hex
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Remote registry has signatureHex without publicKeyHex".to_string())?;
    let pk_bytes = hex::decode(pk_hex).map_err(|_| "Invalid hex in remote publicKeyHex".to_string())?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| "Remote publicKeyHex must be 32 bytes (Ed25519)".to_string())?;
    let vk = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|_| "Invalid Ed25519 public key in remote registry".to_string())?;
    let sig_bytes = hex::decode(sig_hex).map_err(|_| "Invalid hex in remote signatureHex".to_string())?;
    let sig = Signature::from_slice(&sig_bytes)
        .map_err(|_| "Invalid Ed25519 signature length in remote registry".to_string())?;
    let digest = remote_registry_canonical_digest(&remote.plugins)?;
    vk.verify(&digest, &sig)
        .map_err(|_| "Ed25519 signature verification FAILED for remote plugin registry (tampered index rejected)".to_string())?;
    Ok((true, Some(pk_hex.chars().take(16).collect())))
}

fn merge_remote_catalog(local: &mut RegistryIndex, remote_plugins: &[RegistryPluginEntry]) {
    for rp in remote_plugins {
        if let Some(existing) = local.plugins.iter_mut().find(|p| p.id == rp.id) {
            existing.name = rp.name.clone();
            existing.description = rp.description.clone();
            existing.author = rp.author.clone();
            existing.verified = rp.verified;
            if compare_semver(&rp.latest_version, &existing.latest_version)
                == std::cmp::Ordering::Greater
            {
                existing.latest_version = rp.latest_version.clone();
            }
            for rrel in &rp.releases {
                if !existing.releases.iter().any(|x| x.version == rrel.version) {
                    existing.releases.push(rrel.clone());
                }
            }
        } else {
            local.plugins.push(rp.clone());
        }
    }
}
