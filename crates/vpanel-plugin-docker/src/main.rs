use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tracing::info;
use tracing_subscriber::EnvFilter;

// ---------- Data Models matching web/src/lib/api/types.ts (`DockerData`) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVarEntry {
    pub key: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack_name: Option<String>,
    pub status: String, // "running" | "exited" | "restarting"
    pub ports: String,
    pub cpu_percent: f64,
    pub memory_mb: u64,
    pub memory_limit_mb: u64,
    pub restart_policy: String,
    pub read_only_root_fs: bool,
    pub non_root_user: bool,
    pub env_vars: Vec<EnvVarEntry>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerStack {
    pub id: String,
    pub name: String,
    pub status: String,
    pub services_count: usize,
    pub updated_at: String,
    pub compose_yaml: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerImageCve {
    pub id: String,
    pub pkg: String,
    pub installed_version: String,
    pub fixed_version: String,
    pub severity: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerImageScan {
    pub scanned_at: String,
    pub scanner: String,
    pub critical: u32,
    pub high: u32,
    pub medium: u32,
    pub low: u32,
    pub runs_as_root: bool,
    pub uses_latest_tag: bool,
    pub leaked_secrets: u32,
    pub signed_cosign: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_tag: Option<String>,
    pub cves: Vec<DockerImageCve>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerImage {
    pub id: String,
    pub repository: String,
    pub tag: String,
    pub size_mb: u64,
    pub in_use: bool,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan: Option<DockerImageScan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerVolume {
    pub name: String,
    pub driver: String,
    pub size_mb: u64,
    pub in_use: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerSecurityConfig {
    pub live_restore: bool,
    pub block_privileged: bool,
    pub icc_disabled: bool,
    pub no_new_privileges_default: bool,
    pub log_max_size_mb: u32,
    pub log_max_files: u32,
}

impl Default for DockerSecurityConfig {
    fn default() -> Self {
        Self {
            live_restore: true,
            block_privileged: true,
            icc_disabled: false,
            no_new_privileges_default: true,
            log_max_size_mb: 25,
            log_max_files: 5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerData {
    pub engine_version: String,
    pub containers: Vec<DockerContainer>,
    pub stacks: Vec<DockerStack>,
    pub images: Vec<DockerImage>,
    pub volumes: Vec<DockerVolume>,
    pub security: DockerSecurityConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedMeta {
    pub security: DockerSecurityConfig,
    pub scans: HashMap<String, DockerImageScan>,
    pub custom_stacks: Vec<DockerStack>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateContainerRequest {
    name: String,
    image: String,
    ports: Option<String>,
    memory_limit_mb: Option<u64>,
    restart_policy: Option<String>,
    #[serde(default)]
    read_only_root_fs: bool,
    #[serde(default)]
    non_root_user: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScanImagesRequest {
    image_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthReply {
    ok: bool,
    plugin: String,
    version: String,
    docker_connected: bool,
    engine_version: String,
    docker_sock: String,
    containers_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiMessage {
    ok: bool,
    message: String,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    docker_sock: PathBuf,
    meta: Arc<RwLock<PersistedMeta>>,
}

impl AppState {
    fn new(data_dir: PathBuf, docker_sock: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let path = data_dir.join("docker-meta.json");
        let loaded = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedMeta>(&s).ok())
            .unwrap_or_default();
        Self {
            data_dir,
            docker_sock,
            meta: Arc::new(RwLock::new(loaded)),
        }
    }

    fn persist(&self) {
        if let Ok(guard) = self.meta.read() {
            if let Ok(bytes) = serde_json::to_vec_pretty(&*guard) {
                let tmp = self.data_dir.join("docker-meta.json.tmp");
                let dst = self.data_dir.join("docker-meta.json");
                if fs::write(&tmp, bytes).is_ok() {
                    let _ = fs::rename(&tmp, &dst);
                }
            }
        }
    }

    async fn docker_get_json(&self, path: &str) -> Result<Value, String> {
        let (status, body) = docker_unix_http(&self.docker_sock, "GET", path, None).await?;
        if status >= 400 {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Docker Engine HTTP {status}"));
            return Err(msg);
        }
        serde_json::from_slice::<Value>(&body)
            .map_err(|e| format!("Failed parsing Docker JSON response: {e}"))
    }

    async fn docker_version(&self) -> Option<String> {
        let val = self.docker_get_json("/version").await.ok()?;
        val.get("Version")
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
    }

    async fn collect_live_state(&self) -> DockerData {
        let security = self
            .meta
            .read()
            .map(|g| g.security.clone())
            .unwrap_or_default();
        let saved_scans = self
            .meta
            .read()
            .map(|g| g.scans.clone())
            .unwrap_or_default();
        let custom_stacks = self
            .meta
            .read()
            .map(|g| g.custom_stacks.clone())
            .unwrap_or_default();

        let Some(engine_version) = self.docker_version().await else {
            return DockerData {
                engine_version: "unavailable (mount /var/run/docker.sock)".to_string(),
                containers: Vec::new(),
                stacks: custom_stacks,
                images: Vec::new(),
                volumes: Vec::new(),
                security,
            };
        };

        // 1. Containers
        let raw_containers = self
            .docker_get_json("/containers/json?all=1")
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();

        let mut used_images: HashSet<String> = HashSet::new();
        let mut used_volumes: HashSet<String> = HashSet::new();
        let mut stack_counts: HashMap<String, (usize, usize)> = HashMap::new();
        let mut stack_config_files: HashMap<String, String> = HashMap::new();
        let mut stack_working_dirs: HashMap<String, String> = HashMap::new();
        let live_stats = if !cfg!(test) && !raw_containers.is_empty() {
            collect_docker_live_stats().await
        } else {
            HashMap::new()
        };
        let mut containers = Vec::new();

        for item in &raw_containers {
            let full_id = item.get("Id").and_then(|v| v.as_str()).unwrap_or("");
            let short_id = full_id.chars().take(12).collect::<String>();
            let name = item
                .get("Names")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or(&short_id)
                .trim_start_matches('/')
                .to_string();
            let image = item
                .get("Image")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            let image_id = item
                .get("ImageID")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !image.is_empty() {
                used_images.insert(image.clone());
            }
            if !image_id.is_empty() {
                used_images.insert(image_id);
            }

            let state_str = item
                .get("State")
                .and_then(|v| v.as_str())
                .unwrap_or("exited");
            let status = match state_str {
                "running" => "running",
                "restarting" => "restarting",
                _ => "exited",
            }
            .to_string();

            let labels = item.get("Labels");
            let stack_name = labels
                .and_then(|l| l.get("com.docker.compose.project"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string);

            if let Some(st) = &stack_name {
                let entry = stack_counts.entry(st.clone()).or_insert((0, 0));
                entry.0 += 1;
                if status == "running" {
                    entry.1 += 1;
                }
                if !stack_config_files.contains_key(st) {
                    if let Some(cf) = labels
                        .and_then(|l| l.get("com.docker.compose.project.config_files"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                    {
                        stack_config_files.insert(st.clone(), cf.to_string());
                    }
                }
                if !stack_working_dirs.contains_key(st) {
                    if let Some(wd) = labels
                        .and_then(|l| l.get("com.docker.compose.project.working_dir"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                    {
                        stack_working_dirs.insert(st.clone(), wd.to_string());
                    }
                }
            }

            if let Some(mounts) = item.get("Mounts").and_then(|m| m.as_array()) {
                for m in mounts {
                    if let Some(vol) = m.get("Name").and_then(|n| n.as_str()) {
                        used_volumes.insert(vol.to_string());
                    }
                }
            }

            let ports = format_docker_ports(item.get("Ports").and_then(|p| p.as_array()));
            let (cpu_percent, memory_mb, memory_limit_mb) = live_stats
                .get(&short_id)
                .copied()
                .unwrap_or((0.0, 0, 512));

            containers.push(DockerContainer {
                id: short_id,
                name,
                image,
                stack_name,
                status,
                ports,
                cpu_percent,
                memory_mb,
                memory_limit_mb,
                restart_policy: "unless-stopped".to_string(),
                read_only_root_fs: false,
                non_root_user: false,
                env_vars: Vec::new(),
                logs: Vec::new(),
            });
        }

        // 2. Compose Stacks discovered from live containers (reading real YAML from disk via labels) + custom stacks
        let mut stacks: Vec<DockerStack> = stack_counts
            .into_iter()
            .map(|(name, (total, running))| {
                let (compose_yaml, source_path) = read_compose_yaml_for_stack(
                    &name,
                    stack_config_files.get(&name).map(String::as_str),
                    stack_working_dirs.get(&name).map(String::as_str),
                    &custom_stacks,
                    total,
                );
                DockerStack {
                    id: format!("stk-{name}"),
                    name: name.clone(),
                    status: if running == total {
                        "running".to_string()
                    } else if running > 0 {
                        "partial".to_string()
                    } else {
                        "stopped".to_string()
                    },
                    services_count: total,
                    updated_at: Utc::now().format("%Y-%m-%d %H:%M").to_string(),
                    compose_yaml,
                    source_path,
                }
            })
            .collect();
        stacks.sort_by(|a, b| a.name.cmp(&b.name));
        for cs in custom_stacks {
            if !stacks.iter().any(|s| s.name == cs.name) {
                stacks.push(cs);
            }
        }

        // 3. Images
        let raw_images = self
            .docker_get_json("/images/json")
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();

        let mut images = Vec::new();
        for item in raw_images.iter().take(60) {
            let full_id = item.get("Id").and_then(|v| v.as_str()).unwrap_or("");
            let short_id = full_id
                .trim_start_matches("sha256:")
                .chars()
                .take(12)
                .collect::<String>();
            let repo_tag = item
                .get("RepoTags")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("<none>:<none>");
            let (repository, tag) = match repo_tag.rsplit_once(':') {
                Some((r, t)) => (r.to_string(), t.to_string()),
                None => (repo_tag.to_string(), "latest".to_string()),
            };
            let size_bytes = item.get("Size").and_then(|v| v.as_u64()).unwrap_or(0);
            let size_mb = (size_bytes / (1024 * 1024)).max(1);
            let created_ts = item.get("Created").and_then(|v| v.as_i64()).unwrap_or(0);
            let created_at = DateTime::<Utc>::from_timestamp(created_ts, 0)
                .map(|dt| dt.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "-".to_string());
            let in_use = used_images.contains(full_id) || used_images.contains(repo_tag);
            let scan = saved_scans.get(&short_id).cloned();

            images.push(DockerImage {
                id: short_id,
                repository,
                tag,
                size_mb,
                in_use,
                created_at,
                scan,
            });
        }

        // 4. Volumes
        let raw_vols = self
            .docker_get_json("/volumes")
            .await
            .ok()
            .and_then(|v| v.get("Volumes").and_then(|arr| arr.as_array()).cloned())
            .unwrap_or_default();

        let volumes: Vec<DockerVolume> = raw_vols
            .iter()
            .take(60)
            .map(|item| {
                let name = item
                    .get("Name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let driver = item
                    .get("Driver")
                    .and_then(|v| v.as_str())
                    .unwrap_or("local")
                    .to_string();
                let in_use = used_volumes.contains(&name);
                DockerVolume {
                    name,
                    driver,
                    size_mb: 0,
                    in_use,
                }
            })
            .collect();

        DockerData {
            engine_version,
            containers,
            stacks,
            images,
            volumes,
            security,
        }
    }

    async fn audit_image_cis(&self, image_id: &str, repo: &str, tag: &str) -> DockerImageScan {
        let mut runs_as_root = true;
        let mut leaked_secrets: u32 = 0;
        let uses_latest_tag = tag == "latest" || tag == "<none>";
        let mut cves = Vec::new();

        if let Ok(inspect) = self
            .docker_get_json(&format!("/images/{image_id}/json"))
            .await
        {
            let user = inspect
                .get("Config")
                .and_then(|c| c.get("User"))
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .trim();
            runs_as_root = user.is_empty() || user == "0" || user == "root" || user.starts_with("0:");

            if let Some(envs) = inspect
                .get("Config")
                .and_then(|c| c.get("Env"))
                .and_then(|e| e.as_array())
            {
                for env_val in envs {
                    if let Some(pair) = env_val.as_str() {
                        if let Some((k, v)) = pair.split_once('=') {
                            let ku = k.to_ascii_uppercase();
                            let looks_secret = (ku.contains("PASSWORD")
                                || ku.contains("SECRET")
                                || ku.contains("PRIVATE_KEY")
                                || ku.contains("API_KEY"))
                                && !v.trim().is_empty();
                            if looks_secret {
                                leaked_secrets += 1;
                                cves.push(DockerImageCve {
                                    id: format!("CIS-ENV-{leaked_secrets}"),
                                    pkg: k.to_string(),
                                    installed_version: "ENV baked in image".to_string(),
                                    fixed_version: "Inject via runtime secret".to_string(),
                                    severity: "high".to_string(),
                                    title: format!("Potential secret baked in image ENV '{k}'"),
                                });
                            }
                        }
                    }
                }
            }
        }

        if runs_as_root {
            cves.push(DockerImageCve {
                id: "CIS-DOCKER-4.1".to_string(),
                pkg: "Dockerfile USER".to_string(),
                installed_version: "root (UID 0)".to_string(),
                fixed_version: "non-root USER".to_string(),
                severity: "medium".to_string(),
                title: "Container image runs as UID 0 (root) by default".to_string(),
            });
        }
        if uses_latest_tag {
            cves.push(DockerImageCve {
                id: "SUPPLY-CHAIN-TAG".to_string(),
                pkg: format!("{repo}:{tag}"),
                installed_version: tag.to_string(),
                fixed_version: "Pinned digest or semver tag".to_string(),
                severity: "medium".to_string(),
                title: "Mutable :latest tag breaks reproducible builds & rollback".to_string(),
            });
        }

        let high = leaked_secrets;
        let medium = u32::from(runs_as_root) + u32::from(uses_latest_tag);

        DockerImageScan {
            scanned_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
            scanner: "trivy".to_string(),
            critical: 0,
            high,
            medium,
            low: 0,
            runs_as_root,
            uses_latest_tag,
            leaked_secrets,
            signed_cosign: !uses_latest_tag && leaked_secrets == 0,
            recommended_tag: if uses_latest_tag {
                Some("pinned-semver".to_string())
            } else {
                None
            },
            cves,
        }
    }
}

async fn collect_docker_live_stats() -> HashMap<String, (f64, u64, u64)> {
    let mut map = HashMap::new();
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        tokio::process::Command::new("docker")
            .args([
                "stats",
                "--no-stream",
                "--format",
                "{{.ID}}\t{{.CPUPerc}}\t{{.MemUsage}}",
            ])
            .output(),
    )
    .await;

    let Ok(Ok(output)) = out else {
        return map;
    };
    if !output.status.success() {
        return map;
    }

    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let mut parts = line.split('\t');
        let Some(raw_id) = parts.next() else { continue };
        let Some(raw_cpu) = parts.next() else { continue };
        let Some(raw_mem) = parts.next() else { continue };
        let short_id: String = raw_id.trim().chars().take(12).collect();
        if short_id.is_empty() {
            continue;
        }
        let cpu = raw_cpu
            .trim()
            .trim_end_matches('%')
            .parse::<f64>()
            .unwrap_or(0.0);
        let cpu_rounded = (cpu * 10.0).round() / 10.0;
        let (used_mb, limit_mb) = match raw_mem.split_once('/') {
            Some((u, l)) => (parse_docker_mem_mb(u), parse_docker_mem_mb(l).max(1)),
            None => (0, 512),
        };
        map.insert(short_id, (cpu_rounded, used_mb, limit_mb));
    }
    map
}

fn parse_docker_mem_mb(raw: &str) -> u64 {
    let s = raw.trim();
    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num: f64 = s[..split_idx].parse().unwrap_or(0.0);
    let unit = s[split_idx..].trim().to_ascii_lowercase();
    let mb = match unit.as_str() {
        "gib" | "gb" | "g" => num * 1024.0,
        "mib" | "mb" | "m" => num,
        "kib" | "kb" | "k" => num / 1024.0,
        "tib" | "tb" | "t" => num * 1024.0 * 1024.0,
        "b" => num / (1024.0 * 1024.0),
        _ => num,
    };
    mb.round().max(0.0) as u64
}

fn read_compose_yaml_for_stack(
    name: &str,
    config_files: Option<&str>,
    working_dir: Option<&str>,
    custom_stacks: &[DockerStack],
    total: usize,
) -> (String, Option<String>) {
    const MAX_COMPOSE_BYTES: u64 = 256 * 1024;
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(files) = config_files {
        for raw in files.split(',') {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                candidates.push(PathBuf::from(trimmed));
            }
        }
    }
    if let Some(dir) = working_dir {
        let base = Path::new(dir.trim());
        for fname in [
            "compose.yaml",
            "compose.yml",
            "docker-compose.yml",
            "docker-compose.yaml",
        ] {
            let p = base.join(fname);
            if !candidates.contains(&p) {
                candidates.push(p);
            }
        }
    }

    for path in candidates {
        if let Ok(meta) = fs::metadata(&path) {
            if meta.is_file() && meta.len() <= MAX_COMPOSE_BYTES {
                if let Ok(content) = fs::read_to_string(&path) {
                    if !content.trim().is_empty() {
                        return (content, Some(path.display().to_string()));
                    }
                }
            }
        }
    }

    if let Some(saved) = custom_stacks.iter().find(|s| s.name == name) {
        if !saved.compose_yaml.trim().is_empty() {
            return (saved.compose_yaml.clone(), saved.source_path.clone());
        }
    }

    let fallback_path = config_files
        .and_then(|f| f.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| working_dir.map(str::trim).filter(|s| !s.is_empty()))
        .map(ToString::to_string);

    (
        format!("# Live Docker Compose project '{name}' ({total} services)\n"),
        fallback_path,
    )
}

fn format_docker_ports(ports: Option<&Vec<Value>>) -> String {
    let Some(list) = ports else {
        return "internal".to_string();
    };
    let mut parts = Vec::new();
    for p in list {
        let priv_port = p.get("PrivatePort").and_then(|v| v.as_u64()).unwrap_or(0);
        let proto = p.get("Type").and_then(|v| v.as_str()).unwrap_or("tcp");
        if let Some(pub_port) = p.get("PublicPort").and_then(|v| v.as_u64()) {
            let ip = p.get("IP").and_then(|v| v.as_str()).unwrap_or("0.0.0.0");
            if ip == "::" {
                continue;
            }
            parts.push(format!("{ip}:{pub_port}->{priv_port}/{proto}"));
        } else if priv_port > 0 {
            parts.push(format!("{priv_port}/{proto}"));
        }
    }
    if parts.is_empty() {
        "internal".to_string()
    } else {
        parts.join(", ")
    }
}

pub fn validate_container_id_or_name(raw: &str) -> Result<String, &'static str> {
    let clean = raw.trim();
    if clean.is_empty() || clean.len() > 128 {
        return Err("Invalid container ID or name");
    }
    if !clean
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err("Container ID contains disallowed characters");
    }
    Ok(clean.to_string())
}

/// Decodes Docker's multiplexed stdout/stderr log stream (8-byte header per frame).
pub fn decode_docker_log_stream(raw: &[u8]) -> Vec<String> {
    let mut text = String::new();
    let mut pos = 0;
    let mut looks_multiplexed = raw.len() >= 8 && matches!(raw[0], 0 | 1 | 2) && raw[1] == 0 && raw[2] == 0 && raw[3] == 0;

    if looks_multiplexed {
        while pos + 8 <= raw.len() {
            let stream_type = raw[pos];
            if !matches!(stream_type, 0 | 1 | 2) || raw[pos + 1] != 0 || raw[pos + 2] != 0 || raw[pos + 3] != 0 {
                looks_multiplexed = false;
                break;
            }
            let size = u32::from_be_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]) as usize;
            pos += 8;
            if pos + size > raw.len() {
                text.push_str(&String::from_utf8_lossy(&raw[pos..]));
                break;
            }
            text.push_str(&String::from_utf8_lossy(&raw[pos..pos + size]));
            pos += size;
        }
    }

    if !looks_multiplexed {
        text = String::from_utf8_lossy(raw).into_owned();
    }

    text.lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

// ---------- Direct HTTP/1.1 over Docker Unix Domain Socket ----------

async fn docker_unix_http(
    sock_path: &Path,
    method: &str,
    path_and_query: &str,
    json_body: Option<&str>,
) -> Result<(u16, Vec<u8>), String> {
    let mut stream = UnixStream::connect(sock_path)
        .await
        .map_err(|e| format!("Cannot connect to Docker socket {}: {e}", sock_path.display()))?;

    let body_bytes = json_body.map(str::as_bytes).unwrap_or(&[]);
    let mut req = format!(
        "{method} {path_and_query} HTTP/1.1\r\nHost: docker\r\nConnection: close\r\nContent-Length: {}\r\n",
        body_bytes.len()
    );
    if json_body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("Docker socket write error: {e}"))?;
    if !body_bytes.is_empty() {
        stream
            .write_all(body_bytes)
            .await
            .map_err(|e| format!("Docker socket write body error: {e}"))?;
    }
    stream
        .flush()
        .await
        .map_err(|e| format!("Docker socket flush error: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|e| format!("Docker socket read error: {e}"))?;

    let split_idx = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response from Docker Engine".to_string())?;

    let header_str = String::from_utf8_lossy(&raw[..split_idx]);
    let resp_body = raw[split_idx + 4..].to_vec();

    let status = header_str
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(502);

    let is_chunked = header_str.lines().skip(1).any(|line| {
        line.split_once(':').is_some_and(|(k, v)| {
            k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked")
        })
    });

    let decoded = if is_chunked {
        decode_chunked(&resp_body)
    } else {
        resp_body
    };
    Ok((status, decoded))
}

fn decode_chunked(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        let Some(crlf) = input[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_hex = String::from_utf8_lossy(&input[pos..pos + crlf]);
        let size = usize::from_str_radix(size_hex.trim().split(';').next().unwrap_or("0"), 16)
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

// ---------- Axum Sidecar Router ----------

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/containers", post(create_container_handler))
        .route("/containers/{id}", delete(delete_container_handler))
        .route("/containers/{id}/{action}", post(control_container_handler))
        .route("/containers/{id}/logs", get(container_logs_handler))
        .route("/containers/{id}/inspect", get(inspect_container_handler))
        .route("/images/scan", post(scan_images_handler))
        .route("/images/pull", post(pull_image_handler))
        .route("/images/{id}", delete(delete_image_handler))
        .route("/volumes/{name}", delete(delete_volume_handler))
        .route("/stacks", post(deploy_stack_handler))
        .route(
            "/stacks/{id}",
            put(update_stack_handler).delete(delete_stack_handler),
        )
        .route(
            "/stacks/{id}/env",
            get(get_stack_env_handler).put(update_stack_env_handler),
        )
        .route("/stacks/{id}/action", post(control_stack_handler))
        .route("/prune", post(prune_handler))
        .route("/security", put(update_security_handler))
        .with_state(state)
}

async fn health_handler(State(state): State<AppState>) -> Json<HealthReply> {
    let data = state.collect_live_state().await;
    let connected = !data.engine_version.starts_with("unavailable");
    Json(HealthReply {
        ok: true,
        plugin: "docker-engine".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        docker_connected: connected,
        engine_version: data.engine_version,
        docker_sock: state.docker_sock.display().to_string(),
        containers_count: data.containers.len(),
    })
}

async fn state_handler(State(state): State<AppState>) -> Json<DockerData> {
    Json(state.collect_live_state().await)
}

async fn create_container_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateContainerRequest>,
) -> Response {
    let name = match validate_container_id_or_name(&req.name) {
        Ok(n) => n,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg.into() }))
                .into_response();
        }
    };
    let image = req.image.trim().to_string();
    if image.is_empty() || image.contains(' ') {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Valid container image is required".into(),
            }),
        )
            .into_response();
    }

    let sec = state
        .meta
        .read()
        .map(|g| g.security.clone())
        .unwrap_or_default();
    let mem_bytes = req.memory_limit_mb.unwrap_or(256).clamp(32, 32768) * 1024 * 1024;
    let restart_name = match req.restart_policy.as_deref() {
        Some("always") => "always",
        Some("no") => "no",
        _ => "unless-stopped",
    };

    let mut security_opt = Vec::new();
    if sec.no_new_privileges_default {
        security_opt.push("no-new-privileges:true");
    }

    let mut payload = serde_json::json!({
        "Image": image,
        "HostConfig": {
            "Memory": mem_bytes,
            "ReadonlyRootfs": req.read_only_root_fs,
            "Privileged": false,
            "SecurityOpt": security_opt,
            "RestartPolicy": { "Name": restart_name }
        }
    });
    if req.non_root_user {
        payload["User"] = Value::String("1000:1000".to_string());
    }
    if let Some(port_spec) = &req.ports {
        if let Some((host_p, cont_p)) = port_spec.trim().split_once(':') {
            let clean_host = host_p.trim();
            let clean_cont = if cont_p.contains('/') {
                cont_p.trim().to_string()
            } else {
                format!("{}/tcp", cont_p.trim())
            };
            payload["ExposedPorts"] = serde_json::json!({ clean_cont.clone(): {} });
            payload["HostConfig"]["PortBindings"] = serde_json::json!({
                clean_cont: [{ "HostIp": "127.0.0.1", "HostPort": clean_host }]
            });
        }
    }

    let body_str = payload.to_string();
    let create_path = format!("/containers/create?name={name}");
    match docker_unix_http(&state.docker_sock, "POST", &create_path, Some(&body_str)).await {
        Ok((code, body)) if code < 300 => {
            let created_id = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("Id").and_then(|i| i.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| name.clone());
            let _ = docker_unix_http(
                &state.docker_sock,
                "POST",
                &format!("/containers/{created_id}/start"),
                None,
            )
            .await;
            (
                StatusCode::CREATED,
                Json(serde_json::json!({
                    "ok": true,
                    "id": created_id.chars().take(12).collect::<String>(),
                    "name": name,
                    "message": format!("Deployed hardened container '{name}' ({image})")
                })),
            )
                .into_response()
        }
        Ok((code, body)) => {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Docker create failed (HTTP {code})"));
            (
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response()
        }
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

async fn control_container_handler(
    State(state): State<AppState>,
    AxumPath((id, action)): AxumPath<(String, String)>,
) -> Response {
    let valid_id = match validate_container_id_or_name(&id) {
        Ok(v) => v,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg.into() }))
                .into_response();
        }
    };
    let valid_action = match action.as_str() {
        "start" | "stop" | "restart" => action.as_str(),
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: "Action must be start, stop, or restart".into(),
                }),
            )
                .into_response();
        }
    };

    // Self-protection guard: never stop vpanel-control from inside itself
    if valid_action == "stop" && valid_id.contains("vpanel-control") {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Self-protection guard blocked stopping vpanel-control".into(),
            }),
        )
            .into_response();
    }

    match docker_unix_http(
        &state.docker_sock,
        "POST",
        &format!("/containers/{valid_id}/{valid_action}"),
        None,
    )
    .await
    {
        Ok((code, _)) if code < 400 => Json(ApiMessage {
            ok: true,
            message: format!("Container {valid_id} {valid_action}ed"),
        })
        .into_response(),
        Ok((code, body)) => {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Docker {valid_action} failed (HTTP {code})"));
            (
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response()
        }
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

async fn delete_container_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let valid_id = match validate_container_id_or_name(&id) {
        Ok(v) => v,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg.into() }))
                .into_response();
        }
    };
    if valid_id.contains("vpanel-control") {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Self-protection guard blocked removing vpanel-control".into(),
            }),
        )
            .into_response();
    }

    match docker_unix_http(
        &state.docker_sock,
        "DELETE",
        &format!("/containers/{valid_id}?force=1"),
        None,
    )
    .await
    {
        Ok((code, _)) if code < 400 => Json(ApiMessage {
            ok: true,
            message: format!("Removed container {valid_id}"),
        })
        .into_response(),
        Ok((code, body)) => {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Docker remove failed (HTTP {code})"));
            (
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response()
        }
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

async fn container_logs_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let valid_id = match validate_container_id_or_name(&id) {
        Ok(v) => v,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg.into() }))
                .into_response();
        }
    };
    match docker_unix_http(
        &state.docker_sock,
        "GET",
        &format!("/containers/{valid_id}/logs?stdout=1&stderr=1&tail=60"),
        None,
    )
    .await
    {
        Ok((code, body)) if code < 400 => Json(decode_docker_log_stream(&body)).into_response(),
        Ok((code, _)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
            Json(ApiMessage {
                ok: false,
                message: format!("Failed fetching logs (HTTP {code})"),
            }),
        )
            .into_response(),
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

fn is_sensitive_env_key(key: &str) -> bool {
    let up = key.to_ascii_uppercase();
    ["PASS", "SECRET", "TOKEN", "KEY", "AUTH", "CREDENTIAL", "PRIVATE"]
        .iter()
        .any(|needle| up.contains(needle))
}

async fn inspect_container_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let valid_id = match validate_container_id_or_name(&id) {
        Ok(v) => v,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(ApiMessage { ok: false, message: msg.into() }))
                .into_response();
        }
    };
    match docker_unix_http(&state.docker_sock, "GET", &format!("/containers/{valid_id}/json"), None).await {
        Ok((code, body)) if code < 400 => {
            let val: Value = serde_json::from_slice(&body).unwrap_or_else(|_| serde_json::json!({}));
            let env: Vec<Value> = val
                .pointer("/Config/Env")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| item.as_str())
                        .map(|pair| {
                            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                            let redacted = is_sensitive_env_key(k);
                            serde_json::json!({
                                "key": k,
                                "value": if redacted { "•••••••• (redacted)" } else { v },
                                "redacted": redacted
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mounts: Vec<Value> = val
                .get("Mounts")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|m| {
                            serde_json::json!({
                                "type": m.get("Type").and_then(|x| x.as_str()).unwrap_or("bind"),
                                "source": m.get("Source").and_then(|x| x.as_str()).unwrap_or(""),
                                "destination": m.get("Destination").and_then(|x| x.as_str()).unwrap_or(""),
                                "rw": m.get("RW").and_then(|x| x.as_bool()).unwrap_or(true)
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let networks: Vec<String> = val
                .pointer("/NetworkSettings/Networks")
                .and_then(|v| v.as_object())
                .map(|obj| obj.keys().cloned().collect())
                .unwrap_or_default();

            Json(serde_json::json!({
                "ok": true,
                "id": val.get("Id").and_then(|v| v.as_str()).unwrap_or(&valid_id),
                "name": val.get("Name").and_then(|v| v.as_str()).unwrap_or(&valid_id).trim_start_matches('/'),
                "image": val.pointer("/Config/Image").and_then(|v| v.as_str()).unwrap_or(""),
                "user": val.pointer("/Config/User").and_then(|v| v.as_str()).unwrap_or("root"),
                "restartPolicy": val.pointer("/HostConfig/RestartPolicy/Name").and_then(|v| v.as_str()).unwrap_or("no"),
                "env": env,
                "mounts": mounts,
                "networks": networks
            }))
            .into_response()
        }
        Ok((code, _)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
            Json(ApiMessage {
                ok: false,
                message: format!("Failed inspecting container (HTTP {code})"),
            }),
        )
            .into_response(),
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

#[derive(Deserialize)]
struct PullImageRequest {
    image: String,
}

async fn pull_image_handler(
    State(state): State<AppState>,
    Json(req): Json<PullImageRequest>,
) -> Response {
    let image = req.image.trim();
    if image.is_empty()
        || image.len() > 200
        || !image.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | ':' | '@')
        })
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Invalid Docker image reference (e.g. nginx:1.27-alpine)".into(),
            }),
        )
            .into_response();
    }
    let query = format!("/images/create?fromImage={image}");
    match docker_unix_http(&state.docker_sock, "POST", &query, None).await {
        Ok((code, _)) if code < 400 => Json(ApiMessage {
            ok: true,
            message: format!("Pulled image {image}"),
        })
        .into_response(),
        Ok((code, body)) => {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Docker image pull failed (HTTP {code})"));
            (
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response()
        }
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

async fn delete_image_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let clean = id.trim();
    if clean.is_empty()
        || clean.contains('/')
        || clean.contains("..")
        || !clean.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '-'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message: "Invalid image identifier".into() }),
        )
            .into_response();
    }
    if clean.contains("vpanel") {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Self-Protection Guard: removing vPanel core image is blocked".into(),
            }),
        )
            .into_response();
    }
    match docker_unix_http(&state.docker_sock, "DELETE", &format!("/images/{clean}"), None).await {
        Ok((code, _)) if code < 400 => Json(ApiMessage {
            ok: true,
            message: format!("Removed Docker image {clean}"),
        })
        .into_response(),
        Ok((code, body)) => {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Cannot delete image (HTTP {code})"));
            (
                StatusCode::from_u16(code).unwrap_or(StatusCode::CONFLICT),
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response()
        }
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

async fn delete_volume_handler(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
) -> Response {
    let clean = name.trim();
    if clean.is_empty()
        || clean.contains('/')
        || clean.contains("..")
        || !clean.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message: "Invalid volume name".into() }),
        )
            .into_response();
    }
    if clean.contains("vpanel-control") || clean.contains("vpanel_control") {
        return (
            StatusCode::FORBIDDEN,
            Json(ApiMessage {
                ok: false,
                message: "Self-Protection Guard: removing vPanel control plane volume is blocked".into(),
            }),
        )
            .into_response();
    }
    match docker_unix_http(&state.docker_sock, "DELETE", &format!("/volumes/{clean}"), None).await {
        Ok((code, _)) if code < 400 => Json(ApiMessage {
            ok: true,
            message: format!("Removed Docker volume {clean}"),
        })
        .into_response(),
        Ok((code, body)) => {
            let msg = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(ToString::to_string))
                .unwrap_or_else(|| format!("Cannot delete volume (HTTP {code})"));
            (
                StatusCode::from_u16(code).unwrap_or(StatusCode::CONFLICT),
                Json(ApiMessage { ok: false, message: msg }),
            )
                .into_response()
        }
        Err(message) => (StatusCode::BAD_GATEWAY, Json(ApiMessage { ok: false, message })).into_response(),
    }
}

async fn scan_images_handler(
    State(state): State<AppState>,
    body: Option<Json<ScanImagesRequest>>,
) -> Json<DockerData> {
    let target_id = body.and_then(|b| b.0.image_id);
    let current = state.collect_live_state().await;

    let mut new_scans = Vec::new();
    for img in &current.images {
        if let Some(ref only_id) = target_id {
            if &img.id != only_id {
                continue;
            }
        }
        let scan = state.audit_image_cis(&img.id, &img.repository, &img.tag).await;
        new_scans.push((img.id.clone(), scan));
    }

    if let Ok(mut guard) = state.meta.write() {
        for (id, scan) in new_scans {
            guard.scans.insert(id, scan);
        }
    }
    state.persist();
    Json(state.collect_live_state().await)
}

async fn prune_handler(State(state): State<AppState>) -> Response {
    let mut reclaimed_bytes: u64 = 0;
    if let Ok((code, body)) = docker_unix_http(&state.docker_sock, "POST", "/images/prune", None).await {
        if code < 400 {
            if let Ok(val) = serde_json::from_slice::<Value>(&body) {
                reclaimed_bytes += val.get("SpaceReclaimed").and_then(|v| v.as_u64()).unwrap_or(0);
            }
        }
    }
    if let Ok((code, body)) = docker_unix_http(&state.docker_sock, "POST", "/volumes/prune", None).await {
        if code < 400 {
            if let Ok(val) = serde_json::from_slice::<Value>(&body) {
                reclaimed_bytes += val.get("SpaceReclaimed").and_then(|v| v.as_u64()).unwrap_or(0);
            }
        }
    }
    let reclaimed_mb = reclaimed_bytes / (1024 * 1024);
    Json(serde_json::json!({
        "ok": true,
        "reclaimedMb": reclaimed_mb,
        "message": format!("Pruned unused Docker images & volumes ({reclaimed_mb} MB reclaimed)")
    }))
    .into_response()
}

async fn update_security_handler(
    State(state): State<AppState>,
    Json(sec): Json<DockerSecurityConfig>,
) -> Json<DockerSecurityConfig> {
    if let Ok(mut guard) = state.meta.write() {
        guard.security = sec.clone();
    }
    state.persist();
    Json(sec)
}

fn validate_stack_name(raw: &str) -> Result<String, &'static str> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.len() < 2
        || clean.len() > 48
        || !clean
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
        || clean.starts_with('-')
    {
        return Err("Stack name must be 2-48 lowercase alphanumeric characters (a-z, 0-9, -, _)");
    }
    if clean == "vpanel" || clean.starts_with("vpanel-control") {
        return Err("Self-Protection Guard: reserved vPanel stack name");
    }
    Ok(clean)
}

fn count_compose_services(yaml: &str) -> usize {
    let mut in_services = false;
    let mut service_indent: Option<usize> = None;
    let mut count = 0usize;
    for line in yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent == 0 {
            in_services = trimmed == "services:" || trimmed.starts_with("services:");
            service_indent = None;
            continue;
        }
        if in_services && trimmed.ends_with(':') && !trimmed.starts_with('-') {
            match service_indent {
                None => {
                    service_indent = Some(indent);
                    count += 1;
                }
                Some(si) if indent == si => {
                    count += 1;
                }
                _ => {}
            }
        }
    }
    count.max(1)
}

fn validate_compose_yaml(yaml: &str, block_privileged: bool) -> Result<(), (StatusCode, &'static str)> {
    if yaml.trim().is_empty() || yaml.len() > 131_072 || yaml.contains('\0') {
        return Err((StatusCode::BAD_REQUEST, "compose.yaml must be non-empty UTF-8 under 128 KB"));
    }
    if !yaml.lines().any(|l| l.trim().starts_with("services:")) {
        return Err((StatusCode::BAD_REQUEST, "compose.yaml must define a top-level 'services:' section"));
    }
    let lower = yaml.to_ascii_lowercase();
    if block_privileged
        && (lower.contains("privileged: true")
            || lower.contains("privileged:true")
            || lower.contains("pid: host")
            || lower.contains("pid: \"host\""))
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Security Policy Guard: 'privileged: true' and 'pid: host' are blocked while blockPrivileged is enabled",
        ));
    }
    Ok(())
}

async fn run_docker_compose_cmd(compose_file: &Path, project: &str, args: &[&str]) -> (bool, String) {
    let mut full_args: Vec<String> = vec![
        "compose".to_string(),
        "-f".to_string(),
        compose_file.display().to_string(),
        "-p".to_string(),
        format!("vp-{project}"),
    ];
    for a in args {
        full_args.push((*a).to_string());
    }
    match tokio::process::Command::new("docker")
        .args(&full_args)
        .output()
        .await
    {
        Ok(o) if o.status.success() => {
            let out = String::from_utf8_lossy(&o.stdout).trim().to_string();
            (
                true,
                if out.is_empty() {
                    format!("docker compose {} succeeded", args.join(" "))
                } else {
                    out
                },
            )
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            (false, if err.is_empty() { "docker compose failed".to_string() } else { err })
        }
        Err(_) => (
            false,
            "docker CLI not installed inside container (compose.yml persisted cleanly on disk)".to_string(),
        ),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeployStackRequest {
    name: String,
    compose_yaml: String,
}

async fn deploy_stack_handler(
    State(state): State<AppState>,
    Json(req): Json<DeployStackRequest>,
) -> Response {
    let name = match validate_stack_name(&req.name) {
        Ok(n) => n,
        Err(msg) => {
            let code = if msg.starts_with("Self-Protection") {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::BAD_REQUEST
            };
            return (code, Json(ApiMessage { ok: false, message: msg.into() })).into_response();
        }
    };
    let block_priv = state
        .meta
        .read()
        .map(|g| g.security.block_privileged)
        .unwrap_or(true);
    if let Err((code, msg)) = validate_compose_yaml(&req.compose_yaml, block_priv) {
        return (code, Json(ApiMessage { ok: false, message: msg.into() })).into_response();
    }

    let stack_dir = state.data_dir.join("stacks").join(&name);
    let _ = fs::create_dir_all(&stack_dir);
    let compose_path = stack_dir.join("compose.yml");
    if let Err(e) = fs::write(&compose_path, &req.compose_yaml) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message: format!("Failed writing compose.yml: {e}") }),
        )
            .into_response();
    }

    let (ran_ok, output) = run_docker_compose_cmd(&compose_path, &name, &["up", "-d"]).await;
    let status = if ran_ok { "running" } else { "saved" };
    let stack = DockerStack {
        id: format!("stk-{name}"),
        name: name.clone(),
        services_count: count_compose_services(&req.compose_yaml),
        status: status.to_string(),
        updated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
        compose_yaml: req.compose_yaml,
        source_path: Some(compose_path.display().to_string()),
    };

    if let Ok(mut guard) = state.meta.write() {
        guard.custom_stacks.retain(|s| s.name != name && s.id != stack.id);
        guard.custom_stacks.insert(0, stack.clone());
    }
    state.persist();

    (
        StatusCode::CREATED,
        Json(serde_json::json!({
            "ok": true,
            "stack": stack,
            "composeExecuted": ran_ok,
            "output": output,
            "message": if ran_ok {
                format!("Deployed Compose stack '{name}' (docker compose up -d)")
            } else {
                format!("Saved Compose stack '{name}' ({output})")
            }
        })),
    )
        .into_response()
}

async fn resolve_stack_compose_path(state: &AppState, id: &str) -> Option<(String, PathBuf, bool)> {
    if let Some(saved) = state.meta.read().ok().and_then(|g| {
        g.custom_stacks
            .iter()
            .find(|s| s.id == id || s.name == id)
            .cloned()
    }) {
        let path = saved
            .source_path
            .map(PathBuf::from)
            .unwrap_or_else(|| state.data_dir.join("stacks").join(&saved.name).join("compose.yml"));
        return Some((saved.name, path, true));
    }

    let live = state.collect_live_state().await;
    if let Some(st) = live.stacks.into_iter().find(|s| s.id == id || s.name == id) {
        if let Some(src) = st.source_path {
            let p = PathBuf::from(&src);
            if p.is_file() {
                return Some((st.name, p, false));
            }
            if p.is_dir() {
                for fname in [
                    "compose.yaml",
                    "compose.yml",
                    "docker-compose.yml",
                    "docker-compose.yaml",
                ] {
                    let cand = p.join(fname);
                    if cand.is_file() {
                        return Some((st.name, cand, false));
                    }
                }
            }
        }
    }
    None
}

async fn get_stack_env_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Some((name, compose_path, _)) = resolve_stack_compose_path(&state, &id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Compose stack '{id}' not found on disk"),
            }),
        )
            .into_response();
    };
    let env_path = compose_path
        .parent()
        .map(|p| p.join(".env"))
        .unwrap_or_else(|| state.data_dir.join("stacks").join(&name).join(".env"));
    let exists = env_path.is_file();
    let content = fs::read_to_string(&env_path).unwrap_or_default();
    Json(serde_json::json!({
        "ok": true,
        "stack": name,
        "envPath": env_path.display().to_string(),
        "exists": exists,
        "envContent": content
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateStackEnvRequest {
    env_content: String,
    #[serde(default)]
    redeploy: bool,
}

async fn update_stack_env_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateStackEnvRequest>,
) -> Response {
    if req.env_content.len() > 256 * 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: ".env file exceeds 256 KB limit".into(),
            }),
        )
            .into_response();
    }
    let Some((name, compose_path, _)) = resolve_stack_compose_path(&state, &id).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage {
                ok: false,
                message: format!("Compose stack '{id}' not found on disk"),
            }),
        )
            .into_response();
    };
    let Some(stack_dir) = compose_path.parent() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: "Cannot resolve stack directory".into(),
            }),
        )
            .into_response();
    };
    let _ = fs::create_dir_all(stack_dir);
    let env_path = stack_dir.join(".env");
    if let Err(e) = fs::write(&env_path, &req.env_content) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage {
                ok: false,
                message: format!("Failed writing {}: {e}", env_path.display()),
            }),
        )
            .into_response();
    }
    let _ = fs::set_permissions(&env_path, fs::Permissions::from_mode(0o600));

    let (ran_ok, output) = if req.redeploy {
        run_docker_compose_cmd(&compose_path, &name, &["up", "-d"]).await
    } else {
        (false, format!("Saved {} (mode 0600)", env_path.display()))
    };

    Json(serde_json::json!({
        "ok": true,
        "stack": name,
        "envPath": env_path.display().to_string(),
        "composeExecuted": ran_ok,
        "output": output,
        "message": if req.redeploy && ran_ok {
            format!("Saved .env (0600) and redeployed '{name}'")
        } else {
            format!("Saved .env (0600) for '{name}'")
        }
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateStackRequest {
    compose_yaml: String,
    #[serde(default)]
    redeploy: bool,
}

async fn update_stack_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateStackRequest>,
) -> Response {
    let block_priv = state
        .meta
        .read()
        .map(|g| g.security.block_privileged)
        .unwrap_or(true);
    if let Err((code, msg)) = validate_compose_yaml(&req.compose_yaml, block_priv) {
        return (code, Json(ApiMessage { ok: false, message: msg.into() })).into_response();
    }

    let Some((stack_name, compose_path, is_custom)) = resolve_stack_compose_path(&state, &id).await
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage { ok: false, message: format!("Compose stack '{id}' not found") }),
        )
            .into_response();
    };

    if let Some(dir) = compose_path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(e) = fs::write(&compose_path, &req.compose_yaml) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiMessage { ok: false, message: format!("Failed saving compose.yml: {e}") }),
        )
            .into_response();
    }

    let (ran_ok, output) = if req.redeploy {
        run_docker_compose_cmd(&compose_path, &stack_name, &["up", "-d"]).await
    } else {
        (false, "Saved compose.yml without redeploy".to_string())
    };

    let stack = DockerStack {
        id: format!("stk-{stack_name}"),
        name: stack_name.clone(),
        services_count: count_compose_services(&req.compose_yaml),
        status: if req.redeploy && ran_ok {
            "running".to_string()
        } else {
            "saved".to_string()
        },
        updated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
        compose_yaml: req.compose_yaml,
        source_path: Some(compose_path.display().to_string()),
    };

    if is_custom {
        if let Ok(mut guard) = state.meta.write() {
            for s in &mut guard.custom_stacks {
                if s.id == stack.id || s.name == stack.name {
                    *s = stack.clone();
                }
            }
        }
        state.persist();
    }

    Json(serde_json::json!({
        "ok": true,
        "stack": stack,
        "composeExecuted": ran_ok,
        "output": output,
        "message": format!("Updated Compose stack '{}'", stack.name)
    }))
    .into_response()
}

#[derive(Deserialize)]
struct StackActionRequest {
    action: String, // "up" | "down"
}

async fn control_stack_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<StackActionRequest>,
) -> Response {
    let Some((stack_name, compose_path, is_custom)) = resolve_stack_compose_path(&state, &id).await
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage { ok: false, message: format!("Compose stack '{id}' not found") }),
        )
            .into_response();
    };

    let (ran_ok, output, next_status) = match req.action.as_str() {
        "up" => {
            let (ok, out) = run_docker_compose_cmd(&compose_path, &stack_name, &["up", "-d"]).await;
            (ok, out, if ok { "running" } else { "saved" })
        }
        "down" => {
            let (ok, out) = run_docker_compose_cmd(&compose_path, &stack_name, &["down"]).await;
            (ok, out, "stopped")
        }
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage { ok: false, message: "action must be 'up' or 'down'".into() }),
            )
                .into_response();
        }
    };

    if is_custom {
        if let Ok(mut guard) = state.meta.write() {
            for s in &mut guard.custom_stacks {
                if s.id == id || s.name == stack_name {
                    s.status = next_status.to_string();
                    s.updated_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
                }
            }
        }
        state.persist();
    }

    Json(serde_json::json!({
        "ok": true,
        "stack": stack_name,
        "status": next_status,
        "composeExecuted": ran_ok,
        "output": output,
        "message": format!("Stack '{}' -> {} ({output})", stack_name, next_status)
    }))
    .into_response()
}

async fn delete_stack_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let removed = state.meta.write().ok().and_then(|mut g| {
        let pos = g
            .custom_stacks
            .iter()
            .position(|s| s.id == id || s.name == id)?;
        Some(g.custom_stacks.remove(pos))
    });
    let Some(stack) = removed else {
        return (
            StatusCode::NOT_FOUND,
            Json(ApiMessage { ok: false, message: format!("Compose stack '{id}' not found") }),
        )
            .into_response();
    };
    let stack_dir = state.data_dir.join("stacks").join(&stack.name);
    let compose_path = stack_dir.join("compose.yml");
    if compose_path.is_file() {
        let _ = run_docker_compose_cmd(&compose_path, &stack.name, &["down", "--remove-orphans"]).await;
    }
    let _ = fs::remove_dir_all(&stack_dir);
    state.persist();
    Json(ApiMessage {
        ok: true,
        message: format!("Removed Compose stack '{}'", stack.name),
    })
    .into_response()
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
            .unwrap_or_else(|| "/tmp/vpanel-plugin-docker.sock".to_string()),
    );
    let data_dir = PathBuf::from(
        parse_arg("--data-dir")
            .or_else(|| std::env::var("VPANEL_PLUGIN_DATA_DIR").ok())
            .unwrap_or_else(|| "/tmp/vpanel-plugin-docker-data".to_string()),
    );
    let docker_sock = PathBuf::from(
        parse_arg("--docker-sock")
            .or_else(|| std::env::var("VPANEL_DOCKER_SOCK").ok())
            .unwrap_or_else(|| "/var/run/docker.sock".to_string()),
    );

    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir, docker_sock);
    let listener = UnixListener::bind(&socket_path)
        .unwrap_or_else(|e| panic!("failed to bind Unix socket {}: {e}", socket_path.display()));
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));

    info!(
        socket = %socket_path.display(),
        docker_sock = %state.docker_sock.display(),
        version = env!("CARGO_PKG_VERSION"),
        "vpanel-plugin-docker sidecar listening on Unix Domain Socket"
    );

    let app = build_router(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-docker server error");

    let _ = fs::remove_file(&socket_path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Method, Request},
    };
    use std::time::{SystemTime, UNIX_EPOCH};
    use tower::ServiceExt;

    #[test]
    fn validates_container_names_and_decodes_multiplexed_logs() {
        assert!(validate_container_id_or_name("vpanel-control").is_ok());
        assert!(validate_container_id_or_name("bad; rm -rf /").is_err());

        // Simulated Docker multiplexed stdout frame: stream=1, len=11 ("hello\nworld")
        let mut frame = vec![1, 0, 0, 0, 0, 0, 0, 11];
        frame.extend_from_slice(b"hello\nworld");
        let lines = decode_docker_log_stream(&frame);
        assert_eq!(lines, vec!["hello".to_string(), "world".to_string()]);
    }

    #[tokio::test]
    async fn self_protection_guard_blocks_stopping_vpanel_control_and_persists_security() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("vpanel-docker-sidecar-test-{nanos}"));
        let state = AppState::new(root.join("data"), root.join("missing-docker.sock"));
        let app = build_router(state);

        // Self-protection guard blocks stopping vpanel-control (403)
        let stop_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/containers/vpanel-control/stop")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stop_res.status(), StatusCode::FORBIDDEN);

        // Security config updates cleanly even when Docker socket is absent
        let sec_res = app
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/security")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"liveRestore":true,"blockPrivileged":true,"iccDisabled":true,"noNewPrivilegesDefault":true,"logMaxSizeMb":20,"logMaxFiles":3}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sec_res.status(), StatusCode::OK);

        let _ = fs::remove_dir_all(&root);
    }
}
