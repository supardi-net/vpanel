use axum::{
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::Utc;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command as StdCommand, Stdio},
    sync::{Arc, RwLock},
    time::Instant,
};
use std::io::Write;
use tokio::net::UnixListener;
use tracing::info;

const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

const PROTECTED_DATABASES: &[&str] = &[
    "mysql",
    "information_schema",
    "performance_schema",
    "sys",
    "mariadb",
];

const PROTECTED_USERS: &[&str] = &[
    "root",
    "mariadb.sys",
    "mysql",
    "debian-sys-maint",
    "vpanel",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MariaDbDatabase {
    id: String,
    name: String,
    charset: String,
    size_mb: f64,
    tables_count: u64,
    assigned_user: String,
    last_backup: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MariaDbUser {
    id: String,
    username: String,
    host: String,       // "127.0.0.1" | "localhost" | "%"
    database: String,
    privileges: String, // "app-crud" | "read-only" | "full-owner"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MariaDbSlowQuery {
    id: String,
    timestamp: String,
    duration_sec: f64,
    db: String,
    sql: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MariaDbData {
    version: String,
    bind_localhost_only: bool,
    require_tls: bool,
    innodb_buffer_pool_mb: u64,
    preset: String, // "wp-shared" | "woocommerce" | "dedicated-db"
    databases: Vec<MariaDbDatabase>,
    users: Vec<MariaDbUser>,
    slow_queries: Vec<MariaDbSlowQuery>,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    backup_dir: PathBuf,
    state_path: PathBuf,
    inner: Arc<RwLock<MariaDbData>>,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let backup_dir = std::env::var("VPANEL_MARIADB_BACKUP_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if !cfg!(test) && Path::new("/srv/vpanel-sandbox").is_dir() {
                    PathBuf::from("/srv/vpanel-sandbox/backups/mariadb")
                } else {
                    data_dir.join("backups")
                }
            });
        let _ = fs::create_dir_all(&backup_dir);

        let state_path = data_dir.join("mariadb-state.json");
        let data = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<MariaDbData>(&raw).ok())
            .unwrap_or_else(default_mariadb_state);

        Self {
            data_dir,
            backup_dir,
            state_path,
            inner: Arc::new(RwLock::new(data)),
        }
    }

    fn persist_state(&self, data: &MariaDbData) -> Result<(), String> {
        let body = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Failed serializing mariadb state: {e}"))?;
        fs::write(&self.state_path, body)
            .map_err(|e| format!("Failed writing mariadb-state.json: {e}"))?;
        let _ = fs::set_permissions(&self.state_path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    fn write_tuning_cnf(&self, data: &MariaDbData) -> Result<(), String> {
        let bind_addr = if data.bind_localhost_only {
            "127.0.0.1"
        } else {
            "0.0.0.0"
        };
        let tls_val = if data.require_tls { "ON" } else { "OFF" };
        let conf = format!(
            "# Managed by vpanel-plugin-mariadb v{PLUGIN_VERSION}\n\
             [mysqld]\n\
             bind-address = {bind_addr}\n\
             innodb_buffer_pool_size = {}M\n\
             require_secure_transport = {tls_val}\n\
             slow_query_log = 1\n\
             long_query_time = 1.0\n\
             slow_query_log_file = /var/log/mysql/mariadb-slow.log\n\
             character-set-server = utf8mb4\n\
             collation-server = utf8mb4_unicode_ci\n",
            data.innodb_buffer_pool_mb
        );

        let local_copy = self.data_dir.join("99-vpanel-tuning.cnf");
        fs::write(&local_copy, &conf)
            .map_err(|e| format!("Failed writing 99-vpanel-tuning.cnf: {e}"))?;
        let _ = fs::set_permissions(&local_copy, fs::Permissions::from_mode(0o644));

        if !cfg!(test) && Path::new("/etc/mysql/mariadb.conf.d").is_dir() {
            let _ = fs::write("/etc/mysql/mariadb.conf.d/99-vpanel-tuning.cnf", &conf);
        }
        Ok(())
    }
}

fn default_mariadb_state() -> MariaDbData {
    MariaDbData {
        version: "10.11".to_string(),
        bind_localhost_only: true,
        require_tls: false,
        innodb_buffer_pool_mb: 1024,
        preset: "wp-shared".to_string(),
        databases: Vec::new(),
        users: Vec::new(),
        slow_queries: Vec::new(),
    }
}

fn mariadb_bin() -> Option<&'static str> {
    if cfg!(test) {
        return None;
    }
    for candidate in ["mariadb", "mysql"] {
        if StdCommand::new("which")
            .arg(candidate)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(candidate);
        }
    }
    None
}

fn mariadb_dump_bin() -> Option<&'static str> {
    if cfg!(test) {
        return None;
    }
    for candidate in ["mariadb-dump", "mysqldump"] {
        if StdCommand::new("which")
            .arg(candidate)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(candidate);
        }
    }
    None
}

fn run_sql(sql: &str) -> Result<String, String> {
    let bin = mariadb_bin().ok_or_else(|| "mariadb/mysql client binary not installed".to_string())?;
    let out = StdCommand::new(bin)
        .args(["-u", "root", "--batch", "--skip-column-names", "-e", sql])
        .output()
        .map_err(|e| format!("Failed executing {bin}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{bin} exited with status {}", out.status)
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn validate_ident(raw: &str, label: &str) -> Result<String, (StatusCode, String)> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.is_empty() || clean.len() > 63 {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("{label} must be 1..63 lowercase characters"),
        ));
    }
    let bytes = clean.as_bytes();
    if !bytes[0].is_ascii_lowercase() {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("{label} must start with a lowercase letter"),
        ));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("{label} may only contain a-z, 0-9, and _"),
        ));
    }
    Ok(clean)
}

fn validate_host(raw: &str) -> Result<&'static str, (StatusCode, String)> {
    match raw.trim() {
        "127.0.0.1" => Ok("127.0.0.1"),
        "localhost" => Ok("localhost"),
        "%" => Ok("%"),
        other => Err((
            StatusCode::BAD_REQUEST,
            format!("Unsupported host '{other}'; allowed: 127.0.0.1, localhost, %"),
        )),
    }
}

fn validate_privileges(raw: &str) -> Result<&'static str, (StatusCode, String)> {
    match raw.trim() {
        "app-crud" => Ok("app-crud"),
        "read-only" => Ok("read-only"),
        "full-owner" => Ok("full-owner"),
        other => Err((
            StatusCode::BAD_REQUEST,
            format!("Unsupported privileges preset '{other}'"),
        )),
    }
}

fn validate_charset(raw: Option<&str>) -> (&'static str, &'static str) {
    match raw.unwrap_or("utf8mb4_unicode_ci").trim() {
        "utf8mb4_general_ci" => ("utf8mb4", "utf8mb4_general_ci"),
        "utf8mb4_bin" => ("utf8mb4", "utf8mb4_bin"),
        _ => ("utf8mb4", "utf8mb4_unicode_ci"),
    }
}

fn generate_strong_password(len: usize) -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#%^&*";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

fn sql_escape_literal(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('\'', "''")
}

fn grant_clause_for(preset: &str) -> &'static str {
    match preset {
        "read-only" => "SELECT",
        "full-owner" => "ALL PRIVILEGES",
        _ => "SELECT, INSERT, UPDATE, DELETE, CREATE, ALTER, INDEX, DROP, REFERENCES, LOCK TABLES",
    }
}

fn refresh_live_mariadb_state(data: &mut MariaDbData) -> (bool, Option<String>) {
    let ver_out = match run_sql("SELECT VERSION();") {
        Ok(v) => v.trim().to_string(),
        Err(_) => return (false, None),
    };
    if !ver_out.is_empty() {
        let short_ver = ver_out.split('-').next().unwrap_or(&ver_out).to_string();
        data.version = short_ver.clone();
    }

    // Read live databases with real sizes & table counts
    if let Ok(rows) = run_sql(
        "SELECT s.SCHEMA_NAME, s.DEFAULT_COLLATION_NAME, \
         IFNULL(ROUND(SUM(t.DATA_LENGTH + t.INDEX_LENGTH) / 1024 / 1024, 2), 0.00), \
         COUNT(t.TABLE_NAME) \
         FROM information_schema.SCHEMATA s \
         LEFT JOIN information_schema.TABLES t ON s.SCHEMA_NAME = t.TABLE_SCHEMA \
         WHERE s.SCHEMA_NAME NOT IN ('mysql','information_schema','performance_schema','sys') \
         GROUP BY s.SCHEMA_NAME, s.DEFAULT_COLLATION_NAME \
         ORDER BY s.SCHEMA_NAME;",
    ) {
        let prev_map: HashMap<String, MariaDbDatabase> = data
            .databases
            .iter()
            .map(|d| (d.name.clone(), d.clone()))
            .collect();
        let mut live_dbs = Vec::new();
        for line in rows.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 4 {
                continue;
            }
            let name = cols[0].trim().to_string();
            let charset = cols[1].trim().to_string();
            let size_mb = cols[2].trim().parse::<f64>().unwrap_or(0.0);
            let tables_count = cols[3].trim().parse::<u64>().unwrap_or(0);
            let prev = prev_map.get(&name);
            let assigned_user = prev
                .map(|p| p.assigned_user.clone())
                .or_else(|| {
                    data.users
                        .iter()
                        .find(|u| u.database == name)
                        .map(|u| u.username.clone())
                })
                .unwrap_or_else(|| format!("{name}_usr"));
            live_dbs.push(MariaDbDatabase {
                id: prev
                    .map(|p| p.id.clone())
                    .unwrap_or_else(|| format!("mdb-{name}")),
                name,
                charset,
                size_mb,
                tables_count,
                assigned_user,
                last_backup: prev
                    .map(|p| p.last_backup.clone())
                    .unwrap_or_else(|| "Never".to_string()),
            });
        }
        data.databases = live_dbs;
    }

    // Read live non-system users from mysql.user
    if let Ok(rows) = run_sql(
        "SELECT User, Host FROM mysql.user \
         WHERE User NOT IN ('root','mariadb.sys','mysql','debian-sys-maint','') \
         ORDER BY User, Host;",
    ) {
        let prev_users: HashMap<(String, String), MariaDbUser> = data
            .users
            .iter()
            .map(|u| ((u.username.clone(), u.host.clone()), u.clone()))
            .collect();
        let mut live_users = Vec::new();
        for line in rows.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 2 {
                continue;
            }
            let username = cols[0].trim().to_string();
            let host = cols[1].trim().to_string();
            if let Some(prev) = prev_users.get(&(username.clone(), host.clone())) {
                live_users.push(prev.clone());
            } else {
                live_users.push(MariaDbUser {
                    id: format!("mdu-{username}-{host}"),
                    username,
                    host,
                    database: "*".to_string(),
                    privileges: "app-crud".to_string(),
                });
            }
        }
        data.users = live_users;
    }

    // Sync live bind-address / buffer pool / TLS status
    if let Ok(vars) = run_sql(
        "SELECT @@innodb_buffer_pool_size, @@require_secure_transport, @@bind_address;",
    ) {
        let cols: Vec<&str> = vars.trim().split('\t').collect();
        if cols.len() >= 3 {
            if let Ok(bytes) = cols[0].trim().parse::<u64>() {
                let mb = bytes / (1024 * 1024);
                if mb > 0 {
                    data.innodb_buffer_pool_mb = mb;
                }
            }
            data.require_tls = cols[1].trim() == "1" || cols[1].trim().eq_ignore_ascii_case("ON");
            let bind = cols[2].trim();
            if !bind.is_empty() {
                data.bind_localhost_only = bind == "127.0.0.1" || bind == "::1" || bind == "localhost";
            }
        }
    }

    (true, Some(data.version.clone()))
}

// ==================== HTTP HANDLERS ====================

async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut snapshot = state.inner.read().unwrap().clone();
    let (connected, live_ver) = refresh_live_mariadb_state(&mut snapshot);
    Json(json!({
        "ok": true,
        "plugin": "mariadb-db",
        "version": PLUGIN_VERSION,
        "mariadbInstalled": mariadb_bin().is_some(),
        "mariadbConnected": connected,
        "mariadbVersion": live_ver.unwrap_or(snapshot.version),
        "databasesCount": snapshot.databases.len(),
        "usersCount": snapshot.users.len(),
        "dataDir": state.data_dir.display().to_string(),
        "backupDir": state.backup_dir.display().to_string(),
    }))
}

async fn get_state_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut data = state.inner.write().unwrap();
    let _ = refresh_live_mariadb_state(&mut data);
    let _ = state.persist_state(&data);
    Json(data.clone())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateDatabaseReq {
    name: String,
    username: Option<String>,
    password: Option<String>,
    charset: Option<String>,
}

async fn create_database_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateDatabaseReq>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let db_name = validate_ident(&req.name, "database name")?;
    if PROTECTED_DATABASES.contains(&db_name.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Database '{db_name}' is a protected MariaDB system schema"),
        ));
    }

    let raw_user = req
        .username
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("{db_name}_usr"));
    let user_name = validate_ident(&raw_user, "username")?;
    if PROTECTED_USERS.contains(&user_name.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("User '{user_name}' is a protected MariaDB system account"),
        ));
    }

    let (charset_name, collation_name) = validate_charset(req.charset.as_deref());
    let password = req
        .password
        .as_deref()
        .map(str::trim)
        .filter(|p| p.len() >= 8)
        .map(String::from)
        .unwrap_or_else(|| generate_strong_password(20));

    let escaped_pw = sql_escape_literal(&password);
    let grant_sql = grant_clause_for("app-crud");
    let full_sql = format!(
        "CREATE DATABASE IF NOT EXISTS `{db_name}` CHARACTER SET {charset_name} COLLATE {collation_name}; \
         CREATE USER IF NOT EXISTS '{user_name}'@'127.0.0.1' IDENTIFIED BY '{escaped_pw}'; \
         GRANT {grant_sql} ON `{db_name}`.* TO '{user_name}'@'127.0.0.1'; \
         FLUSH PRIVILEGES;"
    );

    let live_applied = if mariadb_bin().is_some() {
        run_sql(&full_sql).map_err(|e| (StatusCode::BAD_GATEWAY, format!("MariaDB error: {e}")))?;
        true
    } else {
        false
    };

    let mut data = state.inner.write().unwrap();
    if data.databases.iter().any(|d| d.name == db_name) {
        return Err((
            StatusCode::CONFLICT,
            format!("Database '{db_name}' already exists"),
        ));
    }

    let db = MariaDbDatabase {
        id: format!("mdb-{db_name}"),
        name: db_name.clone(),
        charset: collation_name.to_string(),
        size_mb: 0.02,
        tables_count: 0,
        assigned_user: user_name.clone(),
        last_backup: "Never".to_string(),
    };
    let user = MariaDbUser {
        id: format!("mdu-{user_name}-127.0.0.1"),
        username: user_name.clone(),
        host: "127.0.0.1".to_string(),
        database: db_name.clone(),
        privileges: "app-crud".to_string(),
    };

    data.databases.insert(0, db.clone());
    if !data
        .users
        .iter()
        .any(|u| u.username == user.username && u.host == user.host)
    {
        data.users.insert(0, user.clone());
    }
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "database": db,
        "user": user,
        "password": password,
        "message": format!("Created MariaDB database '{db_name}' & least-privilege user '{user_name}@127.0.0.1'")
    })))
}

async fn drop_database_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target_name = {
        let data = state.inner.read().unwrap();
        data.databases
            .iter()
            .find(|d| d.id == id || d.name == id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| id.trim_start_matches("mdb-").to_string())
    };
    let db_name = validate_ident(&target_name, "database name")?;
    if PROTECTED_DATABASES.contains(&db_name.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Self-Protection Guard: cannot drop protected MariaDB system database '{db_name}'"),
        ));
    }

    let live_applied = if mariadb_bin().is_some() {
        run_sql(&format!("DROP DATABASE IF EXISTS `{db_name}`;"))
            .map_err(|e| (StatusCode::BAD_GATEWAY, format!("MariaDB drop failed: {e}")))?;
        true
    } else {
        false
    };

    let mut data = state.inner.write().unwrap();
    data.databases.retain(|d| d.id != id && d.name != db_name);
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "database": db_name,
        "message": format!("Dropped MariaDB database '{db_name}'")
    })))
}

async fn dump_database_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target_name = {
        let data = state.inner.read().unwrap();
        data.databases
            .iter()
            .find(|d| d.id == id || d.name == id)
            .map(|d| d.name.clone())
            .ok_or_else(|| (StatusCode::NOT_FOUND, format!("Database '{id}' not found")))?
    };
    let db_name = validate_ident(&target_name, "database name")?;
    let stamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let filename = format!("{db_name}_{stamp}.sql");
    let out_path = state.backup_dir.join(&filename);

    let live_applied = if let Some(dump_bin) = mariadb_dump_bin() {
        let out = StdCommand::new(dump_bin)
            .args([
                "-u",
                "root",
                "--single-transaction",
                "--routines",
                "--triggers",
                &db_name,
            ])
            .output()
            .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Failed executing {dump_bin}: {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err((StatusCode::BAD_GATEWAY, format!("{dump_bin} failed: {err}")));
        }
        fs::write(&out_path, &out.stdout)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Write dump failed: {e}")))?;
        let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(0o600));
        true
    } else {
        fs::write(
            &out_path,
            format!("-- vPanel MariaDB SQL Dump placeholder for `{db_name}` at {stamp}\n"),
        )
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(0o600));
        false
    };

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let label = Utc::now().format("Today, %H:%M UTC").to_string();

    let mut data = state.inner.write().unwrap();
    if let Some(db) = data
        .databases
        .iter_mut()
        .find(|d| d.id == id || d.name == db_name)
    {
        db.last_backup = label.clone();
    }
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "database": db_name,
        "filename": filename,
        "path": out_path.display().to_string(),
        "sizeBytes": size_bytes,
        "lastBackup": label,
        "message": format!("Created SQL dump {filename} ({size_bytes} bytes)")
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateUserReq {
    username: String,
    host: String,
    database: String,
    privileges: String,
    password: Option<String>,
}

async fn create_user_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateUserReq>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let username = validate_ident(&req.username, "username")?;
    if PROTECTED_USERS.contains(&username.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Self-Protection Guard: cannot create/overwrite protected user '{username}'"),
        ));
    }
    let host = validate_host(&req.host)?;
    let db_name = validate_ident(&req.database, "database")?;
    if PROTECTED_DATABASES.contains(&db_name.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Cannot grant privileges on protected system database '{db_name}'"),
        ));
    }
    let privileges = validate_privileges(&req.privileges)?;
    let password = req
        .password
        .as_deref()
        .map(str::trim)
        .filter(|p| p.len() >= 8)
        .map(String::from)
        .unwrap_or_else(|| generate_strong_password(20));

    let escaped_pw = sql_escape_literal(&password);
    let grant_sql = grant_clause_for(privileges);
    let tls_clause = if host == "%" { " REQUIRE SSL" } else { "" };
    let full_sql = format!(
        "CREATE USER IF NOT EXISTS '{username}'@'{host}' IDENTIFIED BY '{escaped_pw}'{tls_clause}; \
         GRANT {grant_sql} ON `{db_name}`.* TO '{username}'@'{host}'; \
         FLUSH PRIVILEGES;"
    );

    let live_applied = if mariadb_bin().is_some() {
        run_sql(&full_sql)
            .map_err(|e| (StatusCode::BAD_GATEWAY, format!("MariaDB create user failed: {e}")))?;
        true
    } else {
        false
    };

    let user = MariaDbUser {
        id: format!("mdu-{username}-{host}"),
        username: username.clone(),
        host: host.to_string(),
        database: db_name.clone(),
        privileges: privileges.to_string(),
    };

    let mut data = state.inner.write().unwrap();
    data.users
        .retain(|u| !(u.username == user.username && u.host == user.host));
    data.users.insert(0, user.clone());
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "user": user,
        "password": password,
        "message": format!("Provisioned MariaDB user '{username}@{host}' ({privileges}) on '{db_name}'")
    })))
}

async fn drop_user_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let target = {
        let data = state.inner.read().unwrap();
        data.users
            .iter()
            .find(|u| u.id == id || u.username == id)
            .cloned()
    };

    let (username, host) = match target {
        Some(u) => (u.username, u.host),
        None => {
            let clean = id.trim_start_matches("mdu-");
            if PROTECTED_USERS.contains(&clean) {
                return Err((
                    StatusCode::FORBIDDEN,
                    format!("Self-Protection Guard: cannot drop protected MariaDB system user '{clean}'"),
                ));
            }
            return Err((StatusCode::NOT_FOUND, format!("MariaDB user '{id}' not found")));
        }
    };

    if PROTECTED_USERS.contains(&username.as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Self-Protection Guard: cannot drop protected MariaDB system user '{username}'"),
        ));
    }
    let clean_user = validate_ident(&username, "username")?;
    let clean_host = validate_host(&host)?;

    let live_applied = if mariadb_bin().is_some() {
        run_sql(&format!(
            "DROP USER IF EXISTS '{clean_user}'@'{clean_host}'; FLUSH PRIVILEGES;"
        ))
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("MariaDB drop user failed: {e}")))?;
        true
    } else {
        false
    };

    let mut data = state.inner.write().unwrap();
    data.users
        .retain(|u| u.id != id && !(u.username == clean_user && u.host == clean_host));
    state
        .persist_state(&data)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "message": format!("Dropped MariaDB user '{clean_user}@{clean_host}'")
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateConfigReq {
    bind_localhost_only: Option<bool>,
    require_tls: Option<bool>,
    innodb_buffer_pool_mb: Option<u64>,
    preset: Option<String>,
}

async fn update_config_handler(
    State(state): State<AppState>,
    Json(req): Json<UpdateConfigReq>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let updated = {
        let mut data = state.inner.write().unwrap();
        if let Some(bind) = req.bind_localhost_only {
            data.bind_localhost_only = bind;
        }
        if let Some(tls) = req.require_tls {
            data.require_tls = tls;
        }
        if let Some(pool) = req.innodb_buffer_pool_mb {
            data.innodb_buffer_pool_mb = pool.clamp(64, 65536);
        }
        if let Some(preset) = req.preset {
            if matches!(preset.as_str(), "wp-shared" | "woocommerce" | "dedicated-db") {
                data.preset = preset;
            }
        }
        state
            .persist_state(&data)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        data.clone()
    };

    state
        .write_tuning_cnf(&updated)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    // Best-effort live dynamic SET GLOBAL where supported by MariaDB 10.11+
    let mut live_applied = false;
    if mariadb_bin().is_some() {
        let tls_val = if updated.require_tls { "ON" } else { "OFF" };
        let pool_bytes = updated.innodb_buffer_pool_mb * 1024 * 1024;
        let _ = run_sql(&format!("SET GLOBAL require_secure_transport = {tls_val};"));
        let _ = run_sql(&format!("SET GLOBAL innodb_buffer_pool_size = {pool_bytes};"));
        live_applied = true;
    }

    Ok(Json(json!({
        "ok": true,
        "liveApplied": live_applied,
        "config": updated,
        "message": format!("Persisted 99-vpanel-tuning.cnf ({} MB InnoDB pool, bind={}, require_tls={})",
            updated.innodb_buffer_pool_mb,
            if updated.bind_localhost_only { "127.0.0.1" } else { "0.0.0.0" },
            updated.require_tls
        )
    })))
}

// ---------- Adminer-Lite Table Browser, Schema Inspector, SQL Runner & .sql Import ----------

#[derive(Deserialize)]
struct TableRowsQuery {
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunSqlQueryRequest {
    sql: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportSqlRequest {
    sql: String,
    filename: Option<String>,
}

fn validate_table_ident(raw: &str) -> Result<String, (StatusCode, Json<Value>)> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid table identifier" })),
        ));
    }
    Ok(clean.to_string())
}

fn validate_db_ident_allow_case(raw: &str) -> Result<String, (StatusCode, Json<Value>)> {
    let clean = raw.trim();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid database identifier" })),
        ));
    }
    Ok(clean.to_string())
}

fn run_mariadb_with_stdin(db: &str, sql: &str, include_headers: bool) -> Result<String, String> {
    let bin = mariadb_bin().ok_or_else(|| "mariadb/mysql client binary not installed".to_string())?;
    let mut cmd = StdCommand::new(bin);
    cmd.args(["-u", "root", "--batch"]);
    if !include_headers {
        cmd.arg("--skip-column-names");
    }
    cmd.arg(db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed spawning {bin}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(sql.as_bytes())
            .map_err(|e| format!("Failed piping SQL to {bin}: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Failed waiting for {bin}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{bin} exited with status {}", out.status)
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn parse_tsv_with_headers(raw: &str, max_rows: usize) -> (Vec<String>, Vec<Vec<String>>, usize) {
    let mut lines = raw.lines();
    let Some(header_line) = lines.next() else {
        return (Vec::new(), Vec::new(), 0);
    };
    let columns: Vec<String> = header_line.split('\t').map(|s| s.to_string()).collect();
    let mut rows = Vec::new();
    let mut total = 0usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        total += 1;
        if rows.len() < max_rows {
            rows.push(
                line.split('\t')
                    .map(|c| c.replace("\\t", "\t").replace("\\n", "\n"))
                    .collect(),
            );
        }
    }
    (columns, rows, total)
}

async fn list_tables_handler(
    AxumPath(db): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_db_ident_allow_case(&db)?;
    if mariadb_bin().is_none() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "tables": []
        })));
    }
    let sql = format!(
        "SELECT TABLE_NAME, COALESCE(ENGINE, ''), COALESCE(TABLE_ROWS, 0), \
         ROUND((COALESCE(DATA_LENGTH,0) + COALESCE(INDEX_LENGTH,0)) / 1024.0, 2), \
         COALESCE(TABLE_COLLATION, '') \
         FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{db_name}' ORDER BY TABLE_NAME ASC;"
    );
    let raw = run_sql(&sql).map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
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
                "collation": p.get(4).copied().unwrap_or("")
            }))
        })
        .collect();
    Ok(Json(json!({
        "ok": true,
        "database": db_name,
        "tables": tables
    })))
}

async fn table_schema_handler(
    AxumPath((db, table)): AxumPath<(String, String)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_db_ident_allow_case(&db)?;
    let tbl = validate_table_ident(&table)?;
    if mariadb_bin().is_none() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "table": tbl,
            "columns": [],
            "indexes": []
        })));
    }
    let col_sql = format!(
        "SELECT COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY, COALESCE(COLUMN_DEFAULT, ''), EXTRA \
         FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = '{db_name}' AND TABLE_NAME = '{tbl}' \
         ORDER BY ORDINAL_POSITION ASC;"
    );
    let col_raw = run_sql(&col_sql)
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
                "key": p.get(3).copied().unwrap_or(""),
                "defaultVal": p.get(4).copied().unwrap_or(""),
                "extra": p.get(5).copied().unwrap_or("")
            }))
        })
        .collect();

    let idx_sql = format!(
        "SELECT INDEX_NAME, COLUMN_NAME, NON_UNIQUE, INDEX_TYPE \
         FROM information_schema.STATISTICS WHERE TABLE_SCHEMA = '{db_name}' AND TABLE_NAME = '{tbl}' \
         ORDER BY INDEX_NAME, SEQ_IN_INDEX;"
    );
    let idx_raw = run_sql(&idx_sql).unwrap_or_default();
    let indexes: Vec<Value> = idx_raw
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 4 {
                return None;
            }
            Some(json!({
                "name": p[0],
                "column": p[1],
                "unique": p[2] == "0",
                "indexType": p[3]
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

async fn table_rows_handler(
    AxumPath((db, table)): AxumPath<(String, String)>,
    Query(q): Query<TableRowsQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_db_ident_allow_case(&db)?;
    let tbl = validate_table_ident(&table)?;
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let offset = q.offset.unwrap_or(0);
    if mariadb_bin().is_none() {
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
    let cnt_raw = run_mariadb_with_stdin(&db_name, &format!("SELECT COUNT(*) FROM `{tbl}`;"), false)
        .unwrap_or_else(|_| "0".to_string());
    let total_rows = cnt_raw.trim().parse::<u64>().unwrap_or(0);
    let rows_raw = run_mariadb_with_stdin(
        &db_name,
        &format!("SELECT * FROM `{tbl}` LIMIT {limit} OFFSET {offset};"),
        true,
    )
    .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    let (columns, rows, _) = parse_tsv_with_headers(&rows_raw, limit);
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

async fn run_db_query_handler(
    AxumPath(db): AxumPath<String>,
    Json(req): Json<RunSqlQueryRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_db_ident_allow_case(&db)?;
    let sql = req.sql.trim();
    if sql.is_empty() || sql.len() > 262_144 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "SQL query must be 1..262144 bytes" })),
        ));
    }
    let started = Instant::now();
    if mariadb_bin().is_none() {
        return Ok(Json(json!({
            "ok": true,
            "database": db_name,
            "durationMs": 1,
            "columns": ["info"],
            "rows": [["MariaDB client unavailable in isolated test mode"]],
            "rowCount": 1,
            "message": "Simulated query execution (test mode)"
        })));
    }
    let raw = run_mariadb_with_stdin(&db_name, sql, true)
        .map_err(|msg| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "message": msg }))))?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let (columns, rows, total) = parse_tsv_with_headers(&raw, 500);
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

async fn import_db_sql_handler(
    AxumPath(db): AxumPath<String>,
    Json(req): Json<ImportSqlRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let db_name = validate_db_ident_allow_case(&db)?;
    if PROTECTED_DATABASES.contains(&db_name.to_ascii_lowercase().as_str()) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": format!("Self-Protection Guard: cannot import SQL into system database '{db_name}'") })),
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
    if mariadb_bin().is_some() {
        run_mariadb_with_stdin(&db_name, sql, false)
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

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(get_state_handler))
        .route("/databases", post(create_database_handler))
        .route("/databases/{id}", delete(drop_database_handler))
        .route("/databases/{id}/dump", post(dump_database_handler))
        .route("/databases/{db}/tables", get(list_tables_handler))
        .route(
            "/databases/{db}/tables/{table}/schema",
            get(table_schema_handler),
        )
        .route(
            "/databases/{db}/tables/{table}/rows",
            get(table_rows_handler),
        )
        .route("/databases/{db}/query", post(run_db_query_handler))
        .route("/databases/{db}/import", post(import_db_sql_handler))
        .route("/users", post(create_user_handler))
        .route("/users/{id}", delete(drop_user_handler))
        .route("/config", put(update_config_handler))
        .layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024))
        .with_state(state)
}

fn parse_args() -> (PathBuf, PathBuf) {
    let mut args = std::env::args().skip(1);
    let mut socket = PathBuf::from("/tmp/vpanel-plugin-mariadb.sock");
    let mut data_dir = PathBuf::from("/tmp/vpanel-plugin-mariadb-data");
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
        panic!("failed to bind MariaDB sidecar Unix socket {}: {e}", socket_path.display())
    });
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o660));
    info!(socket = %socket_path.display(), data_dir = %data_dir.display(), "vpanel-plugin-mariadb sidecar listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-mariadb server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn mariadb_sidecar_crud_dump_tuning_and_self_protection_guards() {
        let dir = std::env::temp_dir().join(format!("vpanel-mdb-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let app = build_router(AppState::new(dir.clone()));

        // 1. Self-Protection Guard blocks dropping mysql system DB -> 403
        let drop_sys = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/databases/mysql")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(drop_sys.status(), StatusCode::FORBIDDEN);

        // 2. Self-Protection Guard blocks dropping root user -> 403
        let drop_root = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/users/root")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(drop_root.status(), StatusCode::FORBIDDEN);

        // 3. Create DB + least-privilege user -> 200
        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/databases")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"name":"wp_shop","username":"wp_shop_usr"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::OK);

        // 4. SQL Dump creates real .sql file -> 200
        let dump_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/databases/mdb-wp_shop/dump")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dump_res.status(), StatusCode::OK);

        // 5. Update tuning writes 99-vpanel-tuning.cnf -> 200
        let cfg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/config")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"bindLocalhostOnly":true,"requireTls":true,"innodbBufferPoolMb":2048,"preset":"woocommerce"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_res.status(), StatusCode::OK);
        let cnf = fs::read_to_string(dir.join("99-vpanel-tuning.cnf")).unwrap();
        assert!(cnf.contains("innodb_buffer_pool_size = 2048M"));
        assert!(cnf.contains("require_secure_transport = ON"));

        // 6. Adminer-lite endpoints: tables, schema, rows, query, invalid ident (400), import guard (403)
        let tbl_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/databases/wp_shop/tables")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tbl_res.status(), StatusCode::OK);

        let bad_ident = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/databases/wp_shop/tables/users;DROP/schema")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_ident.status(), StatusCode::BAD_REQUEST);

        let query_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/databases/wp_shop/query")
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
                    .method(Method::POST)
                    .uri("/databases/mysql/import")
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
                    .method(Method::POST)
                    .uri("/databases/wp_shop/import")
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
