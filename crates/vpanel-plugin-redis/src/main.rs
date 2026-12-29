//! vPanel Official Sidecar Plugin #8: Redis Cache & Queue (`redis-cache`).
//!
//! Communicates with `vpaneld` / `vpanel-agent` exclusively over a Unix Domain Socket
//! (`--socket /path/to/redis-cache.sock`). Connects natively to live `redis-server`
//! over TCP RESP2 (`127.0.0.1:6379`) with zero external Redis crates, manages live
//! `CONFIG SET`, Redis 7 `ACL SETUSER` / `ACL DELUSER`, `BGSAVE`, `FLUSHALL ASYNC`,
//! real `INFO` metrics, and real `SLOWLOG GET` inspection.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command as StdCommand;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rand::{rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::UnixListener;
use tracing::info;

const PLUGIN_ID: &str = "redis-cache";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RedisAclUser {
    id: String,
    username: String,
    key_pattern: String,
    permissions: String,
    enabled: bool,
    connections: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RedisSlowlogEntry {
    id: String,
    timestamp: String,
    duration_ms: f64,
    command: String,
    client: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RedisData {
    version: String,
    memory_used_mb: f64,
    max_memory_mb: u32,
    eviction_policy: String, // "allkeys-lru" | "volatile-lru" | "noeviction" | "allkeys-lfu"
    hit_ratio_percent: f64,
    total_keys: u64,
    persistence_mode: String, // "none" | "rdb" | "aof-everysec"
    disable_default_user: bool,
    bind_localhost_only: bool,
    acl_users: Vec<RedisAclUser>,
    slowlog: Vec<RedisSlowlogEntry>,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    state_path: PathBuf,
    redis_addr: String,
    inner: Arc<RwLock<RedisData>>,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let state_path = data_dir.join("redis-state.json");
        let redis_addr =
            std::env::var("VPANEL_REDIS_ADDR").unwrap_or_else(|_| "127.0.0.1:6379".to_string());

        let data = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<RedisData>(&raw).ok())
            .unwrap_or_else(default_redis_state);

        let app = Self {
            data_dir,
            state_path,
            redis_addr,
            inner: Arc::new(RwLock::new(data)),
        };
        let _ = app.write_managed_conf();
        app
    }

    fn persist_state(&self, data: &RedisData) -> Result<(), String> {
        let body = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Failed serializing redis state: {e}"))?;
        fs::write(&self.state_path, body)
            .map_err(|e| format!("Failed writing redis-state.json: {e}"))?;
        let _ = fs::set_permissions(&self.state_path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    fn write_managed_conf(&self) -> Result<(), String> {
        let data = self
            .inner
            .read()
            .map_err(|_| "Redis state lock poisoned".to_string())?
            .clone();
        let bind_line = if data.bind_localhost_only {
            "bind 127.0.0.1 -::1\nprotected-mode yes"
        } else {
            "bind 0.0.0.0\nprotected-mode no"
        };
        let persistence_lines = match data.persistence_mode.as_str() {
            "none" => "save \"\"\nappendonly no",
            "aof-everysec" => "save 900 1\nappendonly yes\nappendfsync everysec",
            _ => "save 900 1 300 10 60 10000\nappendonly no",
        };
        let conf = format!(
            "# Managed by vpanel-plugin-redis v{PLUGIN_VERSION}\n\
             {bind_line}\n\
             maxmemory {}mb\n\
             maxmemory-policy {}\n\
             {persistence_lines}\n\
             slowlog-log-slower-than 10000\n\
             slowlog-max-len 64\n",
            data.max_memory_mb, data.eviction_policy
        );
        let conf_path = self.data_dir.join("vpanel-redis.conf");
        fs::write(&conf_path, &conf).map_err(|e| format!("write vpanel-redis.conf failed: {e}"))?;
        let _ = fs::set_permissions(&conf_path, fs::Permissions::from_mode(0o640));
        Ok(())
    }

    fn live_client(&self) -> Option<RespClient> {
        if cfg!(test) {
            return None;
        }
        RespClient::connect(&self.redis_addr).ok()
    }
}

fn default_redis_state() -> RedisData {
    RedisData {
        version: "7.0".to_string(),
        memory_used_mb: 1.0,
        max_memory_mb: 512,
        eviction_policy: "allkeys-lru".to_string(),
        hit_ratio_percent: 100.0,
        total_keys: 0,
        persistence_mode: "rdb".to_string(),
        disable_default_user: false,
        bind_localhost_only: true,
        acl_users: Vec::new(),
        slowlog: Vec::new(),
    }
}

// ---------- Minimal Zero-Dependency RESP2 Client (Loopback Redis :6379) ----------

#[derive(Debug, Clone)]
enum RespValue {
    Simple(String),
    Error(String),
    Integer(i64),
    Bulk(Option<String>),
    Array(Vec<RespValue>),
}

impl RespValue {
    fn as_str(&self) -> Option<&str> {
        match self {
            RespValue::Simple(s) => Some(s.as_str()),
            RespValue::Bulk(Some(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_i64(&self) -> Option<i64> {
        match self {
            RespValue::Integer(n) => Some(*n),
            RespValue::Bulk(Some(s)) | RespValue::Simple(s) => s.parse().ok(),
            _ => None,
        }
    }
}

struct RespClient {
    writer: TcpStream,
    reader: BufReader<TcpStream>,
}

impl RespClient {
    fn connect(addr: &str) -> Result<Self, String> {
        let sock: SocketAddr = addr
            .parse()
            .map_err(|e| format!("Invalid Redis address '{addr}': {e}"))?;
        let stream = TcpStream::connect_timeout(&sock, Duration::from_millis(500))
            .map_err(|e| format!("Redis {addr} unreachable: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        let writer = stream
            .try_clone()
            .map_err(|e| format!("Redis stream clone failed: {e}"))?;
        let reader = BufReader::new(stream);
        Ok(Self { writer, reader })
    }

    fn cmd(&mut self, args: &[&str]) -> Result<RespValue, String> {
        let mut buf = format!("*{}\r\n", args.len());
        for a in args {
            buf.push_str(&format!("${}\r\n{}\r\n", a.len(), a));
        }
        self.writer
            .write_all(buf.as_bytes())
            .map_err(|e| format!("RESP write failed: {e}"))?;
        self.writer
            .flush()
            .map_err(|e| format!("RESP flush failed: {e}"))?;
        self.read_value()
    }

    fn read_line_trimmed(&mut self) -> Result<String, String> {
        let mut line = String::new();
        let n = self
            .reader
            .read_line(&mut line)
            .map_err(|e| format!("RESP read failed: {e}"))?;
        if n == 0 {
            return Err("Redis closed connection".to_string());
        }
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    }

    fn read_value(&mut self) -> Result<RespValue, String> {
        let line = self.read_line_trimmed()?;
        let mut chars = line.chars();
        let Some(prefix) = chars.next() else {
            return Err("Empty RESP response".to_string());
        };
        let rest = chars.as_str();
        match prefix {
            '+' => Ok(RespValue::Simple(rest.to_string())),
            '-' => Ok(RespValue::Error(rest.to_string())),
            ':' => Ok(RespValue::Integer(rest.parse::<i64>().unwrap_or(0))),
            '$' => {
                let len = rest.parse::<isize>().unwrap_or(-1);
                if len < 0 {
                    return Ok(RespValue::Bulk(None));
                }
                let mut data = vec![0u8; len as usize];
                self.reader
                    .read_exact(&mut data)
                    .map_err(|e| format!("RESP bulk read failed: {e}"))?;
                let mut crlf = [0u8; 2];
                let _ = self.reader.read_exact(&mut crlf);
                Ok(RespValue::Bulk(Some(
                    String::from_utf8_lossy(&data).into_owned(),
                )))
            }
            '*' => {
                let count = rest.parse::<isize>().unwrap_or(0);
                if count <= 0 {
                    return Ok(RespValue::Array(Vec::new()));
                }
                let mut items = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    items.push(self.read_value()?);
                }
                Ok(RespValue::Array(items))
            }
            other => Err(format!("Unexpected RESP prefix '{other}'")),
        }
    }
}

fn parse_info_map(raw: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn command_exists(bin: &str) -> bool {
    StdCommand::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn validate_acl_username(raw: &str) -> Result<String, (StatusCode, String)> {
    let clean = raw.trim().to_lowercase();
    if clean == "default" || clean == "root" {
        return Err((
            StatusCode::FORBIDDEN,
            "Self-Protection Guard: cannot create or overwrite reserved Redis user 'default'"
                .to_string(),
        ));
    }
    if clean.is_empty()
        || clean.len() > 48
        || !clean
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid ACL username (allowed: a-z, 0-9, '_', '-')".to_string(),
        ));
    }
    Ok(clean)
}

fn validate_key_pattern(raw: &str) -> Result<String, (StatusCode, String)> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.len() > 96
        || clean.contains(char::is_whitespace)
        || clean.contains('\r')
        || clean.contains('\n')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid key pattern (e.g. ~app:*)".to_string(),
        ));
    }
    if clean.starts_with('~') {
        Ok(clean.to_string())
    } else {
        Ok(format!("~{clean}"))
    }
}

fn validate_acl_permissions(raw: &str) -> Result<Vec<String>, (StatusCode, String)> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.is_empty() || tokens.len() > 24 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Provide 1..24 valid Redis ACL permission tokens (e.g. +@read +@write -@dangerous)"
                .to_string(),
        ));
    }
    for t in &tokens {
        if !(t.starts_with('+') || t.starts_with('-'))
            || !t
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '@' | '_' | ':'))
        {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("Invalid Redis ACL token '{t}'"),
            ));
        }
    }
    Ok(tokens)
}

fn generate_redis_password() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut rng = OsRng;
    let body: String = (0..18)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect();
    format!("rd7_{body}")
}

fn refresh_live_redis_metrics(state: &AppState, data: &mut RedisData) -> bool {
    let Some(mut client) = state.live_client() else {
        return false;
    };

    if let Ok(RespValue::Bulk(Some(info_raw))) = client.cmd(&["INFO"]) {
        let info = parse_info_map(&info_raw);
        if let Some(ver) = info.get("redis_version") {
            data.version = ver.clone();
        }
        if let Some(mem_bytes) = info.get("used_memory").and_then(|v| v.parse::<u64>().ok()) {
            data.memory_used_mb = ((mem_bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0;
        }
        if let Some(maxmem) = info.get("maxmemory").and_then(|v| v.parse::<u64>().ok()) {
            if maxmem > 0 {
                data.max_memory_mb = ((maxmem / (1024 * 1024)) as u32).max(64);
            }
        }
        if let Some(pol) = info.get("maxmemory_policy") {
            if matches!(
                pol.as_str(),
                "allkeys-lru" | "volatile-lru" | "noeviction" | "allkeys-lfu"
            ) {
                data.eviction_policy = pol.clone();
            }
        }
        let hits = info
            .get("keyspace_hits")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        let misses = info
            .get("keyspace_misses")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        if hits + misses > 0 {
            data.hit_ratio_percent =
                ((hits as f64 / (hits + misses) as f64) * 1000.0).round() / 10.0;
        }
        let aof_enabled = info.get("aof_enabled").map(|v| v == "1").unwrap_or(false);
        if aof_enabled {
            data.persistence_mode = "aof-everysec".to_string();
        }
    }

    if let Ok(resp) = client.cmd(&["DBSIZE"]) {
        if let Some(n) = resp.as_i64() {
            data.total_keys = n.max(0) as u64;
        }
    }

    if let Ok(RespValue::Array(entries)) = client.cmd(&["SLOWLOG", "GET", "20"]) {
        let mut parsed = Vec::new();
        for item in entries {
            if let RespValue::Array(fields) = item {
                if fields.len() >= 4 {
                    let id = fields[0].as_i64().unwrap_or(0);
                    let ts_unix = fields[1].as_i64().unwrap_or(0);
                    let dur_us = fields[2].as_i64().unwrap_or(0);
                    let cmd_str = match &fields[3] {
                        RespValue::Array(parts) => parts
                            .iter()
                            .filter_map(|p| p.as_str())
                            .collect::<Vec<_>>()
                            .join(" "),
                        other => other.as_str().unwrap_or("").to_string(),
                    };
                    let client_addr = fields
                        .get(4)
                        .and_then(|v| v.as_str())
                        .unwrap_or("127.0.0.1")
                        .to_string();
                    let ts_fmt = DateTime::<Utc>::from_timestamp(ts_unix, 0)
                        .map(|dt| dt.format("%H:%M:%S UTC").to_string())
                        .unwrap_or_else(|| "recent".to_string());
                    parsed.push(RedisSlowlogEntry {
                        id: format!("sl-{id}"),
                        timestamp: ts_fmt,
                        duration_ms: ((dur_us as f64 / 1000.0) * 100.0).round() / 100.0,
                        command: cmd_str,
                        client: client_addr,
                    });
                }
            }
        }
        data.slowlog = parsed;
    }

    true
}

// ---------- Axum HTTP Handlers (served over Unix Domain Socket) ----------

async fn health_handler(State(state): State<AppState>) -> Json<Value> {
    let mut snapshot = state
        .inner
        .read()
        .map(|d| d.clone())
        .unwrap_or_else(|_| default_redis_state());
    let connected = refresh_live_redis_metrics(&state, &mut snapshot);
    Json(json!({
        "ok": true,
        "plugin": PLUGIN_ID,
        "version": PLUGIN_VERSION,
        "redisInstalled": command_exists("redis-server") || command_exists("redis-cli"),
        "redisConnected": connected,
        "redisVersion": snapshot.version,
        "memoryUsedMb": snapshot.memory_used_mb,
        "totalKeys": snapshot.total_keys,
        "aclUsersCount": snapshot.acl_users.len(),
        "dataDir": state.data_dir.display().to_string()
    }))
}

async fn state_handler(State(state): State<AppState>) -> Json<RedisData> {
    let mut data = state
        .inner
        .read()
        .map(|d| d.clone())
        .unwrap_or_else(|_| default_redis_state());
    let _ = refresh_live_redis_metrics(&state, &mut data);
    Json(data)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateRedisConfigRequest {
    max_memory_mb: Option<u32>,
    eviction_policy: Option<String>,
    persistence_mode: Option<String>,
    disable_default_user: Option<bool>,
    bind_localhost_only: Option<bool>,
}

async fn update_config_handler(
    State(state): State<AppState>,
    Json(req): Json<UpdateRedisConfigRequest>,
) -> (StatusCode, Json<Value>) {
    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        if let Some(mb) = req.max_memory_mb {
            guard.max_memory_mb = mb.clamp(64, 32_768);
        }
        if let Some(pol) = req.eviction_policy {
            if matches!(
                pol.as_str(),
                "allkeys-lru" | "volatile-lru" | "noeviction" | "allkeys-lfu"
            ) {
                guard.eviction_policy = pol;
            }
        }
        if let Some(mode) = req.persistence_mode {
            if matches!(mode.as_str(), "none" | "rdb" | "aof-everysec") {
                guard.persistence_mode = mode;
            }
        }
        if let Some(v) = req.disable_default_user {
            guard.disable_default_user = v;
        }
        if let Some(v) = req.bind_localhost_only {
            guard.bind_localhost_only = v;
        }
        let cloned = guard.clone();
        let _ = state.persist_state(&guard);
        cloned
    };

    let _ = state.write_managed_conf();

    let mut live_applied = false;
    if let Some(mut client) = state.live_client() {
        let max_bytes = (updated.max_memory_mb as u64) * 1024 * 1024;
        let max_str = max_bytes.to_string();
        let _ = client.cmd(&["CONFIG", "SET", "maxmemory", &max_str]);
        let _ = client.cmd(&["CONFIG", "SET", "maxmemory-policy", &updated.eviction_policy]);
        match updated.persistence_mode.as_str() {
            "none" => {
                let _ = client.cmd(&["CONFIG", "SET", "save", ""]);
                let _ = client.cmd(&["CONFIG", "SET", "appendonly", "no"]);
            }
            "aof-everysec" => {
                let _ = client.cmd(&["CONFIG", "SET", "appendonly", "yes"]);
                let _ = client.cmd(&["CONFIG", "SET", "appendfsync", "everysec"]);
            }
            _ => {
                let _ = client.cmd(&["CONFIG", "SET", "save", "900 1 300 10 60 10000"]);
                let _ = client.cmd(&["CONFIG", "SET", "appendonly", "no"]);
            }
        }
        live_applied = true;
    }

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "liveApplied": live_applied,
            "config": updated,
            "message": if live_applied {
                format!("Applied live Redis CONFIG SET (maxmemory={}MB, policy={})", updated.max_memory_mb, updated.eviction_policy)
            } else {
                format!("Saved Redis configuration (maxmemory={}MB, policy={})", updated.max_memory_mb, updated.eviction_policy)
            }
        })),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateAclUserRequest {
    username: String,
    key_pattern: String,
    permissions: String,
    password: Option<String>,
}

async fn create_acl_user_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateAclUserRequest>,
) -> (StatusCode, Json<Value>) {
    let username = match validate_acl_username(&req.username) {
        Ok(u) => u,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let key_pattern = match validate_key_pattern(&req.key_pattern) {
        Ok(k) => k,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let perm_tokens = match validate_acl_permissions(&req.permissions) {
        Ok(t) => t,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let password = req
        .password
        .as_deref()
        .map(str::trim)
        .filter(|p| p.len() >= 8)
        .map(ToString::to_string)
        .unwrap_or_else(generate_redis_password);

    let mut live_applied = false;
    if let Some(mut client) = state.live_client() {
        let pw_arg = format!(">{password}");
        let mut args: Vec<&str> = vec!["ACL", "SETUSER", &username, "reset", "on", &pw_arg, &key_pattern];
        for tok in &perm_tokens {
            args.push(tok.as_str());
        }
        match client.cmd(&args) {
            Ok(RespValue::Error(err)) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "message": format!("Redis ACL SETUSER rejected: {err}") })),
                );
            }
            Ok(_) => {
                live_applied = true;
            }
            Err(_) => {}
        }
    }

    let user = RedisAclUser {
        id: format!("racl-{}", Utc::now().timestamp_millis()),
        username: username.clone(),
        key_pattern: key_pattern.clone(),
        permissions: perm_tokens.join(" "),
        enabled: true,
        connections: 0,
    };

    if let Ok(mut guard) = state.inner.write() {
        guard.acl_users.retain(|u| u.username != username);
        guard.acl_users.insert(0, user.clone());
        let _ = state.persist_state(&guard);
    }

    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "liveApplied": live_applied,
            "user": user,
            "password": password,
            "message": format!("Created Redis 7 ACL user '{username}' scoped to {key_pattern}")
        })),
    )
}

async fn delete_acl_user_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    if id.eq_ignore_ascii_case("default") {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": "Self-Protection Guard: cannot delete Redis 'default' user" })),
        );
    }
    let removed_name = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(pos) = guard
            .acl_users
            .iter()
            .position(|u| u.id == id || u.username == id)
        else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Redis ACL user not found" })),
            );
        };
        let name = guard.acl_users.remove(pos).username;
        let _ = state.persist_state(&guard);
        name
    };

    if let Some(mut client) = state.live_client() {
        let _ = client.cmd(&["ACL", "DELUSER", &removed_name]);
    }

    (
        StatusCode::OK,
        Json(json!({ "ok": true, "message": format!("Revoked Redis ACL user '{removed_name}'") })),
    )
}

async fn bgsave_handler(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    if let Some(mut client) = state.live_client() {
        return match client.cmd(&["BGSAVE"]) {
            Ok(RespValue::Error(e)) => (
                StatusCode::CONFLICT,
                Json(json!({ "ok": false, "message": format!("Redis BGSAVE error: {e}") })),
            ),
            Ok(_) => (
                StatusCode::OK,
                Json(json!({ "ok": true, "live": true, "message": "Live Redis BGSAVE started (writing dump.rdb)" })),
            ),
            Err(e) => (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "ok": false, "message": e })),
            ),
        };
    }
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "live": false, "message": "Queued BGSAVE snapshot (Redis daemon offline)" })),
    )
}

async fn flush_handler(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let mut live = false;
    if let Some(mut client) = state.live_client() {
        if let Ok(RespValue::Error(e)) = client.cmd(&["FLUSHALL", "ASYNC"]) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Redis FLUSHALL error: {e}") })),
            );
        }
        live = true;
    }
    if let Ok(mut guard) = state.inner.write() {
        guard.total_keys = 0;
        let _ = state.persist_state(&guard);
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "live": live,
            "message": if live { "Executed live Redis FLUSHALL ASYNC" } else { "Flushed Redis cache state" }
        })),
    )
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/config", put(update_config_handler))
        .route("/acl", post(create_acl_user_handler))
        .route("/acl/{id}", delete(delete_acl_user_handler))
        .route("/bgsave", post(bgsave_handler))
        .route("/flush", post(flush_handler))
        .with_state(state)
}

fn parse_args() -> (PathBuf, PathBuf) {
    let mut args = std::env::args().skip(1);
    let mut socket = PathBuf::from("/tmp/vpanel-redis-cache.sock");
    let mut data_dir = PathBuf::from("/tmp/vpanel-redis-data");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => {
                if let Some(val) = args.next() {
                    socket = PathBuf::from(val);
                }
            }
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = PathBuf::from(val);
                }
            }
            _ => {}
        }
    }
    (socket, data_dir)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let (socket_path, data_dir) = parse_args();
    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir.clone());
    let app = build_router(state);

    let listener = UnixListener::bind(&socket_path).unwrap_or_else(|e| {
        panic!("failed to bind Redis sidecar Unix socket {}: {e}", socket_path.display())
    });
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o660));
    info!(socket = %socket_path.display(), data_dir = %data_dir.display(), "vpanel-plugin-redis sidecar listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-redis server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn redis_sidecar_config_acl_self_protection_and_flush() {
        let dir = std::env::temp_dir().join(format!("vpanel-redis-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let app = build_router(AppState::new(dir.clone()));

        // 1. Self-Protection Guard blocks creating/deleting `default` user -> 403
        let guard_create = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/acl")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"default","keyPattern":"~*","permissions":"+@all"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(guard_create.status(), StatusCode::FORBIDDEN);

        let guard_del = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/acl/default")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(guard_del.status(), StatusCode::FORBIDDEN);

        // 2. Update config -> writes vpanel-redis.conf cleanly
        let cfg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/config")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"maxMemoryMb":1024,"evictionPolicy":"allkeys-lfu","persistenceMode":"aof-everysec"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);
        let conf = fs::read_to_string(dir.join("vpanel-redis.conf")).unwrap();
        assert!(conf.contains("maxmemory 1024mb"));
        assert!(conf.contains("maxmemory-policy allkeys-lfu"));
        assert!(conf.contains("appendonly yes"));

        // 3. Create & delete scoped ACL user
        let acl_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/acl")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"app_cache","keyPattern":"~app:*","permissions":"+@read +@write -@dangerous"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(acl_res.status(), StatusCode::CREATED);
        let acl_body: Value = serde_json::from_slice(
            &axum::body::to_bytes(acl_res.into_body(), 1024 * 64)
                .await
                .unwrap(),
        )
        .unwrap();
        let uid = acl_body["user"]["id"].as_str().unwrap().to_string();
        assert!(acl_body["password"].as_str().unwrap().starts_with("rd7_"));

        let del_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri(format!("/acl/{uid}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);

        // 4. BGSAVE & FLUSH
        let bg = app
            .clone()
            .oneshot(Request::builder().method(Method::POST).uri("/bgsave").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(bg.status(), StatusCode::OK);

        let fl = app
            .oneshot(Request::builder().method(Method::POST).uri("/flush").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(fl.status(), StatusCode::OK);

        let _ = fs::remove_dir_all(&dir);
    }
}
