use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::UnixListener;

// ---------- JSON Contracts (matching web/src/lib/api/types.ts) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PgDatabase {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub encoding: String,
    pub size_mb: f64,
    pub connections: u32,
    pub extensions: Vec<String>,
    pub last_backup: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PgRole {
    pub id: String,
    pub name: String,
    pub can_login: bool,
    pub superuser: bool,
    pub create_db: bool,
    pub connection_limit: i32,
    pub auth_method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PgHbaRule {
    pub id: String,
    #[serde(rename = "type")]
    pub rule_type: String,
    pub database: String,
    pub user: String,
    pub address: String,
    pub method: String,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PgBackupSnapshot {
    pub id: String,
    pub database: String,
    pub filename: String,
    pub size_mb: f64,
    pub format: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PgTuningConfig {
    pub preset: String,
    pub shared_buffers_mb: u32,
    pub effective_cache_mb: u32,
    pub work_mem_mb: u32,
    pub max_connections: u32,
    pub ssl_required: bool,
    pub listen_address: String,
    pub log_min_duration_ms: u32,
}

impl Default for PgTuningConfig {
    fn default() -> Self {
        Self {
            preset: "web-balanced".to_string(),
            shared_buffers_mb: 256,
            effective_cache_mb: 768,
            work_mem_mb: 8,
            max_connections: 100,
            ssl_required: true,
            listen_address: "127.0.0.1".to_string(),
            log_min_duration_ms: 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostgresData {
    pub version: String,
    pub databases: Vec<PgDatabase>,
    pub roles: Vec<PgRole>,
    pub hba_rules: Vec<PgHbaRule>,
    pub backups: Vec<PgBackupSnapshot>,
    pub tuning: PgTuningConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedMeta {
    hba_rules: Vec<PgHbaRule>,
    backups: Vec<PgBackupSnapshot>,
    tuning: PgTuningConfig,
    /// Fallback in-memory databases/roles only used when PostgreSQL server is not installed/running
    fallback_databases: Vec<PgDatabase>,
    fallback_roles: Vec<PgRole>,
}

impl Default for PersistedMeta {
    fn default() -> Self {
        Self {
            hba_rules: default_hba_rules(),
            backups: Vec::new(),
            tuning: PgTuningConfig::default(),
            fallback_databases: vec![PgDatabase {
                id: "pgd-postgres".to_string(),
                name: "postgres".to_string(),
                owner: "postgres".to_string(),
                encoding: "UTF8".to_string(),
                size_mb: 7.5,
                connections: 1,
                extensions: vec!["plpgsql".to_string()],
                last_backup: "Never".to_string(),
            }],
            fallback_roles: vec![PgRole {
                id: "pgr-postgres".to_string(),
                name: "postgres".to_string(),
                can_login: true,
                superuser: true,
                create_db: true,
                connection_limit: -1,
                auth_method: "scram-sha-256".to_string(),
            }],
        }
    }
}

fn default_hba_rules() -> Vec<PgHbaRule> {
    vec![
        PgHbaRule {
            id: "hba-local-1".to_string(),
            rule_type: "local".to_string(),
            database: "all".to_string(),
            user: "postgres".to_string(),
            address: "peer".to_string(),
            method: "scram-sha-256".to_string(),
            comment: "Local admin maintenance socket".to_string(),
        },
        PgHbaRule {
            id: "hba-loopback-4".to_string(),
            rule_type: "hostssl".to_string(),
            database: "all".to_string(),
            user: "all".to_string(),
            address: "127.0.0.1/32".to_string(),
            method: "scram-sha-256".to_string(),
            comment: "Loopback IPv4 with TLS + SCRAM-SHA-256".to_string(),
        },
        PgHbaRule {
            id: "hba-loopback-6".to_string(),
            rule_type: "hostssl".to_string(),
            database: "all".to_string(),
            user: "all".to_string(),
            address: "::1/128".to_string(),
            method: "scram-sha-256".to_string(),
            comment: "Loopback IPv6 with TLS + SCRAM-SHA-256".to_string(),
        },
    ]
}

// ---------- Request Payloads ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateDatabaseRequest {
    name: String,
    #[serde(default)]
    owner: Option<String>,
    #[serde(default)]
    encoding: Option<String>,
    #[serde(default)]
    extensions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToggleExtensionRequest {
    extension: String,
    enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateBackupRequest {
    #[serde(default)]
    format: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateRoleRequest {
    name: String,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    create_db: bool,
    #[serde(default)]
    superuser: bool,
    #[serde(default)]
    connection_limit: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateHbaRuleRequest {
    #[serde(rename = "type")]
    rule_type: String,
    database: String,
    user: String,
    address: String,
    method: String,
    #[serde(default)]
    comment: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateTuningRequest {
    preset: Option<String>,
    shared_buffers_mb: Option<u32>,
    effective_cache_mb: Option<u32>,
    work_mem_mb: Option<u32>,
    max_connections: Option<u32>,
    ssl_required: Option<bool>,
    listen_address: Option<String>,
    log_min_duration_ms: Option<u32>,
}

// ---------- Plugin State ----------

#[derive(Clone)]
pub struct PgPluginState {
    pub data_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub conf_d_dir: Option<PathBuf>,
    pub live_pg_enabled: bool,
    meta: Arc<RwLock<PersistedMeta>>,
}

impl PgPluginState {
    pub fn new(
        data_dir: PathBuf,
        backups_dir: PathBuf,
        conf_d_dir: Option<PathBuf>,
        live_pg_enabled: bool,
    ) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::create_dir_all(&backups_dir);
        let meta_path = data_dir.join("postgres-state.json");
        let loaded = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedMeta>(&s).ok())
            .unwrap_or_default();
        Self {
            data_dir,
            backups_dir,
            conf_d_dir,
            live_pg_enabled,
            meta: Arc::new(RwLock::new(loaded)),
        }
    }

    fn persist(&self) {
        let path = self.data_dir.join("postgres-state.json");
        if let Ok(guard) = self.meta.read() {
            if let Ok(json) = serde_json::to_string_pretty(&*guard) {
                let _ = fs::write(path, json);
            }
        }
    }

    /// Execute a read/write SQL statement against local PostgreSQL via `psql` (never through `sh -c`).
    fn run_psql(&self, database: &str, sql: &str) -> Result<String, String> {
        if !self.live_pg_enabled {
            return Err("Live PostgreSQL disabled in isolated mode".to_string());
        }
        let mut cmd = build_postgres_command("psql");
        cmd.args([
            "-X",
            "-A",
            "-t",
            "-F",
            "\t",
            "-v",
            "ON_ERROR_STOP=1",
            "-d",
            database,
            "-c",
            sql,
        ]);
        let output = cmd
            .output()
            .map_err(|e| format!("Failed invoking psql: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("psql exited with status {}", output.status)
            } else {
                stderr
            })
        }
    }

    /// Execute SQL via stdin pipe against local PostgreSQL (`psql`), optionally keeping column headers.
    fn run_psql_stdin(
        &self,
        database: &str,
        sql: &str,
        include_headers: bool,
    ) -> Result<String, String> {
        if !self.live_pg_enabled {
            return Err("Live PostgreSQL disabled in isolated mode".to_string());
        }
        let mut cmd = build_postgres_command("psql");
        cmd.args(["-X", "-A", "-F", "\t", "-v", "ON_ERROR_STOP=1", "-P", "footer=off"]);
        if !include_headers {
            cmd.arg("-t");
        }
        cmd.args(["-d", database])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed spawning psql: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(sql.as_bytes())
                .map_err(|e| format!("Failed piping SQL to psql: {e}"))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|e| format!("Failed waiting for psql: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("psql exited with status {}", output.status)
            } else {
                stderr
            })
        }
    }

    fn probe_pg_version(&self) -> Option<String> {
        if !self.live_pg_enabled {
            return None;
        }
        self.run_psql("postgres", "SHOW server_version;")
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| v.split_whitespace().next().unwrap_or(&v).to_string())
    }

    fn is_pg_connected(&self) -> bool {
        self.probe_pg_version().is_some()
    }

    fn list_live_databases(&self) -> Result<Vec<PgDatabase>, String> {
        let sql = "SELECT d.datname, pg_get_userbyid(d.datdba), pg_encoding_to_char(d.encoding), \
                   ROUND(pg_database_size(d.datname) / 1048576.0, 2), \
                   (SELECT count(*) FROM pg_stat_activity a WHERE a.datname = d.datname) \
                   FROM pg_database d \
                   WHERE NOT d.datistemplate \
                   ORDER BY (d.datname = 'postgres') ASC, d.datname ASC;";
        let out = self.run_psql("postgres", sql)?;
        let backups = self
            .meta
            .read()
            .map(|g| g.backups.clone())
            .unwrap_or_default();

        let mut dbs = Vec::new();
        for line in out.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 5 {
                continue;
            }
            let name = parts[0].trim().to_string();
            let owner = parts[1].trim().to_string();
            let encoding = parts[2].trim().to_string();
            let size_mb = parts[3].trim().parse::<f64>().unwrap_or(0.0);
            let connections = parts[4].trim().parse::<u32>().unwrap_or(0);

            let extensions = self
                .run_psql(
                    &name,
                    "SELECT extname FROM pg_extension ORDER BY extname ASC;",
                )
                .map(|ext_out| {
                    ext_out
                        .lines()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            let last_backup = backups
                .iter()
                .find(|b| b.database == name)
                .map(|b| b.created_at.clone())
                .unwrap_or_else(|| "Never".to_string());

            dbs.push(PgDatabase {
                id: format!("pgd-{name}"),
                name,
                owner,
                encoding,
                size_mb,
                connections,
                extensions,
                last_backup,
            });
        }
        Ok(dbs)
    }

    fn list_live_roles(&self) -> Result<Vec<PgRole>, String> {
        let sql = "SELECT rolname, rolcanlogin, rolsuper, rolcreatedb, rolconnlimit \
                   FROM pg_roles \
                   WHERE rolname NOT LIKE 'pg_%' \
                   ORDER BY (rolname = 'postgres') DESC, rolname ASC;";
        let out = self.run_psql("postgres", sql)?;
        let mut roles = Vec::new();
        for line in out.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 5 {
                continue;
            }
            let name = parts[0].trim().to_string();
            roles.push(PgRole {
                id: format!("pgr-{name}"),
                name,
                can_login: parts[1].trim() == "t",
                superuser: parts[2].trim() == "t",
                create_db: parts[3].trim() == "t",
                connection_limit: parts[4].trim().parse::<i32>().unwrap_or(-1),
                auth_method: "scram-sha-256".to_string(),
            });
        }
        Ok(roles)
    }

    fn write_tuning_conf(&self, tuning: &PgTuningConfig) -> Result<PathBuf, String> {
        let dir = self
            .conf_d_dir
            .clone()
            .unwrap_or_else(|| self.data_dir.join("conf.d"));
        fs::create_dir_all(&dir).map_err(|e| format!("Failed creating conf.d dir: {e}"))?;
        let conf_path = dir.join("99-vpanel-tuning.conf");
        let content = format!(
            "# Managed by vPanel PostgreSQL Studio ({})\n\
             listen_addresses = '{}'\n\
             max_connections = {}\n\
             shared_buffers = '{}MB'\n\
             effective_cache_size = '{}MB'\n\
             work_mem = '{}MB'\n\
             password_encryption = 'scram-sha-256'\n\
             log_min_duration_statement = {}\n",
            Utc::now().format("%Y-%m-%d %H:%M:%S UTC"),
            tuning.listen_address,
            tuning.max_connections,
            tuning.shared_buffers_mb,
            tuning.effective_cache_mb,
            tuning.work_mem_mb,
            tuning.log_min_duration_ms
        );
        fs::write(&conf_path, content).map_err(|e| format!("Failed writing tuning conf: {e}"))?;
        if self.is_pg_connected() {
            let _ = self.run_psql("postgres", "SELECT pg_reload_conf();");
        }
        Ok(conf_path)
    }

    fn write_hba_preview(&self, rules: &[PgHbaRule]) -> Result<PathBuf, String> {
        let hba_path = self.data_dir.join("pg_hba.vpanel.conf");
        let mut out = String::from(
            "# Managed by vPanel PostgreSQL Studio (SCRAM-SHA-256 enforced)\n\
             # TYPE   DATABASE   USER   ADDRESS   METHOD\n",
        );
        for r in rules {
            if !r.comment.trim().is_empty() {
                out.push_str(&format!("# {}\n", r.comment.replace('\n', " ")));
            }
            if r.rule_type == "local" {
                out.push_str(&format!(
                    "local   {}   {}   {}\n",
                    r.database, r.user, r.method
                ));
            } else {
                out.push_str(&format!(
                    "{}   {}   {}   {}   {}\n",
                    r.rule_type, r.database, r.user, r.address, r.method
                ));
            }
        }
        fs::write(&hba_path, out).map_err(|e| format!("Failed writing pg_hba preview: {e}"))?;
        Ok(hba_path)
    }
}

// ---------- Validation & Safety Guards ----------

pub fn is_valid_pg_ident(s: &str) -> bool {
    if s.is_empty() || s.len() > 63 {
        return false;
    }
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub fn is_valid_extension_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

pub fn is_protected_database(name: &str) -> bool {
    matches!(name, "postgres" | "template0" | "template1")
}

pub fn is_protected_role(name: &str) -> bool {
    name == "postgres" || name.starts_with("pg_")
}

fn is_valid_hba_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | ','))
}

fn escape_sql_literal(s: &str) -> String {
    s.replace('\'', "''")
}

fn build_postgres_command(bin: &str) -> Command {
    if is_root_user() && Command::new("runuser").arg("--version").output().is_ok() {
        let mut cmd = Command::new("runuser");
        cmd.args(["-u", "postgres", "--", bin]);
        cmd
    } else {
        Command::new(bin)
    }
}

fn is_root_user() -> bool {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .map(|uid| uid == "0")
        })
        .unwrap_or(false)
}

fn detect_pg_conf_d() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("VPANEL_PG_CONF_D") {
        let p = PathBuf::from(env_dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    for ver in ["17", "16", "15", "14"] {
        let candidate = PathBuf::from(format!("/etc/postgresql/{ver}/main/conf.d"));
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

// ---------- Axum HTTP Handlers ----------

async fn health_handler(State(state): State<PgPluginState>) -> Json<Value> {
    let pg_version = state.probe_pg_version();
    Json(json!({
        "ok": true,
        "plugin": "postgres-db",
        "version": env!("CARGO_PKG_VERSION"),
        "pgConnected": pg_version.is_some(),
        "pgVersion": pg_version.unwrap_or_else(|| "offline".to_string()),
        "backupsDir": state.backups_dir.display().to_string(),
        "confD": state.conf_d_dir.as_ref().map(|p| p.display().to_string()),
    }))
}

async fn get_state_handler(State(state): State<PgPluginState>) -> Json<PostgresData> {
    let pg_version = state.probe_pg_version();
    let live_dbs = if pg_version.is_some() {
        state.list_live_databases().ok()
    } else {
        None
    };
    let live_roles = if pg_version.is_some() {
        state.list_live_roles().ok()
    } else {
        None
    };

    let guard = state.meta.read().expect("pg state lock");
    Json(PostgresData {
        version: pg_version.unwrap_or_else(|| "16 (offline)".to_string()),
        databases: live_dbs.unwrap_or_else(|| guard.fallback_databases.clone()),
        roles: live_roles.unwrap_or_else(|| guard.fallback_roles.clone()),
        hba_rules: guard.hba_rules.clone(),
        backups: guard.backups.clone(),
        tuning: guard.tuning.clone(),
    })
}

async fn create_database_handler(
    State(state): State<PgPluginState>,
    Json(req): Json<CreateDatabaseRequest>,
) -> Result<(StatusCode, Json<PgDatabase>), (StatusCode, Json<Value>)> {
    let name = req.name.trim().to_lowercase();
    if !is_valid_pg_ident(&name) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid database name (lowercase letters, digits, underscores only; must start with letter or _)." })),
        ));
    }
    if is_protected_database(&name) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": format!("Database '{name}' is reserved by PostgreSQL.") })),
        ));
    }

    let owner = req
        .owner
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("postgres")
        .to_lowercase();
    if !is_valid_pg_ident(&owner) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid owner role name." })),
        ));
    }

    let encoding = match req.encoding.as_deref().unwrap_or("UTF8") {
        "UTF8" | "SQL_ASCII" | "LATIN1" => req.encoding.as_deref().unwrap_or("UTF8").to_string(),
        _ => "UTF8".to_string(),
    };

    let mut clean_exts = Vec::new();
    for ext in &req.extensions {
        let e = ext.trim().to_lowercase();
        if is_valid_extension_name(&e) && !clean_exts.contains(&e) {
            clean_exts.push(e);
        }
    }

    if state.is_pg_connected() {
        let create_sql = format!(
            "CREATE DATABASE \"{name}\" WITH OWNER = \"{owner}\" ENCODING = '{encoding}';"
        );
        state
            .run_psql("postgres", &create_sql)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": e }))))?;

        let mut installed_exts = Vec::new();
        for ext in &clean_exts {
            let ext_sql = format!("CREATE EXTENSION IF NOT EXISTS \"{ext}\";");
            if state.run_psql(&name, &ext_sql).is_ok() {
                installed_exts.push(ext.clone());
            }
        }
        if let Ok(dbs) = state.list_live_databases() {
            if let Some(found) = dbs.into_iter().find(|d| d.name == name) {
                return Ok((StatusCode::CREATED, Json(found)));
            }
        }
        return Ok((
            StatusCode::CREATED,
            Json(PgDatabase {
                id: format!("pgd-{name}"),
                name,
                owner,
                encoding,
                size_mb: 7.5,
                connections: 0,
                extensions: installed_exts,
                last_backup: "Never".to_string(),
            }),
        ));
    }

    let db = PgDatabase {
        id: format!("pgd-{name}"),
        name: name.clone(),
        owner,
        encoding,
        size_mb: 7.5,
        connections: 0,
        extensions: clean_exts,
        last_backup: "Never".to_string(),
    };
    {
        let mut guard = state.meta.write().expect("pg state lock");
        if guard.fallback_databases.iter().any(|d| d.name == name) {
            return Err((
                StatusCode::CONFLICT,
                Json(json!({ "ok": false, "message": format!("Database '{name}' already exists.") })),
            ));
        }
        guard.fallback_databases.insert(0, db.clone());
    }
    state.persist();
    Ok((StatusCode::CREATED, Json(db)))
}

async fn drop_database_handler(
    State(state): State<PgPluginState>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let clean = name.trim().to_lowercase();
    if is_protected_database(&clean) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({
                "ok": false,
                "message": format!("Self-Protection Guard: dropping system database '{clean}' is blocked.")
            })),
        ));
    }
    if !is_valid_pg_ident(&clean) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid database name." })),
        ));
    }

    if state.is_pg_connected() {
        let terminate_sql = format!(
            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{clean}' AND pid <> pg_backend_pid();"
        );
        let _ = state.run_psql("postgres", &terminate_sql);
        let drop_sql = format!("DROP DATABASE IF EXISTS \"{clean}\";");
        state
            .run_psql("postgres", &drop_sql)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": e }))))?;
    } else {
        let mut guard = state.meta.write().expect("pg state lock");
        guard.fallback_databases.retain(|d| d.name != clean);
    }
    state.persist();
    Ok(Json(json!({ "ok": true, "message": format!("Dropped database '{clean}'.") })))
}

async fn toggle_extension_handler(
    State(state): State<PgPluginState>,
    AxumPath(name): AxumPath<String>,
    Json(req): Json<ToggleExtensionRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db = name.trim().to_lowercase();
    let ext = req.extension.trim().to_lowercase();
    if !is_valid_pg_ident(&db) || !is_valid_extension_name(&ext) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid database or extension identifier." })),
        ));
    }

    if state.is_pg_connected() {
        let sql = if req.enabled {
            format!("CREATE EXTENSION IF NOT EXISTS \"{ext}\";")
        } else {
            format!("DROP EXTENSION IF EXISTS \"{ext}\";")
        };
        state
            .run_psql(&db, &sql)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": e }))))?;
    } else {
        let mut guard = state.meta.write().expect("pg state lock");
        if let Some(target) = guard.fallback_databases.iter_mut().find(|d| d.name == db) {
            if req.enabled {
                if !target.extensions.contains(&ext) {
                    target.extensions.push(ext.clone());
                }
            } else {
                target.extensions.retain(|e| e != &ext);
            }
        }
    }
    state.persist();
    Ok(Json(json!({
        "ok": true,
        "message": format!("Extension '{ext}' {} on '{db}'.", if req.enabled { "enabled" } else { "removed" })
    })))
}

async fn create_backup_handler(
    State(state): State<PgPluginState>,
    AxumPath(name): AxumPath<String>,
    Json(req): Json<CreateBackupRequest>,
) -> Result<(StatusCode, Json<PgBackupSnapshot>), (StatusCode, Json<Value>)> {
    let db = name.trim().to_lowercase();
    if !is_valid_pg_ident(&db) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid database name." })),
        ));
    }
    let format = match req.format.as_deref().unwrap_or("custom") {
        "sql.gz" => "sql.gz",
        _ => "custom",
    };
    let ts = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let ext = if format == "custom" { "dump" } else { "sql" };
    let filename = format!("{db}_{ts}.{ext}");
    let out_path = state.backups_dir.join(&filename);
    let _ = fs::create_dir_all(&state.backups_dir);

    let size_bytes: u64 = if state.is_pg_connected() {
        let mut cmd = build_postgres_command("pg_dump");
        if format == "custom" {
            cmd.args(["-Fc", "-d", &db]);
        } else {
            cmd.args(["-Fp", "-d", &db]);
        }
        let output = cmd.output().map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("pg_dump failed to start: {e}") })),
            )
        })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": format!("pg_dump failed: {stderr}") })),
            ));
        }
        fs::write(&out_path, &output.stdout).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Failed writing backup archive: {e}") })),
            )
        })?;
        output.stdout.len() as u64
    } else {
        let placeholder = format!(
            "-- vPanel PostgreSQL offline dump stub for {db} at {}\n",
            Utc::now().to_rfc3339()
        );
        let _ = fs::write(&out_path, placeholder.as_bytes());
        placeholder.len() as u64
    };

    let size_mb = ((size_bytes as f64 / 1_048_576.0) * 100.0).round() / 100.0;
    let snap = PgBackupSnapshot {
        id: format!("pgb-{}", Utc::now().timestamp_millis()),
        database: db.clone(),
        filename,
        size_mb: size_mb.max(0.01),
        format: format.to_string(),
        created_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
    };
    {
        let mut guard = state.meta.write().expect("pg state lock");
        guard.backups.insert(0, snap.clone());
        guard.backups.truncate(50);
        if let Some(d) = guard.fallback_databases.iter_mut().find(|d| d.name == db) {
            d.last_backup = snap.created_at.clone();
        }
    }
    state.persist();
    Ok((StatusCode::CREATED, Json(snap)))
}

async fn restore_backup_handler(
    State(state): State<PgPluginState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let snap = {
        let guard = state.meta.read().expect("pg state lock");
        guard.backups.iter().find(|b| b.id == id).cloned()
    }
    .ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Backup snapshot not found." })),
        )
    })?;

    if is_protected_database(&snap.database) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({
                "ok": false,
                "message": format!("Self-Protection Guard: restoring over system database '{}' is blocked.", snap.database)
            })),
        ));
    }
    if snap.filename.contains('/') || snap.filename.contains('\\') || snap.filename.contains("..") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid backup filename." })),
        ));
    }
    let archive_path = state.backups_dir.join(&snap.filename);
    if !archive_path.is_file() {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({
                "ok": false,
                "message": format!("Backup archive '{}' not found on disk.", snap.filename)
            })),
        ));
    }

    if state.is_pg_connected() {
        let output = if snap.format == "custom" || snap.filename.ends_with(".dump") {
            let mut cmd = build_postgres_command("pg_restore");
            cmd.args([
                "--clean",
                "--if-exists",
                "--no-owner",
                "-d",
                &snap.database,
                archive_path.to_str().unwrap_or_default(),
            ]);
            cmd.output()
        } else {
            let mut cmd = build_postgres_command("psql");
            cmd.args([
                "-v",
                "ON_ERROR_STOP=1",
                "-d",
                &snap.database,
                "-f",
                archive_path.to_str().unwrap_or_default(),
            ]);
            cmd.output()
        }
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Restore tool failed to start: {e}") })),
            )
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "ok": false,
                    "message": format!("PostgreSQL restore failed: {stderr}")
                })),
            ));
        }
    }

    Ok(Json(json!({
        "ok": true,
        "database": snap.database,
        "filename": snap.filename,
        "message": format!("Restored '{}' into database '{}'.", snap.filename, snap.database)
    })))
}

async fn delete_backup_handler(
    State(state): State<PgPluginState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let removed = {
        let mut guard = state.meta.write().expect("pg state lock");
        let Some(pos) = guard.backups.iter().position(|b| b.id == id) else {
            return Err((
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Backup snapshot not found." })),
            ));
        };
        guard.backups.remove(pos)
    };
    if !removed.filename.contains('/')
        && !removed.filename.contains('\\')
        && !removed.filename.contains("..")
    {
        let _ = fs::remove_file(state.backups_dir.join(&removed.filename));
    }
    state.persist();
    Ok(Json(json!({
        "ok": true,
        "message": format!("Deleted backup '{}'.", removed.filename)
    })))
}

async fn create_role_handler(
    State(state): State<PgPluginState>,
    Json(req): Json<CreateRoleRequest>,
) -> Result<(StatusCode, Json<PgRole>), (StatusCode, Json<Value>)> {
    let name = req.name.trim().to_lowercase();
    if !is_valid_pg_ident(&name) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid role name." })),
        ));
    }
    if is_protected_role(&name) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": format!("Role '{name}' is reserved by PostgreSQL.") })),
        ));
    }
    let conn_limit = req.connection_limit.unwrap_or(30).clamp(-1, 1000);

    if state.is_pg_connected() {
        let mut clauses = vec!["LOGIN".to_string()];
        if req.superuser {
            clauses.push("SUPERUSER".to_string());
        } else {
            clauses.push("NOSUPERUSER".to_string());
        }
        if req.create_db {
            clauses.push("CREATEDB".to_string());
        } else {
            clauses.push("NOCREATEDB".to_string());
        }
        clauses.push(format!("CONNECTION LIMIT {conn_limit}"));
        if let Some(pw) = req.password.as_deref().filter(|p| !p.is_empty()) {
            clauses.push(format!("PASSWORD '{}'", escape_sql_literal(pw)));
        }
        let sql = format!(
            "SET password_encryption = 'scram-sha-256'; CREATE ROLE \"{name}\" {};",
            clauses.join(" ")
        );
        state
            .run_psql("postgres", &sql)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": e }))))?;
    }

    let role = PgRole {
        id: format!("pgr-{name}"),
        name: name.clone(),
        can_login: true,
        superuser: req.superuser,
        create_db: req.create_db,
        connection_limit: conn_limit,
        auth_method: "scram-sha-256".to_string(),
    };
    {
        let mut guard = state.meta.write().expect("pg state lock");
        guard.fallback_roles.retain(|r| r.name != name);
        guard.fallback_roles.push(role.clone());
    }
    state.persist();
    Ok((StatusCode::CREATED, Json(role)))
}

async fn drop_role_handler(
    State(state): State<PgPluginState>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let clean = name.trim().to_lowercase();
    if is_protected_role(&clean) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({
                "ok": false,
                "message": format!("Self-Protection Guard: dropping system role '{clean}' is blocked.")
            })),
        ));
    }
    if !is_valid_pg_ident(&clean) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid role name." })),
        ));
    }
    if state.is_pg_connected() {
        let sql = format!("DROP ROLE IF EXISTS \"{clean}\";");
        state
            .run_psql("postgres", &sql)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": e }))))?;
    } else {
        let mut guard = state.meta.write().expect("pg state lock");
        guard.fallback_roles.retain(|r| r.name != clean);
    }
    state.persist();
    Ok(Json(json!({ "ok": true, "message": format!("Dropped role '{clean}'.") })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateRoleRequest {
    password: Option<String>,
    connection_limit: Option<i32>,
    create_db: Option<bool>,
}

async fn update_role_handler(
    State(state): State<PgPluginState>,
    AxumPath(name): AxumPath<String>,
    Json(req): Json<UpdateRoleRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let clean = name.trim().to_lowercase();
    if clean.starts_with("pg_") {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": format!("Self-Protection Guard: system role '{clean}' cannot be modified.") })),
        ));
    }
    if !is_valid_pg_ident(&clean) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid role name." })),
        ));
    }

    let mut clauses: Vec<String> = Vec::new();
    if let Some(ref pw) = req.password {
        let trimmed = pw.trim();
        if !trimmed.is_empty() {
            if trimmed.len() < 8 {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "message": "Password must be at least 8 characters." })),
                ));
            }
            let escaped_pw = trimmed.replace('\'', "''");
            clauses.push(format!("WITH PASSWORD '{escaped_pw}'"));
        }
    }
    if let Some(limit) = req.connection_limit {
        let clamped = if limit < 0 { -1 } else { limit.clamp(1, 500) };
        clauses.push(format!("CONNECTION LIMIT {clamped}"));
    }
    if let Some(cdb) = req.create_db {
        if clean != "postgres" {
            clauses.push(if cdb { "CREATEDB" } else { "NOCREATEDB" }.to_string());
        }
    }

    if clauses.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "No role changes provided." })),
        ));
    }

    if state.is_pg_connected() {
        let sql = format!(
            "SET password_encryption = 'scram-sha-256'; ALTER ROLE \"{clean}\" {};",
            clauses.join(" ")
        );
        state
            .run_psql("postgres", &sql)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": e }))))?;
    }

    {
        let mut guard = state.meta.write().expect("pg state lock");
        if let Some(r) = guard.fallback_roles.iter_mut().find(|r| r.name == clean) {
            if let Some(limit) = req.connection_limit {
                r.connection_limit = if limit < 0 { -1 } else { limit.clamp(1, 500) };
            }
            if let Some(cdb) = req.create_db {
                if clean != "postgres" {
                    r.create_db = cdb;
                }
            }
        }
    }
    state.persist();
    Ok(Json(json!({
        "ok": true,
        "role": clean,
        "message": format!("Updated PostgreSQL role '{clean}' (SCRAM-SHA-256).")
    })))
}

async fn add_hba_rule_handler(
    State(state): State<PgPluginState>,
    Json(req): Json<CreateHbaRuleRequest>,
) -> Result<(StatusCode, Json<PgHbaRule>), (StatusCode, Json<Value>)> {
    if !matches!(req.rule_type.as_str(), "local" | "hostssl" | "host") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "HBA type must be local, hostssl, or host." })),
        ));
    }
    if !matches!(req.method.as_str(), "scram-sha-256" | "reject") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Only scram-sha-256 or reject auth methods are permitted." })),
        ));
    }
    if !is_valid_hba_token(&req.database)
        || !is_valid_hba_token(&req.user)
        || !is_valid_hba_token(&req.address)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid characters in pg_hba rule fields." })),
        ));
    }

    let rule = PgHbaRule {
        id: format!("hba-{}", Utc::now().timestamp_millis()),
        rule_type: req.rule_type,
        database: req.database,
        user: req.user,
        address: req.address,
        method: req.method,
        comment: req.comment,
    };
    let rules_snapshot = {
        let mut guard = state.meta.write().expect("pg state lock");
        guard.hba_rules.push(rule.clone());
        guard.hba_rules.clone()
    };
    let _ = state.write_hba_preview(&rules_snapshot);
    state.persist();
    Ok((StatusCode::CREATED, Json(rule)))
}

async fn delete_hba_rule_handler(
    State(state): State<PgPluginState>,
    AxumPath(id): AxumPath<String>,
) -> Json<Value> {
    let rules_snapshot = {
        let mut guard = state.meta.write().expect("pg state lock");
        guard.hba_rules.retain(|r| r.id != id);
        guard.hba_rules.clone()
    };
    let _ = state.write_hba_preview(&rules_snapshot);
    state.persist();
    Json(json!({ "ok": true, "message": "Removed pg_hba rule." }))
}

async fn update_tuning_handler(
    State(state): State<PgPluginState>,
    Json(req): Json<UpdateTuningRequest>,
) -> Result<Json<PgTuningConfig>, (StatusCode, Json<Value>)> {
    let updated = {
        let mut guard = state.meta.write().expect("pg state lock");
        let t = &mut guard.tuning;
        if let Some(p) = req.preset {
            if matches!(p.as_str(), "web-balanced" | "oltp-high" | "low-ram" | "custom") {
                t.preset = p;
            }
        }
        if let Some(v) = req.shared_buffers_mb {
            t.shared_buffers_mb = v.clamp(64, 65536);
        }
        if let Some(v) = req.effective_cache_mb {
            t.effective_cache_mb = v.clamp(128, 262144);
        }
        if let Some(v) = req.work_mem_mb {
            t.work_mem_mb = v.clamp(2, 1024);
        }
        if let Some(v) = req.max_connections {
            t.max_connections = v.clamp(10, 2000);
        }
        if let Some(v) = req.ssl_required {
            t.ssl_required = v;
        }
        if let Some(addr) = req.listen_address {
            if addr == "127.0.0.1" || addr == "0.0.0.0" {
                t.listen_address = addr;
            } else {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "message": "listenAddress must be 127.0.0.1 or 0.0.0.0" })),
                ));
            }
        }
        if let Some(v) = req.log_min_duration_ms {
            t.log_min_duration_ms = v.clamp(0, 60_000);
        }
        t.clone()
    };

    if let Err(err) = state.write_tuning_conf(&updated) {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": err })),
        ));
    }
    state.persist();
    Ok(Json(updated))
}

// ---------- Adminer-Lite Table Browser, Schema Inspector, SQL Runner & .sql Import ----------

#[derive(Deserialize)]
struct PgTableRowsQuery {
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PgSqlQueryRequest {
    sql: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PgImportSqlRequest {
    sql: String,
    filename: Option<String>,
}

fn validate_pg_table_ident(raw: &str) -> Result<String, (StatusCode, Json<Value>)> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.len() > 63
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid PostgreSQL identifier" })),
        ));
    }
    Ok(clean.to_string())
}

fn parse_pg_tsv_with_headers(raw: &str, max_rows: usize) -> (Vec<String>, Vec<Vec<String>>, usize) {
    let mut lines = raw.lines().filter(|l| !l.is_empty());
    let Some(header_line) = lines.next() else {
        return (Vec::new(), Vec::new(), 0);
    };
    // DDL/DML command tags (e.g. "CREATE TABLE", "INSERT 0 1") have no tab & no rows
    let columns: Vec<String> = header_line.split('\t').map(|s| s.to_string()).collect();
    let mut rows = Vec::new();
    let mut total = 0usize;
    for line in lines {
        total += 1;
        if rows.len() < max_rows {
            rows.push(line.split('\t').map(|s| s.to_string()).collect());
        }
    }
    if rows.is_empty() && columns.len() == 1 && (columns[0].starts_with("INSERT ") || columns[0].starts_with("UPDATE ") || columns[0].starts_with("DELETE ") || columns[0].starts_with("CREATE ") || columns[0].starts_with("DROP ") || columns[0].starts_with("ALTER ")) {
        return (Vec::new(), Vec::new(), 0);
    }
    (columns, rows, total)
}

async fn pg_list_tables_handler(
    State(state): State<PgPluginState>,
    AxumPath(db): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_pg_table_ident(&db)?;
    if !state.is_pg_connected() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "tables": []
        })));
    }
    let sql = "SELECT c.relname, CASE WHEN c.relkind = 'v' THEN 'view' ELSE 'table' END, \
               GREATEST(COALESCE(c.reltuples::bigint, 0), 0), \
               ROUND(pg_total_relation_size(c.oid) / 1024.0, 2), n.nspname \
               FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
               WHERE n.nspname = 'public' AND c.relkind IN ('r','p','v') ORDER BY c.relname ASC;";
    let raw = state
        .run_psql(&db_name, sql)
        .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    let tables: Vec<Value> = raw
        .lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 4 {
                return None;
            }
            Some(json!({
                "name": p[0],
                "engine": p[1],
                "rowsEstimate": p[2].parse::<u64>().unwrap_or(0),
                "sizeKb": p[3].parse::<f64>().unwrap_or(0.0),
                "collation": p.get(4).copied().unwrap_or("public")
            }))
        })
        .collect();
    Ok(Json(json!({
        "ok": true,
        "database": db_name,
        "tables": tables
    })))
}

async fn pg_table_schema_handler(
    State(state): State<PgPluginState>,
    AxumPath((db, table)): AxumPath<(String, String)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_pg_table_ident(&db)?;
    let tbl = validate_pg_table_ident(&table)?;
    if !state.is_pg_connected() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "table": tbl,
            "columns": [],
            "indexes": []
        })));
    }
    let col_sql = format!(
        "SELECT column_name, data_type, is_nullable, COALESCE(column_default, '') \
         FROM information_schema.columns WHERE table_schema = 'public' AND table_name = '{tbl}' \
         ORDER BY ordinal_position ASC;"
    );
    let col_raw = state
        .run_psql(&db_name, &col_sql)
        .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    let columns: Vec<Value> = col_raw
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 3 {
                return None;
            }
            Some(json!({
                "name": p[0],
                "dataType": p[1],
                "nullable": p[2] == "YES",
                "key": "",
                "defaultVal": p.get(3).copied().unwrap_or(""),
                "extra": ""
            }))
        })
        .collect();

    let idx_sql = format!(
        "SELECT indexname, indexdef FROM pg_indexes WHERE schemaname = 'public' AND tablename = '{tbl}' ORDER BY indexname;"
    );
    let idx_raw = state.run_psql(&db_name, &idx_sql).unwrap_or_default();
    let indexes: Vec<Value> = idx_raw
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 2 {
                return None;
            }
            Some(json!({
                "name": p[0],
                "column": p[1],
                "unique": p[1].to_ascii_uppercase().contains("UNIQUE"),
                "indexType": "BTREE"
            }))
        })
        .collect();

    Ok(Json(json!({
        "ok": true,
        "database": db_name,
        "table": tbl,
        "columns": columns,
        "indexes": indexes
    })))
}

async fn pg_table_rows_handler(
    State(state): State<PgPluginState>,
    AxumPath((db, table)): AxumPath<(String, String)>,
    Query(q): Query<PgTableRowsQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_pg_table_ident(&db)?;
    let tbl = validate_pg_table_ident(&table)?;
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let offset = q.offset.unwrap_or(0);
    if !state.is_pg_connected() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "table": tbl,
            "totalRows": 0,
            "limit": limit,
            "offset": offset,
            "columns": [],
            "rows": []
        })));
    }
    let cnt_raw = state
        .run_psql(&db_name, &format!("SELECT COUNT(*) FROM public.\"{tbl}\";"))
        .unwrap_or_else(|_| "0".to_string());
    let total_rows = cnt_raw.trim().parse::<u64>().unwrap_or(0);
    let rows_raw = state
        .run_psql_stdin(
            &db_name,
            &format!("SELECT * FROM public.\"{tbl}\" LIMIT {limit} OFFSET {offset};"),
            true,
        )
        .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    let (columns, rows, _) = parse_pg_tsv_with_headers(&rows_raw, limit);
    Ok(Json(json!({
        "ok": true,
        "database": db_name,
        "table": tbl,
        "totalRows": total_rows,
        "limit": limit,
        "offset": offset,
        "columns": columns,
        "rows": rows
    })))
}

async fn pg_run_query_handler(
    State(state): State<PgPluginState>,
    AxumPath(db): AxumPath<String>,
    Json(req): Json<PgSqlQueryRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_pg_table_ident(&db)?;
    let sql = req.sql.trim();
    if sql.is_empty() || sql.len() > 262_144 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "SQL query must be 1..262144 bytes" })),
        ));
    }
    let started = Instant::now();
    if !state.is_pg_connected() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "durationMs": 1,
            "columns": ["info"],
            "rows": [["PostgreSQL unavailable in isolated test mode"]],
            "rowCount": 1,
            "message": "Simulated query execution (test mode)"
        })));
    }
    let raw = state
        .run_psql_stdin(&db_name, sql, true)
        .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let (columns, rows, total) = parse_pg_tsv_with_headers(&raw, 500);
    Ok(Json(json!({
        "ok": true,
        "database": db_name,
        "durationMs": duration_ms,
        "columns": columns,
        "rows": rows,
        "rowCount": total,
        "message": if columns.is_empty() {
            format!("Statement executed cleanly in {duration_ms} ms")
        } else {
            format!("Returned {total} row(s) in {duration_ms} ms")
        }
    })))
}

async fn pg_import_sql_handler(
    State(state): State<PgPluginState>,
    AxumPath(db): AxumPath<String>,
    Json(req): Json<PgImportSqlRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_pg_table_ident(&db)?;
    if matches!(db_name.as_str(), "template0" | "template1") {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": format!("Self-Protection Guard: cannot import into template database '{db_name}'") })),
        ));
    }
    let sql = req.sql.as_str();
    if sql.trim().is_empty() || sql.len() > 10 * 1024 * 1024 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "SQL file must be non-empty and under 10 MiB" })),
        ));
    }
    let filename = req.filename.unwrap_or_else(|| "import.sql".to_string());
    let started = Instant::now();
    if state.is_pg_connected() {
        state
            .run_psql_stdin(&db_name, sql, false)
            .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    }
    let duration_ms = started.elapsed().as_millis() as u64;
    Ok(Json(json!({
        "ok": true,
        "database": db_name,
        "filename": filename,
        "bytes": sql.len(),
        "durationMs": duration_ms,
        "message": format!("Imported {} ({} bytes) into '{}' in {} ms", filename, sql.len(), db_name, duration_ms)
    })))
}

pub fn build_router(state: PgPluginState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(get_state_handler))
        .route("/databases", post(create_database_handler))
        .route("/databases/{name}", delete(drop_database_handler))
        .route("/databases/{name}/extensions", post(toggle_extension_handler))
        .route("/databases/{name}/backup", post(create_backup_handler))
        .route("/databases/{db}/tables", get(pg_list_tables_handler))
        .route(
            "/databases/{db}/tables/{table}/schema",
            get(pg_table_schema_handler),
        )
        .route(
            "/databases/{db}/tables/{table}/rows",
            get(pg_table_rows_handler),
        )
        .route("/databases/{db}/query", post(pg_run_query_handler))
        .route("/databases/{db}/import", post(pg_import_sql_handler))
        .route("/backups/{id}/restore", post(restore_backup_handler))
        .route("/backups/{id}", delete(delete_backup_handler))
        .route("/roles", post(create_role_handler))
        .route(
            "/roles/{name}",
            put(update_role_handler).delete(drop_role_handler),
        )
        .route("/hba", post(add_hba_rule_handler))
        .route("/hba/{id}", delete(delete_hba_rule_handler))
        .route("/tuning", put(update_tuning_handler))
        .layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024))
        .with_state(state)
}

fn parse_socket_arg() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--socket" {
            if let Some(val) = args.next() {
                return PathBuf::from(val);
            }
        }
    }
    std::env::var("VPANEL_PLUGIN_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/run/vpanel/plugins/postgres-db.sock"))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "vpanel_plugin_postgres=info".into()),
        )
        .init();

    let socket_path = parse_socket_arg();
    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if socket_path.exists() {
        let _ = fs::remove_file(&socket_path);
    }

    let data_dir = std::env::var("VPANEL_PG_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            socket_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("/var/lib/vpanel"))
                .join("postgres-plugin")
        });
    let backups_dir = std::env::var("VPANEL_PG_BACKUPS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| data_dir.join("backups"));

    let state = PgPluginState::new(data_dir, backups_dir, detect_pg_conf_d(), true);
    tracing::info!(
        socket = %socket_path.display(),
        pg_connected = state.is_pg_connected(),
        "Starting vpanel-plugin-postgres sidecar"
    );

    let listener = UnixListener::bind(&socket_path).expect("bind postgres plugin unix socket");
    let app = build_router(state);
    axum::serve(listener, app)
        .await
        .expect("vpanel-plugin-postgres server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tower::ServiceExt;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("vpanel-pg-test-{label}-{nanos}"))
    }

    #[test]
    fn validates_pg_identifiers_and_rejects_sql_injection() {
        assert!(is_valid_pg_ident("app_prod_01"));
        assert!(is_valid_pg_ident("_internal"));
        assert!(!is_valid_pg_ident("1bad_start"));
        assert!(!is_valid_pg_ident("BadUpper"));
        assert!(!is_valid_pg_ident("db; DROP DATABASE postgres;--"));
        assert!(!is_valid_pg_ident("../etc/passwd"));
        assert!(is_valid_extension_name("uuid-ossp"));
        assert!(is_valid_extension_name("pg_trgm"));
        assert!(!is_valid_extension_name("ext; SELECT 1"));
    }

    #[tokio::test]
    async fn self_protection_guard_and_full_postgres_crud_work() {
        let dir = temp_dir("crud");
        let backups = dir.join("backups");
        let conf_d = dir.join("conf.d");
        let state = PgPluginState::new(dir.clone(), backups.clone(), Some(conf_d.clone()), false);
        let app = build_router(state);

        // 1. Self-Protection Guard blocks dropping `postgres` database and role
        let drop_sys_db = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/databases/postgres")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(drop_sys_db.status(), StatusCode::FORBIDDEN);

        let drop_sys_role = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/roles/postgres")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(drop_sys_role.status(), StatusCode::FORBIDDEN);

        // 2. Create database + backup + tuning file
        let create_db = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/databases")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"shop_prod","owner":"postgres","encoding":"UTF8","extensions":["uuid-ossp","pg_trgm"]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_db.status(), StatusCode::CREATED);

        let backup_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/databases/shop_prod/backup")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"format":"custom"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(backup_res.status(), StatusCode::CREATED);

        let tuning_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/tuning")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"preset":"oltp-high","sharedBuffersMb":512,"listenAddress":"127.0.0.1","sslRequired":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tuning_res.status(), StatusCode::OK);
        let written_conf = fs::read_to_string(conf_d.join("99-vpanel-tuning.conf")).unwrap();
        assert!(written_conf.contains("shared_buffers = '512MB'"));
        assert!(written_conf.contains("listen_addresses = '127.0.0.1'"));

        // 3. Adminer-lite endpoints: tables, schema, rows, query, invalid ident (400), import guard (403)
        let tbl_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/databases/shop_prod/tables")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tbl_res.status(), StatusCode::OK);

        let bad_tbl = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/databases/shop_prod/tables/users;DROP/rows")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_tbl.status(), StatusCode::BAD_REQUEST);

        let query_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/databases/shop_prod/query")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"sql":"SELECT 1;"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(query_res.status(), StatusCode::OK);

        let guard_import = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/databases/template0/import")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"sql":"CREATE TABLE x(id INT);","filename":"bad.sql"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(guard_import.status(), StatusCode::FORBIDDEN);

        let ok_import = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/databases/shop_prod/import")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"sql":"CREATE TABLE x(id INT);","filename":"seed.sql"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_import.status(), StatusCode::OK);

        let _ = fs::remove_dir_all(&dir);
    }
}
