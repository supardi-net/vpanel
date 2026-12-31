use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

const ENC_PREFIX: &str = "enc:v1:";

#[derive(Debug, Clone)]
pub struct PersistedFleetNode {
    pub id: String,
    pub name: String,
    pub endpoint: String,
    pub bearer_token: Option<String>,
    pub region: String,
    pub connection_mode: String,
    pub status: String,
    pub hostname: Option<String>,
    pub version: Option<String>,
    pub last_checked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    pub id: String,
    pub timestamp: String,
    pub actor: String,
    pub source_ip: String,
    pub category: String,
    pub action: String,
    pub target: String,
    pub status: String,
}

/// Matches `AlertChannel` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertChannelRecord {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub channel_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway: Option<String>,
    pub target: String,
    pub enabled: bool,
    pub events: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_tested: Option<String>,
}

/// Matches `SystemMailerConfig` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMailerRecord {
    pub mode: String,
    pub provider_preset: String,
    pub host: String,
    pub port: u16,
    pub encryption: String,
    pub username: String,
    pub from_address: String,
    pub from_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_tested: Option<String>,
}

impl Default for SystemMailerRecord {
    fn default() -> Self {
        Self {
            mode: "disabled".to_string(),
            provider_preset: "resend".to_string(),
            host: "smtp.resend.com".to_string(),
            port: 587,
            encryption: "starttls".to_string(),
            username: "resend".to_string(),
            from_address: "noreply@vpanel.dev".to_string(),
            from_name: "vPanel Control Plane".to_string(),
            last_tested: None,
        }
    }
}

/// Matches `WebhookDelivery` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookDeliveryRecord {
    pub id: String,
    pub timestamp: String,
    pub source: String,
    pub branch: String,
    pub commit_sha: String,
    pub http_status: u16,
    pub duration_ms: u64,
    pub message: String,
}

/// Matches `DeployWebhook` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployWebhookView {
    pub id: String,
    pub name: String,
    pub source: String,
    pub target_type: String,
    pub target_name: String,
    pub branch: String,
    pub secret_prefix: String,
    pub endpoint_path: String,
    pub verify_hmac: bool,
    pub enabled: bool,
    pub last_triggered: String,
    pub last_status: String,
    pub deliveries: Vec<WebhookDeliveryRecord>,
}

#[derive(Debug, Clone)]
pub struct StoredDeployWebhook {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub source: String,
    pub target_type: String,
    pub target_name: String,
    pub branch: String,
    pub secret_plain: String,
    pub secret_prefix: String,
    pub endpoint_path: String,
    pub verify_hmac: bool,
    pub enabled: bool,
    pub last_triggered: String,
    pub last_status: String,
}

/// Matches `HostingPackageFeatures` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostingPackageFeaturesRecord {
    pub ssh_access: bool,
    pub wp_staging: bool,
    pub git_webhooks: bool,
    pub redis_cache: bool,
    pub cron_jobs: bool,
    pub webmail_sso: bool,
}

/// Matches `HostingPackage` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostingPackageRecord {
    pub id: String,
    pub name: String,
    pub disk_quota_gb: u32,
    pub bandwidth_gb: u32,
    pub max_inodes: u64,
    pub max_domains: u32,
    pub max_databases: u32,
    pub max_mailboxes: u32,
    pub cpu_cores_limit: u32,
    pub ram_limit_gb: u32,
    pub features: HostingPackageFeaturesRecord,
}

/// Matches `HostingTenant` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostingTenantRecord {
    pub id: String,
    pub username: String,
    pub owner_email: String,
    pub primary_domain: String,
    pub addon_domains: Vec<String>,
    pub package_id: String,
    pub disk_used_gb: f64,
    pub bandwidth_used_gb: f64,
    pub inodes_used: u64,
    pub domains_count: u32,
    pub databases_count: u32,
    pub mailboxes_count: u32,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suspend_reason: Option<String>,
    pub isolated_cgroup: bool,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct PortalSessionRecord {
    pub id: String,
    pub tenant_id: String,
    pub impersonated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertWatchdogPolicyRecord {
    pub enabled: bool,
    pub cpu_threshold_pct: u32,
    pub ram_threshold_pct: u32,
    pub disk_threshold_pct: u32,
    pub ssl_expiry_days: u32,
    pub cooldown_mins: u32,
    pub check_interval_secs: u64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertIncidentRecord {
    pub id: String,
    pub timestamp: String,
    pub event: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub channels_notified: u32,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostingBillingConfigRecord {
    pub api_key_prefix: String,
    pub webhook_url: String,
    pub cgroup_isolation_default: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostingBillingLogRecord {
    pub id: String,
    pub timestamp: String,
    pub provider: String,
    pub action: String,
    pub account: String,
    pub status: String,
    pub detail: String,
}

fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    hex::encode(digest)
}

fn generate_billing_api_key() -> (String, String) {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    let raw = format!("vpb_{}", hex::encode(bytes));
    let prefix = format!("{}…{}", &raw[..10], &raw[raw.len() - 4..]);
    (raw, prefix)
}

#[derive(Clone)]
pub struct ControlPlaneDb {
    conn: Arc<Mutex<Connection>>,
    cipher_key: [u8; 32],
}

fn set_unix_mode(path: &Path, mode: u32) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

fn load_or_create_master_key(data_dir: &Path) -> [u8; 32] {
    if let Ok(env_key) = std::env::var("VPANEL_MASTER_KEY") {
        let trimmed = env_key.trim();
        if !trimmed.is_empty() {
            let hash = Sha256::digest(trimmed.as_bytes());
            let mut key = [0u8; 32];
            key.copy_from_slice(&hash);
            return key;
        }
    }
    let key_path = data_dir.join("master.key");
    if let Ok(raw) = fs::read(&key_path) {
        if raw.len() == 32 {
            set_unix_mode(&key_path, 0o600);
            let mut key = [0u8; 32];
            key.copy_from_slice(&raw);
            return key;
        }
    }
    let mut key = [0u8; 32];
    OsRng.fill_bytes(&mut key);
    let tmp = data_dir.join("master.key.tmp");
    if fs::write(&tmp, key).is_ok() {
        set_unix_mode(&tmp, 0o600);
        let _ = fs::rename(&tmp, &key_path);
        set_unix_mode(&key_path, 0o600);
    }
    key
}

impl ControlPlaneDb {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(data_dir)
            .map_err(|e| format!("failed to create data dir {}: {e}", data_dir.display()))?;
        set_unix_mode(data_dir, 0o700);
        let cipher_key = load_or_create_master_key(data_dir);
        let db_path = data_dir.join("vpanel.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("failed to open SQLite DB {}: {e}", db_path.display()))?;
        let db = Self::init_schema(conn, cipher_key)?;
        set_unix_mode(&db_path, 0o600);
        set_unix_mode(&data_dir.join("vpanel.db-wal"), 0o600);
        set_unix_mode(&data_dir.join("vpanel.db-shm"), 0o600);
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("failed to open memory DB: {e}"))?;
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        Self::init_schema(conn, key)
    }

    fn encrypt_secret(&self, plaintext: &str) -> String {
        if plaintext.is_empty() || plaintext.starts_with(ENC_PREFIX) {
            return plaintext.to_string();
        }
        let cipher = Aes256Gcm::new_from_slice(&self.cipher_key).expect("32-byte AES-256 key");
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        match cipher.encrypt(nonce, plaintext.as_bytes()) {
            Ok(ct) => {
                let mut combined = Vec::with_capacity(12 + ct.len());
                combined.extend_from_slice(&nonce_bytes);
                combined.extend_from_slice(&ct);
                format!("{ENC_PREFIX}{}", BASE64.encode(combined))
            }
            Err(_) => plaintext.to_string(),
        }
    }

    fn decrypt_secret(&self, stored: &str) -> String {
        let Some(b64) = stored.strip_prefix(ENC_PREFIX) else {
            // Backward compatibility for legacy pre-encryption rows
            return stored.to_string();
        };
        let Ok(raw) = BASE64.decode(b64) else {
            return String::new();
        };
        if raw.len() < 13 {
            return String::new();
        }
        let (nonce_bytes, ct) = raw.split_at(12);
        let cipher = Aes256Gcm::new_from_slice(&self.cipher_key).expect("32-byte AES-256 key");
        cipher
            .decrypt(Nonce::from_slice(nonce_bytes), ct)
            .ok()
            .and_then(|pt| String::from_utf8(pt).ok())
            .unwrap_or_default()
    }

    fn init_schema(conn: Connection, cipher_key: [u8; 32]) -> Result<Self, String> {
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA secure_delete = ON;
            PRAGMA busy_timeout = 5000;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS fleet_nodes (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                endpoint TEXT NOT NULL,
                bearer_token TEXT,
                region TEXT NOT NULL,
                connection_mode TEXT NOT NULL,
                status TEXT NOT NULL,
                hostname TEXT,
                version TEXT,
                last_checked TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS audit_logs (
                id TEXT PRIMARY KEY,
                timestamp TEXT NOT NULL,
                actor TEXT NOT NULL,
                source_ip TEXT NOT NULL,
                category TEXT NOT NULL,
                action TEXT NOT NULL,
                target TEXT NOT NULL,
                status TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS alert_channels (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                channel_type TEXT NOT NULL,
                gateway TEXT,
                target TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                events_json TEXT NOT NULL,
                last_tested TEXT
            );

            CREATE TABLE IF NOT EXISTS system_mailer (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                mode TEXT NOT NULL,
                provider_preset TEXT NOT NULL,
                host TEXT NOT NULL,
                port INTEGER NOT NULL,
                encryption TEXT NOT NULL,
                username TEXT NOT NULL,
                from_address TEXT NOT NULL,
                from_name TEXT NOT NULL,
                last_tested TEXT
            );

            CREATE TABLE IF NOT EXISTS deploy_webhooks (
                id TEXT PRIMARY KEY,
                slug TEXT UNIQUE NOT NULL,
                name TEXT NOT NULL,
                source TEXT NOT NULL,
                target_type TEXT NOT NULL,
                target_name TEXT NOT NULL,
                branch TEXT NOT NULL,
                secret_plain TEXT NOT NULL,
                secret_prefix TEXT NOT NULL,
                endpoint_path TEXT NOT NULL,
                verify_hmac INTEGER NOT NULL DEFAULT 1,
                enabled INTEGER NOT NULL DEFAULT 1,
                last_triggered TEXT NOT NULL,
                last_status TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS webhook_deliveries (
                id TEXT PRIMARY KEY,
                webhook_id TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                source TEXT NOT NULL,
                branch TEXT NOT NULL,
                commit_sha TEXT NOT NULL,
                http_status INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                message TEXT NOT NULL,
                FOREIGN KEY (webhook_id) REFERENCES deploy_webhooks(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS hosting_packages (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                disk_quota_gb INTEGER NOT NULL,
                bandwidth_gb INTEGER NOT NULL,
                max_inodes INTEGER NOT NULL,
                max_domains INTEGER NOT NULL,
                max_databases INTEGER NOT NULL,
                max_mailboxes INTEGER NOT NULL,
                cpu_cores_limit INTEGER NOT NULL,
                ram_limit_gb INTEGER NOT NULL,
                features_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS hosting_tenants (
                id TEXT PRIMARY KEY,
                username TEXT UNIQUE NOT NULL,
                owner_email TEXT NOT NULL,
                primary_domain TEXT UNIQUE NOT NULL,
                addon_domains_json TEXT NOT NULL,
                package_id TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                disk_used_gb REAL NOT NULL DEFAULT 0.0,
                bandwidth_used_gb REAL NOT NULL DEFAULT 0.0,
                inodes_used INTEGER NOT NULL DEFAULT 0,
                databases_count INTEGER NOT NULL DEFAULT 0,
                mailboxes_count INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'active',
                suspend_reason TEXT,
                isolated_cgroup INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                last_portal_login TEXT,
                FOREIGN KEY (package_id) REFERENCES hosting_packages(id)
            );

            CREATE TABLE IF NOT EXISTS portal_sessions (
                id TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                impersonated INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                last_active TEXT NOT NULL,
                expires_at INTEGER NOT NULL,
                FOREIGN KEY (tenant_id) REFERENCES hosting_tenants(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS portal_tokens (
                token_hash TEXT PRIMARY KEY,
                tenant_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                expires_at INTEGER NOT NULL,
                used INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (tenant_id) REFERENCES hosting_tenants(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS hosting_billing_config (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                api_key_hash TEXT NOT NULL,
                api_key_prefix TEXT NOT NULL,
                api_key_enc TEXT NOT NULL,
                webhook_url TEXT NOT NULL,
                cgroup_isolation_default INTEGER NOT NULL DEFAULT 1,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS hosting_billing_logs (
                id TEXT PRIMARY KEY,
                timestamp TEXT NOT NULL,
                provider TEXT NOT NULL,
                action TEXT NOT NULL,
                account TEXT NOT NULL,
                status TEXT NOT NULL,
                detail TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS alert_watchdog_policy (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                enabled INTEGER NOT NULL DEFAULT 1,
                cpu_threshold_pct INTEGER NOT NULL DEFAULT 90,
                ram_threshold_pct INTEGER NOT NULL DEFAULT 90,
                disk_threshold_pct INTEGER NOT NULL DEFAULT 85,
                ssl_expiry_days INTEGER NOT NULL DEFAULT 14,
                cooldown_mins INTEGER NOT NULL DEFAULT 30,
                check_interval_secs INTEGER NOT NULL DEFAULT 60,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS alert_incidents (
                id TEXT PRIMARY KEY,
                timestamp TEXT NOT NULL,
                event TEXT NOT NULL,
                severity TEXT NOT NULL,
                title TEXT NOT NULL,
                message TEXT NOT NULL,
                channels_notified INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS metrics_samples (
                ts INTEGER PRIMARY KEY,
                cpu_pct REAL NOT NULL,
                ram_pct REAL NOT NULL,
                disk_pct REAL NOT NULL,
                load_1m REAL NOT NULL,
                net_in_mbps REAL NOT NULL,
                net_out_mbps REAL NOT NULL,
                ram_used_gb REAL NOT NULL,
                disk_used_gb REAL NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tenant_usage_samples (
                ts INTEGER NOT NULL,
                tenant_id TEXT NOT NULL,
                username TEXT NOT NULL,
                disk_used_mb REAL NOT NULL,
                inodes_used INTEGER NOT NULL,
                bandwidth_gb REAL NOT NULL,
                PRIMARY KEY (ts, tenant_id)
            );
            CREATE INDEX IF NOT EXISTS idx_tenant_usage_tenant_ts
                ON tenant_usage_samples(tenant_id, ts);

            CREATE TABLE IF NOT EXISTS admin_passkeys (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                name TEXT NOT NULL,
                rp_id TEXT NOT NULL,
                credential_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                last_used_at TEXT
            );
            "#,
        )
        .map_err(|e| format!("failed to initialize SQLite schema: {e}"))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            cipher_key,
        };
        db.seed_default_hosting_if_empty();
        Ok(db)
    }

    // ---------- Fleet Nodes ----------

    pub fn upsert_fleet_node(&self, node: &PersistedFleetNode) -> Result<(), String> {
        let enc_token = node
            .bearer_token
            .as_deref()
            .map(|t| self.encrypt_secret(t));
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                r#"
                INSERT INTO fleet_nodes (id, name, endpoint, bearer_token, region, connection_mode, status, hostname, version, last_checked)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    endpoint = excluded.endpoint,
                    bearer_token = excluded.bearer_token,
                    region = excluded.region,
                    connection_mode = excluded.connection_mode,
                    status = excluded.status,
                    hostname = excluded.hostname,
                    version = excluded.version,
                    last_checked = excluded.last_checked
                "#,
                params![
                    node.id,
                    node.name,
                    node.endpoint,
                    enc_token,
                    node.region,
                    node.connection_mode,
                    node.status,
                    node.hostname,
                    node.version,
                    node.last_checked
                ],
            )
            .map_err(|e| format!("upsert_fleet_node error: {e}"))?;
        Ok(())
    }

    pub fn load_fleet_nodes(&self) -> Vec<PersistedFleetNode> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, name, endpoint, bearer_token, region, connection_mode, status, hostname, version, last_checked FROM fleet_nodes ORDER BY id ASC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| {
            let stored_token: Option<String> = row.get(3)?;
            Ok(PersistedFleetNode {
                id: row.get(0)?,
                name: row.get(1)?,
                endpoint: row.get(2)?,
                bearer_token: stored_token.map(|t| self.decrypt_secret(&t)),
                region: row.get(4)?,
                connection_mode: row.get(5)?,
                status: row.get(6)?,
                hostname: row.get(7)?,
                version: row.get(8)?,
                last_checked: row.get(9)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn delete_fleet_node(&self, id: &str) -> bool {
        let Ok(guard) = self.conn.lock() else {
            return false;
        };
        guard
            .execute("DELETE FROM fleet_nodes WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    // ---------- Immutable Audit Logs ----------

    pub fn append_audit(
        &self,
        actor: &str,
        source_ip: &str,
        category: &str,
        action: &str,
        target: &str,
        status: &str,
    ) -> AuditLogEntry {
        let now = Utc::now();
        let entry = AuditLogEntry {
            id: format!("aud-{}", now.timestamp_nanos_opt().unwrap_or(0)),
            timestamp: now.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            actor: actor.to_string(),
            source_ip: source_ip.to_string(),
            category: category.to_string(),
            action: action.to_string(),
            target: target.to_string(),
            status: status.to_string(),
        };

        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                r#"
                INSERT OR IGNORE INTO audit_logs (id, timestamp, actor, source_ip, category, action, target, status)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                params![
                    entry.id,
                    entry.timestamp,
                    entry.actor,
                    entry.source_ip,
                    entry.category,
                    entry.action,
                    entry.target,
                    entry.status
                ],
            );
        }
        entry
    }

    pub fn list_audit_logs(&self, limit: usize) -> Vec<AuditLogEntry> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, timestamp, actor, source_ip, category, action, target, status FROM audit_logs ORDER BY rowid DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![limit as i64], |row| {
            Ok(AuditLogEntry {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                actor: row.get(2)?,
                source_ip: row.get(3)?,
                category: row.get(4)?,
                action: row.get(5)?,
                target: row.get(6)?,
                status: row.get(7)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    // ---------- Alert Channels ----------

    pub fn list_alert_channels(&self) -> Vec<AlertChannelRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, name, channel_type, gateway, target, enabled, events_json, last_tested FROM alert_channels ORDER BY rowid DESC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| {
            let events_raw: String = row.get(6)?;
            let events: Vec<String> = serde_json::from_str(&events_raw).unwrap_or_default();
            Ok(AlertChannelRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                channel_type: row.get(2)?,
                gateway: row.get(3)?,
                target: row.get(4)?,
                enabled: row.get::<_, i64>(5)? != 0,
                events,
                last_tested: row.get(7)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn get_alert_channel(&self, id: &str) -> Option<AlertChannelRecord> {
        self.list_alert_channels().into_iter().find(|c| c.id == id)
    }

    pub fn upsert_alert_channel(&self, ch: &AlertChannelRecord) -> Result<(), String> {
        let events_json =
            serde_json::to_string(&ch.events).unwrap_or_else(|_| "[]".to_string());
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                r#"
                INSERT INTO alert_channels (id, name, channel_type, gateway, target, enabled, events_json, last_tested)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    channel_type = excluded.channel_type,
                    gateway = excluded.gateway,
                    target = excluded.target,
                    enabled = excluded.enabled,
                    events_json = excluded.events_json,
                    last_tested = excluded.last_tested
                "#,
                params![
                    ch.id,
                    ch.name,
                    ch.channel_type,
                    ch.gateway,
                    ch.target,
                    if ch.enabled { 1 } else { 0 },
                    events_json,
                    ch.last_tested
                ],
            )
            .map_err(|e| format!("upsert_alert_channel error: {e}"))?;
        Ok(())
    }

    pub fn delete_alert_channel(&self, id: &str) -> bool {
        let Ok(guard) = self.conn.lock() else {
            return false;
        };
        guard
            .execute("DELETE FROM alert_channels WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    // ---------- System Outbound Mailer ----------

    pub fn get_system_mailer(&self) -> SystemMailerRecord {
        let Ok(guard) = self.conn.lock() else {
            return SystemMailerRecord::default();
        };
        guard
            .query_row(
                "SELECT mode, provider_preset, host, port, encryption, username, from_address, from_name, last_tested FROM system_mailer WHERE id = 1",
                [],
                |row| {
                    Ok(SystemMailerRecord {
                        mode: row.get(0)?,
                        provider_preset: row.get(1)?,
                        host: row.get(2)?,
                        port: row.get::<_, u16>(3)?,
                        encryption: row.get(4)?,
                        username: row.get(5)?,
                        from_address: row.get(6)?,
                        from_name: row.get(7)?,
                        last_tested: row.get(8)?,
                    })
                },
            )
            .unwrap_or_default()
    }

    pub fn save_system_mailer(&self, m: &SystemMailerRecord) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                r#"
                INSERT INTO system_mailer (id, mode, provider_preset, host, port, encryption, username, from_address, from_name, last_tested)
                VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(id) DO UPDATE SET
                    mode = excluded.mode,
                    provider_preset = excluded.provider_preset,
                    host = excluded.host,
                    port = excluded.port,
                    encryption = excluded.encryption,
                    username = excluded.username,
                    from_address = excluded.from_address,
                    from_name = excluded.from_name,
                    last_tested = excluded.last_tested
                "#,
                params![
                    m.mode,
                    m.provider_preset,
                    m.host,
                    m.port,
                    m.encryption,
                    m.username,
                    m.from_address,
                    m.from_name,
                    m.last_tested
                ],
            )
            .map_err(|e| format!("save_system_mailer error: {e}"))?;
        Ok(())
    }

    // ---------- Signed Inbound Deploy Webhooks ----------

    pub fn upsert_deploy_webhook(&self, wh: &StoredDeployWebhook) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                r#"
                INSERT INTO deploy_webhooks (id, slug, name, source, target_type, target_name, branch, secret_plain, secret_prefix, endpoint_path, verify_hmac, enabled, last_triggered, last_status)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    source = excluded.source,
                    target_type = excluded.target_type,
                    target_name = excluded.target_name,
                    branch = excluded.branch,
                    secret_plain = excluded.secret_plain,
                    secret_prefix = excluded.secret_prefix,
                    verify_hmac = excluded.verify_hmac,
                    enabled = excluded.enabled,
                    last_triggered = excluded.last_triggered,
                    last_status = excluded.last_status
                "#,
                params![
                    wh.id,
                    wh.slug,
                    wh.name,
                    wh.source,
                    wh.target_type,
                    wh.target_name,
                    wh.branch,
                    self.encrypt_secret(&wh.secret_plain),
                    wh.secret_prefix,
                    wh.endpoint_path,
                    if wh.verify_hmac { 1 } else { 0 },
                    if wh.enabled { 1 } else { 0 },
                    wh.last_triggered,
                    wh.last_status
                ],
            )
            .map_err(|e| format!("upsert_deploy_webhook error: {e}"))?;
        Ok(())
    }

    pub fn get_webhook_by_id(&self, id: &str) -> Option<StoredDeployWebhook> {
        self.load_all_stored_webhooks().into_iter().find(|w| w.id == id)
    }

    pub fn get_webhook_by_slug(&self, slug: &str) -> Option<StoredDeployWebhook> {
        self.load_all_stored_webhooks()
            .into_iter()
            .find(|w| w.slug == slug)
    }

    fn load_all_stored_webhooks(&self) -> Vec<StoredDeployWebhook> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, slug, name, source, target_type, target_name, branch, secret_plain, secret_prefix, endpoint_path, verify_hmac, enabled, last_triggered, last_status FROM deploy_webhooks ORDER BY rowid DESC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| {
            let stored_secret: String = row.get(7)?;
            Ok(StoredDeployWebhook {
                id: row.get(0)?,
                slug: row.get(1)?,
                name: row.get(2)?,
                source: row.get(3)?,
                target_type: row.get(4)?,
                target_name: row.get(5)?,
                branch: row.get(6)?,
                secret_plain: self.decrypt_secret(&stored_secret),
                secret_prefix: row.get(8)?,
                endpoint_path: row.get(9)?,
                verify_hmac: row.get::<_, i64>(10)? != 0,
                enabled: row.get::<_, i64>(11)? != 0,
                last_triggered: row.get(12)?,
                last_status: row.get(13)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn list_deploy_webhooks(&self) -> Vec<DeployWebhookView> {
        self.load_all_stored_webhooks()
            .into_iter()
            .map(|w| {
                let deliveries = self.list_webhook_deliveries(&w.id, 20);
                DeployWebhookView {
                    id: w.id,
                    name: w.name,
                    source: w.source,
                    target_type: w.target_type,
                    target_name: w.target_name,
                    branch: w.branch,
                    secret_prefix: w.secret_prefix,
                    endpoint_path: w.endpoint_path,
                    verify_hmac: w.verify_hmac,
                    enabled: w.enabled,
                    last_triggered: w.last_triggered,
                    last_status: w.last_status,
                    deliveries,
                }
            })
            .collect()
    }

    pub fn record_webhook_delivery(
        &self,
        webhook_id: &str,
        delivery: &WebhookDeliveryRecord,
        last_status: &str,
    ) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                r#"
                INSERT OR IGNORE INTO webhook_deliveries (id, webhook_id, timestamp, source, branch, commit_sha, http_status, duration_ms, message)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
                params![
                    delivery.id,
                    webhook_id,
                    delivery.timestamp,
                    delivery.source,
                    delivery.branch,
                    delivery.commit_sha,
                    delivery.http_status,
                    delivery.duration_ms as i64,
                    delivery.message
                ],
            );
            let _ = guard.execute(
                "UPDATE deploy_webhooks SET last_triggered = ?1, last_status = ?2 WHERE id = ?3",
                params![delivery.timestamp, last_status, webhook_id],
            );
        }
    }

    pub fn list_webhook_deliveries(&self, webhook_id: &str, limit: usize) -> Vec<WebhookDeliveryRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, timestamp, source, branch, commit_sha, http_status, duration_ms, message FROM webhook_deliveries WHERE webhook_id = ?1 ORDER BY rowid DESC LIMIT ?2",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![webhook_id, limit as i64], |row| {
            Ok(WebhookDeliveryRecord {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                source: row.get(2)?,
                branch: row.get(3)?,
                commit_sha: row.get(4)?,
                http_status: row.get::<_, u16>(5)?,
                duration_ms: row.get::<_, i64>(6)?.max(0) as u64,
                message: row.get(7)?,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn delete_deploy_webhook(&self, id: &str) -> bool {
        let Ok(guard) = self.conn.lock() else {
            return false;
        };
        guard
            .execute("DELETE FROM deploy_webhooks WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    // ---------- Customer Hosting Portal & Multi-Tenant SQLite Store ----------

    fn portal_signing_key(&self) -> [u8; 32] {
        // Domain-separated key derived from master key so Admin cookies and Portal cookies
        // can NEVER cross-authenticate even if both keys originate from the same host.
        let mut hasher = Sha256::new();
        hasher.update(b"vpanel-portal-session-v1:");
        hasher.update(self.cipher_key);
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    }

    fn seed_default_hosting_if_empty(&self) {
        let existing = self.list_hosting_packages();
        if !existing.is_empty() {
            return;
        }
        let defaults = vec![
            HostingPackageRecord {
                id: "pkg-starter".to_string(),
                name: "Starter Shared".to_string(),
                disk_quota_gb: 10,
                bandwidth_gb: 250,
                max_inodes: 150_000,
                max_domains: 3,
                max_databases: 3,
                max_mailboxes: 5,
                cpu_cores_limit: 1,
                ram_limit_gb: 1,
                features: HostingPackageFeaturesRecord {
                    ssh_access: false,
                    wp_staging: false,
                    git_webhooks: false,
                    redis_cache: false,
                    cron_jobs: true,
                    webmail_sso: true,
                },
            },
            HostingPackageRecord {
                id: "pkg-business".to_string(),
                name: "Business Cloud".to_string(),
                disk_quota_gb: 50,
                bandwidth_gb: 1000,
                max_inodes: 400_000,
                max_domains: 15,
                max_databases: 15,
                max_mailboxes: 30,
                cpu_cores_limit: 2,
                ram_limit_gb: 4,
                features: HostingPackageFeaturesRecord {
                    ssh_access: true,
                    wp_staging: true,
                    git_webhooks: true,
                    redis_cache: true,
                    cron_jobs: true,
                    webmail_sso: true,
                },
            },
            HostingPackageRecord {
                id: "pkg-agency".to_string(),
                name: "Agency Pro".to_string(),
                disk_quota_gb: 150,
                bandwidth_gb: 4000,
                max_inodes: 1_000_000,
                max_domains: 50,
                max_databases: 50,
                max_mailboxes: 100,
                cpu_cores_limit: 4,
                ram_limit_gb: 8,
                features: HostingPackageFeaturesRecord {
                    ssh_access: true,
                    wp_staging: true,
                    git_webhooks: true,
                    redis_cache: true,
                    cron_jobs: true,
                    webmail_sso: true,
                },
            },
        ];
        for pkg in &defaults {
            let _ = self.upsert_hosting_package(pkg);
        }

        // Seed 1 sandbox customer account with real Argon2id password hash so `:2083` can be tested immediately
        let default_pass = std::env::var("VPANEL_PORTAL_DEMO_PASSWORD")
            .unwrap_or_else(|_| "portal-demo-2026".to_string());
        let _ = self.create_hosting_tenant(
            "tokobagus",
            "owner@tokobagus.test",
            "tokobagus.test",
            "pkg-business",
            &default_pass,
        );
    }

    pub fn list_hosting_packages(&self) -> Vec<HostingPackageRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, name, disk_quota_gb, bandwidth_gb, max_inodes, max_domains, max_databases, max_mailboxes, cpu_cores_limit, ram_limit_gb, features_json FROM hosting_packages ORDER BY disk_quota_gb ASC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| {
            let f_json: String = row.get(10)?;
            let features = serde_json::from_str::<HostingPackageFeaturesRecord>(&f_json)
                .unwrap_or(HostingPackageFeaturesRecord {
                    ssh_access: false,
                    wp_staging: false,
                    git_webhooks: false,
                    redis_cache: false,
                    cron_jobs: true,
                    webmail_sso: true,
                });
            Ok(HostingPackageRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                disk_quota_gb: row.get::<_, i64>(2)?.max(1) as u32,
                bandwidth_gb: row.get::<_, i64>(3)?.max(1) as u32,
                max_inodes: row.get::<_, i64>(4)?.max(1000) as u64,
                max_domains: row.get::<_, i64>(5)?.max(1) as u32,
                max_databases: row.get::<_, i64>(6)?.max(0) as u32,
                max_mailboxes: row.get::<_, i64>(7)?.max(0) as u32,
                cpu_cores_limit: row.get::<_, i64>(8)?.max(1) as u32,
                ram_limit_gb: row.get::<_, i64>(9)?.max(1) as u32,
                features,
            })
        }) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn get_hosting_package(&self, id: &str) -> Option<HostingPackageRecord> {
        self.list_hosting_packages()
            .into_iter()
            .find(|p| p.id == id)
    }

    pub fn upsert_hosting_package(&self, pkg: &HostingPackageRecord) -> Result<(), String> {
        let features_json = serde_json::to_string(&pkg.features)
            .map_err(|e| format!("failed to serialize package features: {e}"))?;
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                r#"
                INSERT INTO hosting_packages (id, name, disk_quota_gb, bandwidth_gb, max_inodes, max_domains, max_databases, max_mailboxes, cpu_cores_limit, ram_limit_gb, features_json)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    disk_quota_gb = excluded.disk_quota_gb,
                    bandwidth_gb = excluded.bandwidth_gb,
                    max_inodes = excluded.max_inodes,
                    max_domains = excluded.max_domains,
                    max_databases = excluded.max_databases,
                    max_mailboxes = excluded.max_mailboxes,
                    cpu_cores_limit = excluded.cpu_cores_limit,
                    ram_limit_gb = excluded.ram_limit_gb,
                    features_json = excluded.features_json
                "#,
                params![
                    pkg.id,
                    pkg.name,
                    pkg.disk_quota_gb as i64,
                    pkg.bandwidth_gb as i64,
                    pkg.max_inodes as i64,
                    pkg.max_domains as i64,
                    pkg.max_databases as i64,
                    pkg.max_mailboxes as i64,
                    pkg.cpu_cores_limit as i64,
                    pkg.ram_limit_gb as i64,
                    features_json
                ],
            )
            .map_err(|e| format!("failed to upsert hosting package: {e}"))?;
        Ok(())
    }

    pub fn delete_hosting_package(&self, id: &str) -> Result<bool, String> {
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        let in_use: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM hosting_tenants WHERE package_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if in_use > 0 {
            return Err("Cannot delete hosting package while active accounts use it".to_string());
        }
        guard
            .execute("DELETE FROM hosting_packages WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .map_err(|e| format!("failed to delete hosting package: {e}"))
    }

    fn row_to_tenant(row: &rusqlite::Row<'_>) -> rusqlite::Result<HostingTenantRecord> {
        let addons_json: String = row.get(4)?;
        let addon_domains = serde_json::from_str::<Vec<String>>(&addons_json).unwrap_or_default();
        let domains_count = (1 + addon_domains.len()) as u32;
        Ok(HostingTenantRecord {
            id: row.get(0)?,
            username: row.get(1)?,
            owner_email: row.get(2)?,
            primary_domain: row.get(3)?,
            addon_domains,
            package_id: row.get(5)?,
            disk_used_gb: row.get(6)?,
            bandwidth_used_gb: row.get(7)?,
            inodes_used: row.get::<_, i64>(8)?.max(0) as u64,
            domains_count,
            databases_count: row.get::<_, i64>(9)?.max(0) as u32,
            mailboxes_count: row.get::<_, i64>(10)?.max(0) as u32,
            status: row.get(11)?,
            suspend_reason: row.get(12)?,
            isolated_cgroup: row.get::<_, i64>(13)? != 0,
            created_at: row.get(14)?,
        })
    }

    pub fn list_hosting_tenants(&self) -> Vec<HostingTenantRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, username, owner_email, primary_domain, addon_domains_json, package_id, disk_used_gb, bandwidth_used_gb, inodes_used, databases_count, mailboxes_count, status, suspend_reason, isolated_cgroup, created_at FROM hosting_tenants ORDER BY rowid DESC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], Self::row_to_tenant) else {
            return Vec::new();
        };
        rows.flatten().collect()
    }

    pub fn get_hosting_tenant_by_id(&self, id: &str) -> Option<HostingTenantRecord> {
        let Ok(guard) = self.conn.lock() else {
            return None;
        };
        guard
            .query_row(
                "SELECT id, username, owner_email, primary_domain, addon_domains_json, package_id, disk_used_gb, bandwidth_used_gb, inodes_used, databases_count, mailboxes_count, status, suspend_reason, isolated_cgroup, created_at FROM hosting_tenants WHERE id = ?1",
                params![id],
                Self::row_to_tenant,
            )
            .ok()
    }

    pub fn find_hosting_tenant_by_identifier(
        &self,
        identifier: &str,
    ) -> Option<(HostingTenantRecord, String)> {
        let q = identifier.trim().to_lowercase();
        let Ok(guard) = self.conn.lock() else {
            return None;
        };
        guard
            .query_row(
                "SELECT id, username, owner_email, primary_domain, addon_domains_json, package_id, disk_used_gb, bandwidth_used_gb, inodes_used, databases_count, mailboxes_count, status, suspend_reason, isolated_cgroup, created_at, password_hash FROM hosting_tenants WHERE lower(username) = ?1 OR lower(owner_email) = ?1 OR lower(primary_domain) = ?1",
                params![q],
                |row| {
                    let tenant = Self::row_to_tenant(row)?;
                    let pw_hash: String = row.get(15)?;
                    Ok((tenant, pw_hash))
                },
            )
            .ok()
    }

    pub fn create_hosting_tenant(
        &self,
        username: &str,
        owner_email: &str,
        primary_domain: &str,
        package_id: &str,
        password_plain: &str,
    ) -> Result<HostingTenantRecord, String> {
        let clean_user = username.trim().to_lowercase();
        if clean_user.len() < 3
            || clean_user.len() > 24
            || !clean_user
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        {
            return Err(
                "Username must be 3-24 chars (lowercase letters, digits, '_' or '-')".to_string(),
            );
        }
        let clean_domain = primary_domain.trim().to_lowercase();
        validate_portal_domain(&clean_domain)?;
        let clean_email = owner_email.trim().to_lowercase();
        if !clean_email.contains('@') || clean_email.len() < 5 {
            return Err("Valid owner email address is required".to_string());
        }
        if password_plain.len() < 8 {
            return Err("Account password must be at least 8 characters".to_string());
        }
        if self.get_hosting_package(package_id).is_none() {
            return Err(format!("Hosting package '{package_id}' does not exist"));
        }

        let pw_hash = hash_portal_password(password_plain)?;
        let id = format!("ten-{}", Utc::now().timestamp_millis());
        let created_at = Utc::now().format("%Y-%m-%d").to_string();

        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                r#"
                INSERT INTO hosting_tenants (id, username, owner_email, primary_domain, addon_domains_json, package_id, password_hash, disk_used_gb, bandwidth_used_gb, inodes_used, databases_count, mailboxes_count, status, suspend_reason, isolated_cgroup, created_at)
                VALUES (?1, ?2, ?3, ?4, '[]', ?5, ?6, 0.01, 0.0, 128, 0, 0, 'active', NULL, 1, ?7)
                "#,
                params![id, clean_user, clean_email, clean_domain, package_id, pw_hash, created_at],
            )
            .map_err(|e| format!("failed to create hosting account (duplicate username/domain?): {e}"))?;
        drop(guard);

        self.get_hosting_tenant_by_id(&id)
            .ok_or_else(|| "created tenant could not be reloaded".to_string())
    }

    pub fn verify_hosting_tenant_login(
        &self,
        identifier: &str,
        password_plain: &str,
    ) -> Result<HostingTenantRecord, (u16, String)> {
        let Some((tenant, pw_hash)) = self.find_hosting_tenant_by_identifier(identifier) else {
            return Err((401, "Invalid hosting username/email or password".to_string()));
        };
        if !verify_portal_password(password_plain, &pw_hash) {
            return Err((401, "Invalid hosting username/email or password".to_string()));
        }
        if tenant.status != "active" {
            let reason = tenant
                .suspend_reason
                .clone()
                .unwrap_or_else(|| "Please contact hosting billing support.".to_string());
            return Err((
                403,
                format!("Account '{}' is suspended: {reason}", tenant.username),
            ));
        }
        if let Ok(guard) = self.conn.lock() {
            let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
            let _ = guard.execute(
                "UPDATE hosting_tenants SET last_portal_login = ?1 WHERE id = ?2",
                params![now, tenant.id],
            );
        }
        Ok(tenant)
    }

    pub fn change_hosting_tenant_password(
        &self,
        tenant_id: &str,
        current_password: Option<&str>,
        new_password: &str,
    ) -> Result<(), String> {
        if new_password.len() < 8 {
            return Err("New password must be at least 8 characters".to_string());
        }
        if let Some(cur) = current_password {
            let stored_hash: String = {
                let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
                guard
                    .query_row(
                        "SELECT password_hash FROM hosting_tenants WHERE id = ?1",
                        params![tenant_id],
                        |r| r.get(0),
                    )
                    .map_err(|_| "Hosting account not found".to_string())?
            };
            if !verify_portal_password(cur, &stored_hash) {
                return Err("Current password is incorrect".to_string());
            }
        }
        let next_hash = hash_portal_password(new_password)?;
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                "UPDATE hosting_tenants SET password_hash = ?1 WHERE id = ?2",
                params![next_hash, tenant_id],
            )
            .map_err(|e| format!("failed to update password: {e}"))?;
        Ok(())
    }

    pub fn set_hosting_tenant_status(
        &self,
        tenant_id: &str,
        suspended: bool,
        reason: Option<String>,
    ) -> Result<HostingTenantRecord, String> {
        let status = if suspended { "suspended" } else { "active" };
        let clean_reason = if suspended {
            Some(reason.unwrap_or_else(|| "Suspended by server administrator".to_string()))
        } else {
            None
        };
        {
            let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
            let changed = guard
                .execute(
                    "UPDATE hosting_tenants SET status = ?1, suspend_reason = ?2 WHERE id = ?3",
                    params![status, clean_reason, tenant_id],
                )
                .map_err(|e| format!("failed to update tenant status: {e}"))?;
            if changed == 0 {
                return Err("Hosting account not found".to_string());
            }
            if suspended {
                let _ = guard.execute(
                    "DELETE FROM portal_sessions WHERE tenant_id = ?1",
                    params![tenant_id],
                );
            }
        }
        self.get_hosting_tenant_by_id(tenant_id)
            .ok_or_else(|| "Hosting account not found".to_string())
    }

    pub fn add_hosting_tenant_addon_domain(
        &self,
        tenant_id: &str,
        raw_domain: &str,
    ) -> Result<HostingTenantRecord, (u16, String)> {
        let domain = raw_domain.trim().to_lowercase();
        validate_portal_domain(&domain).map_err(|e| (400, e))?;

        let Some(mut tenant) = self.get_hosting_tenant_by_id(tenant_id) else {
            return Err((404, "Hosting account not found".to_string()));
        };
        let Some(pkg) = self.get_hosting_package(&tenant.package_id) else {
            return Err((500, "Assigned hosting package missing".to_string()));
        };

        if tenant.primary_domain == domain || tenant.addon_domains.contains(&domain) {
            return Err((400, format!("Domain '{domain}' is already attached to this account")));
        }
        if tenant.domains_count >= pkg.max_domains {
            return Err((
                403,
                format!(
                    "Domain quota reached ({}/{}) for {} plan. Upgrade plan to add more domains.",
                    tenant.domains_count, pkg.max_domains, pkg.name
                ),
            ));
        }

        tenant.addon_domains.push(domain);
        let addons_json = serde_json::to_string(&tenant.addon_domains)
            .map_err(|e| (500, format!("failed to serialize domains: {e}")))?;
        {
            let guard = self.conn.lock().map_err(|_| (500, "DB lock poisoned".to_string()))?;
            guard
                .execute(
                    "UPDATE hosting_tenants SET addon_domains_json = ?1 WHERE id = ?2",
                    params![addons_json, tenant_id],
                )
                .map_err(|e| (500, format!("failed to persist addon domain: {e}")))?;
        }
        self.get_hosting_tenant_by_id(tenant_id)
            .ok_or_else(|| (404, "Hosting account not found".to_string()))
    }

    pub fn remove_hosting_tenant_addon_domain(
        &self,
        tenant_id: &str,
        raw_domain: &str,
    ) -> Result<HostingTenantRecord, (u16, String)> {
        let domain = raw_domain.trim().to_lowercase();
        let Some(mut tenant) = self.get_hosting_tenant_by_id(tenant_id) else {
            return Err((404, "Hosting account not found".to_string()));
        };
        if tenant.primary_domain == domain {
            return Err((400, "Primary domain cannot be removed from a hosting account".to_string()));
        }
        let before = tenant.addon_domains.len();
        tenant.addon_domains.retain(|d| d != &domain);
        if tenant.addon_domains.len() == before {
            return Err((404, format!("Addon domain '{domain}' not found")));
        }
        let addons_json = serde_json::to_string(&tenant.addon_domains)
            .map_err(|e| (500, format!("failed to serialize domains: {e}")))?;
        {
            let guard = self.conn.lock().map_err(|_| (500, "DB lock poisoned".to_string()))?;
            guard
                .execute(
                    "UPDATE hosting_tenants SET addon_domains_json = ?1 WHERE id = ?2",
                    params![addons_json, tenant_id],
                )
                .map_err(|e| (500, format!("failed to persist addon domains: {e}")))?;
        }
        self.get_hosting_tenant_by_id(tenant_id)
            .ok_or_else(|| (404, "Hosting account not found".to_string()))
    }

    pub fn get_hosting_tenant_by_username(&self, username: &str) -> Option<HostingTenantRecord> {
        let clean = username.trim().to_ascii_lowercase();
        let guard = self.conn.lock().ok()?;
        guard
            .query_row(
                "SELECT id, username, owner_email, primary_domain, addon_domains_json, package_id, disk_used_gb, bandwidth_used_gb, inodes_used, databases_count, mailboxes_count, status, suspend_reason, isolated_cgroup, created_at FROM hosting_tenants WHERE lower(username) = ?1",
                params![clean],
                Self::row_to_tenant,
            )
            .ok()
    }

    pub fn update_hosting_tenant_package(
        &self,
        tenant_id: &str,
        new_package_id: &str,
    ) -> Result<HostingTenantRecord, (u16, String)> {
        if self.get_hosting_package(new_package_id).is_none() {
            return Err((404, format!("Hosting package '{new_package_id}' not found")));
        }
        {
            let guard = self
                .conn
                .lock()
                .map_err(|_| (500, "DB lock poisoned".to_string()))?;
            let changed = guard
                .execute(
                    "UPDATE hosting_tenants SET package_id = ?1 WHERE id = ?2",
                    params![new_package_id, tenant_id],
                )
                .map_err(|e| (500, format!("failed updating package: {e}")))?;
            if changed == 0 {
                return Err((404, "Hosting account not found".to_string()));
            }
        }
        self.get_hosting_tenant_by_id(tenant_id)
            .ok_or_else(|| (404, "Hosting account not found".to_string()))
    }

    pub fn delete_hosting_tenant(&self, tenant_id: &str) -> bool {
        let Ok(guard) = self.conn.lock() else {
            return false;
        };
        guard
            .execute("DELETE FROM hosting_tenants WHERE id = ?1", params![tenant_id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    // ---------- WHMCS / FOSSBilling Provisioning Config & Logs ----------

    pub fn get_billing_config(&self) -> HostingBillingConfigRecord {
        if let Ok(guard) = self.conn.lock() {
            if let Ok(row) = guard.query_row(
                "SELECT api_key_prefix, webhook_url, cgroup_isolation_default, updated_at FROM hosting_billing_config WHERE id = 1",
                [],
                |r| {
                    Ok(HostingBillingConfigRecord {
                        api_key_prefix: r.get(0)?,
                        webhook_url: r.get(1)?,
                        cgroup_isolation_default: r.get::<_, i64>(2)? != 0,
                        updated_at: r.get(3)?,
                    })
                },
            ) {
                return row;
            }
        }
        // Seed initial random encrypted billing API key if not initialized yet
        let (raw_key, prefix) = generate_billing_api_key();
        let hash = sha256_hex(&raw_key);
        let enc = self.encrypt_secret(&raw_key);
        let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let default_url = "https://billing.example.com/modules/servers/vpanel/callback.php".to_string();
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "INSERT OR IGNORE INTO hosting_billing_config (id, api_key_hash, api_key_prefix, api_key_enc, webhook_url, cgroup_isolation_default, updated_at) VALUES (1, ?1, ?2, ?3, ?4, 1, ?5)",
                params![hash, prefix, enc, default_url, now],
            );
        }
        HostingBillingConfigRecord {
            api_key_prefix: prefix,
            webhook_url: default_url,
            cgroup_isolation_default: true,
            updated_at: now,
        }
    }

    pub fn rotate_billing_api_key(&self) -> Result<(String, String), String> {
        let _ = self.get_billing_config();
        let (raw_key, prefix) = generate_billing_api_key();
        let hash = sha256_hex(&raw_key);
        let enc = self.encrypt_secret(&raw_key);
        let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                "UPDATE hosting_billing_config SET api_key_hash = ?1, api_key_prefix = ?2, api_key_enc = ?3, updated_at = ?4 WHERE id = 1",
                params![hash, prefix, enc, now],
            )
            .map_err(|e| format!("failed rotating billing key: {e}"))?;
        Ok((raw_key, prefix))
    }

    pub fn verify_billing_api_key(&self, raw_key: &str) -> bool {
        let trimmed = raw_key.trim();
        if !trimmed.starts_with("vpb_") || trimmed.len() < 24 {
            return false;
        }
        let _ = self.get_billing_config();
        let candidate_hash = sha256_hex(trimmed);
        let Ok(guard) = self.conn.lock() else {
            return false;
        };
        let Ok(stored_hash): Result<String, _> = guard.query_row(
            "SELECT api_key_hash FROM hosting_billing_config WHERE id = 1",
            [],
            |r| r.get(0),
        ) else {
            return false;
        };
        // Constant-time byte compare
        if candidate_hash.len() != stored_hash.len() {
            return false;
        }
        let mut diff = 0u8;
        for (a, b) in candidate_hash.as_bytes().iter().zip(stored_hash.as_bytes().iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }

    pub fn update_billing_config(
        &self,
        webhook_url: Option<String>,
        cgroup_isolation_default: Option<bool>,
    ) -> HostingBillingConfigRecord {
        let current = self.get_billing_config();
        let next_url = webhook_url
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(current.webhook_url);
        let next_cg = cgroup_isolation_default.unwrap_or(current.cgroup_isolation_default);
        let now = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "UPDATE hosting_billing_config SET webhook_url = ?1, cgroup_isolation_default = ?2, updated_at = ?3 WHERE id = 1",
                params![next_url, if next_cg { 1 } else { 0 }, now],
            );
        }
        HostingBillingConfigRecord {
            api_key_prefix: current.api_key_prefix,
            webhook_url: next_url,
            cgroup_isolation_default: next_cg,
            updated_at: now,
        }
    }

    pub fn append_billing_log(
        &self,
        provider: &str,
        action: &str,
        account: &str,
        status: &str,
        detail: &str,
    ) {
        let id = format!("blog-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0));
        let ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "INSERT INTO hosting_billing_logs (id, timestamp, provider, action, account, status, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, ts, provider, action, account, status, detail],
            );
        }
    }

    pub fn list_billing_logs(&self, limit: usize) -> Vec<HostingBillingLogRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, timestamp, provider, action, account, status, detail FROM hosting_billing_logs ORDER BY rowid DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(HostingBillingLogRecord {
                id: r.get(0)?,
                timestamp: r.get(1)?,
                provider: r.get(2)?,
                action: r.get(3)?,
                account: r.get(4)?,
                status: r.get(5)?,
                detail: r.get(6)?,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    // ---------- Real-Time Alerting Watchdog Policy & Incidents ----------

    pub fn get_alert_watchdog_policy(&self) -> AlertWatchdogPolicyRecord {
        if let Ok(guard) = self.conn.lock() {
            if let Ok(row) = guard.query_row(
                "SELECT enabled, cpu_threshold_pct, ram_threshold_pct, disk_threshold_pct, ssl_expiry_days, cooldown_mins, check_interval_secs, updated_at FROM alert_watchdog_policy WHERE id = 1",
                [],
                |r| {
                    Ok(AlertWatchdogPolicyRecord {
                        enabled: r.get::<_, i64>(0)? != 0,
                        cpu_threshold_pct: r.get::<_, i64>(1)? as u32,
                        ram_threshold_pct: r.get::<_, i64>(2)? as u32,
                        disk_threshold_pct: r.get::<_, i64>(3)? as u32,
                        ssl_expiry_days: r.get::<_, i64>(4)? as u32,
                        cooldown_mins: r.get::<_, i64>(5)? as u32,
                        check_interval_secs: r.get::<_, i64>(6)? as u64,
                        updated_at: r.get(7)?,
                    })
                },
            ) {
                return row;
            }
        }
        AlertWatchdogPolicyRecord {
            enabled: true,
            cpu_threshold_pct: 90,
            ram_threshold_pct: 90,
            disk_threshold_pct: 85,
            ssl_expiry_days: 14,
            cooldown_mins: 30,
            check_interval_secs: 60,
            updated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
        }
    }

    pub fn save_alert_watchdog_policy(&self, p: &AlertWatchdogPolicyRecord) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                "INSERT INTO alert_watchdog_policy (id, enabled, cpu_threshold_pct, ram_threshold_pct, disk_threshold_pct, ssl_expiry_days, cooldown_mins, check_interval_secs, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   enabled = excluded.enabled,
                   cpu_threshold_pct = excluded.cpu_threshold_pct,
                   ram_threshold_pct = excluded.ram_threshold_pct,
                   disk_threshold_pct = excluded.disk_threshold_pct,
                   ssl_expiry_days = excluded.ssl_expiry_days,
                   cooldown_mins = excluded.cooldown_mins,
                   check_interval_secs = excluded.check_interval_secs,
                   updated_at = excluded.updated_at",
                params![
                    if p.enabled { 1 } else { 0 },
                    p.cpu_threshold_pct as i64,
                    p.ram_threshold_pct as i64,
                    p.disk_threshold_pct as i64,
                    p.ssl_expiry_days as i64,
                    p.cooldown_mins as i64,
                    p.check_interval_secs as i64,
                    p.updated_at,
                ],
            )
            .map_err(|e| format!("failed saving alert watchdog policy: {e}"))?;
        Ok(())
    }

    pub fn append_alert_incident(&self, inc: &AlertIncidentRecord) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                "INSERT INTO alert_incidents (id, timestamp, event, severity, title, message, channels_notified, status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    inc.id,
                    inc.timestamp,
                    inc.event,
                    inc.severity,
                    inc.title,
                    inc.message,
                    inc.channels_notified as i64,
                    inc.status
                ],
            );
            // Keep latest 200 incidents
            let _ = guard.execute(
                "DELETE FROM alert_incidents WHERE rowid NOT IN (SELECT rowid FROM alert_incidents ORDER BY rowid DESC LIMIT 200)",
                [],
            );
        }
    }

    pub fn list_alert_incidents(&self, limit: usize) -> Vec<AlertIncidentRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, timestamp, event, severity, title, message, channels_notified, status FROM alert_incidents ORDER BY rowid DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(AlertIncidentRecord {
                id: r.get(0)?,
                timestamp: r.get(1)?,
                event: r.get(2)?,
                severity: r.get(3)?,
                title: r.get(4)?,
                message: r.get(5)?,
                channels_notified: r.get::<_, i64>(6)? as u32,
                status: r.get(7)?,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    // ---------- Isolated Portal Sessions (`vpanel_portal_session`) & Single-Use Tokens ----------

    pub fn create_portal_session(&self, tenant_id: &str, impersonated: bool) -> Result<String, String> {
        let mut raw_id = [0u8; 18];
        OsRng.fill_bytes(&mut raw_id);
        let session_id = hex::encode(raw_id);
        let now = Utc::now();
        let now_str = now.format("%Y-%m-%d %H:%M UTC").to_string();
        let ttl_secs = if impersonated { 3600 } else { 7 * 86400 };
        let expires_at = now.timestamp() + ttl_secs;

        {
            let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
            let _ = guard.execute(
                "DELETE FROM portal_sessions WHERE expires_at < ?1",
                params![now.timestamp()],
            );
            guard
                .execute(
                    "INSERT INTO portal_sessions (id, tenant_id, impersonated, created_at, last_active, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![session_id, tenant_id, if impersonated { 1 } else { 0 }, now_str, now_str, expires_at],
                )
                .map_err(|e| format!("failed to store portal session: {e}"))?;
        }

        let key = self.portal_signing_key();
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&key).expect("HMAC key");
        mac.update(session_id.as_bytes());
        let sig = hex::encode(mac.finalize().into_bytes());
        Ok(format!("{session_id}.{sig}"))
    }

    pub fn verify_portal_session_cookie(&self, cookie_header: Option<&str>) -> Option<PortalSessionRecord> {
        let header = cookie_header?;
        let token = header.split(';').find_map(|part| {
            let trimmed = part.trim();
            trimmed.strip_prefix("vpanel_portal_session=")
        })?;
        let (session_id, sig_hex) = token.split_once('.')?;
        let provided_sig = hex::decode(sig_hex).ok()?;

        let key = self.portal_signing_key();
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&key).ok()?;
        mac.update(session_id.as_bytes());
        mac.verify_slice(&provided_sig).ok()?;

        let now = Utc::now().timestamp();
        let guard = self.conn.lock().ok()?;
        let rec = guard
            .query_row(
                "SELECT id, tenant_id, impersonated, expires_at FROM portal_sessions WHERE id = ?1",
                params![session_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)? != 0,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .ok()?;

        if rec.3 < now {
            let _ = guard.execute("DELETE FROM portal_sessions WHERE id = ?1", params![session_id]);
            return None;
        }
        let now_str = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let _ = guard.execute(
            "UPDATE portal_sessions SET last_active = ?1 WHERE id = ?2",
            params![now_str, session_id],
        );

        Some(PortalSessionRecord {
            id: rec.0,
            tenant_id: rec.1,
            impersonated: rec.2,
        })
    }

    pub fn revoke_portal_session(&self, session_id: &str) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute("DELETE FROM portal_sessions WHERE id = ?1", params![session_id]);
        }
    }

    pub fn issue_portal_token(&self, tenant_id: &str, kind: &str, ttl_secs: i64) -> Result<String, String> {
        let mut raw = [0u8; 24];
        OsRng.fill_bytes(&mut raw);
        let plain = format!("vpt_{}", hex::encode(raw));
        let token_hash = hex::encode(Sha256::digest(plain.as_bytes()));
        let expires_at = Utc::now().timestamp() + ttl_secs;

        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                "INSERT INTO portal_tokens (token_hash, tenant_id, kind, expires_at, used) VALUES (?1, ?2, ?3, ?4, 0)",
                params![token_hash, tenant_id, kind, expires_at],
            )
            .map_err(|e| format!("failed to store portal token: {e}"))?;
        Ok(plain)
    }

    pub fn consume_portal_token(&self, plain_token: &str, expected_kind: &str) -> Option<String> {
        let token_hash = hex::encode(Sha256::digest(plain_token.trim().as_bytes()));
        let now = Utc::now().timestamp();
        let guard = self.conn.lock().ok()?;
        let row = guard
            .query_row(
                "SELECT tenant_id, kind, expires_at, used FROM portal_tokens WHERE token_hash = ?1",
                params![token_hash],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                },
            )
            .ok()?;

        if row.1 != expected_kind || row.2 < now || row.3 != 0 {
            return None;
        }
        let _ = guard.execute(
            "UPDATE portal_tokens SET used = 1 WHERE token_hash = ?1",
            params![token_hash],
        );
        Some(row.0)
    }

    // ---------- Historical Time-Series Metrics & Tenant Quota Tracking (< 5 MB SQLite) ----------

    pub fn insert_metrics_sample(&self, s: &MetricsTimeSeriesPoint) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                r#"
                INSERT OR REPLACE INTO metrics_samples
                    (ts, cpu_pct, ram_pct, disk_pct, load_1m, net_in_mbps, net_out_mbps, ram_used_gb, disk_used_gb)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
                params![
                    s.ts,
                    s.cpu_pct,
                    s.ram_pct,
                    s.disk_pct,
                    s.load_1m,
                    s.net_in_mbps,
                    s.net_out_mbps,
                    s.ram_used_gb,
                    s.disk_used_gb
                ],
            );
        }
    }

    pub fn insert_tenant_usage_sample(
        &self,
        ts: i64,
        tenant_id: &str,
        username: &str,
        disk_used_mb: f64,
        inodes_used: u64,
        bandwidth_gb: f64,
    ) {
        if let Ok(guard) = self.conn.lock() {
            let _ = guard.execute(
                r#"
                INSERT OR REPLACE INTO tenant_usage_samples
                    (ts, tenant_id, username, disk_used_mb, inodes_used, bandwidth_gb)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
                params![
                    ts,
                    tenant_id,
                    username,
                    disk_used_mb,
                    inodes_used as i64,
                    bandwidth_gb
                ],
            );
        }
    }

    pub fn prune_old_time_series(&self, retention_days: i64) -> usize {
        let cutoff = Utc::now().timestamp() - retention_days.max(1) * 86_400;
        let Ok(guard) = self.conn.lock() else {
            return 0;
        };
        let n1 = guard
            .execute("DELETE FROM metrics_samples WHERE ts < ?1", params![cutoff])
            .unwrap_or(0);
        let n2 = guard
            .execute(
                "DELETE FROM tenant_usage_samples WHERE ts < ?1",
                params![cutoff],
            )
            .unwrap_or(0);
        n1 + n2
    }

    pub fn query_metrics_series(
        &self,
        since_ts: i64,
        bucket_secs: i64,
    ) -> (Vec<MetricsTimeSeriesPoint>, usize, u64) {
        let Ok(guard) = self.conn.lock() else {
            return (Vec::new(), 0, 0);
        };
        let raw_count: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM metrics_samples WHERE ts >= ?1",
                params![since_ts],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let total_rows: i64 = guard
            .query_row("SELECT COUNT(*) FROM metrics_samples", [], |r| r.get(0))
            .unwrap_or(0);
        // Approximate storage in KB (~80 bytes per indexed SQLite row)
        let est_kb = ((total_rows.max(0) as u64) * 80) / 1024 + 4;

        // If raw rows in window are already compact (<= 120), return raw resolution for crisp detail
        let effective_bucket = if raw_count <= 120 {
            1
        } else {
            bucket_secs.max(60)
        };

        let sql = if effective_bucket <= 1 {
            r#"
            SELECT ts, cpu_pct, cpu_pct, ram_pct, ram_pct, disk_pct, load_1m, net_in_mbps, net_out_mbps, ram_used_gb, disk_used_gb
            FROM metrics_samples
            WHERE ts >= ?1
            ORDER BY ts ASC
            LIMIT 240
            "#
        } else {
            r#"
            SELECT
                (ts / ?2) * ?2 AS bucket_ts,
                AVG(cpu_pct),
                MAX(cpu_pct),
                AVG(ram_pct),
                MAX(ram_pct),
                AVG(disk_pct),
                AVG(load_1m),
                AVG(net_in_mbps),
                AVG(net_out_mbps),
                AVG(ram_used_gb),
                AVG(disk_used_gb)
            FROM metrics_samples
            WHERE ts >= ?1
            GROUP BY bucket_ts
            ORDER BY bucket_ts ASC
            LIMIT 240
            "#
        };

        let Ok(mut stmt) = guard.prepare(sql) else {
            return (Vec::new(), raw_count.max(0) as usize, est_kb);
        };
        let mapper = |row: &rusqlite::Row<'_>| {
            let ts: i64 = row.get(0)?;
            let label = chrono::DateTime::<Utc>::from_timestamp(ts, 0)
                .map(|dt| dt.format("%m-%d %H:%M").to_string())
                .unwrap_or_default();
            Ok(MetricsTimeSeriesPoint {
                ts,
                label,
                cpu_pct: round1_f64(row.get(1)?),
                cpu_peak_pct: round1_f64(row.get(2)?),
                ram_pct: round1_f64(row.get(3)?),
                ram_peak_pct: round1_f64(row.get(4)?),
                disk_pct: round1_f64(row.get(5)?),
                load_1m: round2_f64(row.get(6)?),
                net_in_mbps: round2_f64(row.get(7)?),
                net_out_mbps: round2_f64(row.get(8)?),
                ram_used_gb: round2_f64(row.get(9)?),
                disk_used_gb: round2_f64(row.get(10)?),
            })
        };

        let points: Vec<MetricsTimeSeriesPoint> = if effective_bucket <= 1 {
            stmt.query_map(params![since_ts], mapper)
                .map(|r| r.flatten().collect())
                .unwrap_or_default()
        } else {
            stmt.query_map(params![since_ts, effective_bucket], mapper)
                .map(|r| r.flatten().collect())
                .unwrap_or_default()
        };

        (points, raw_count.max(0) as usize, est_kb)
    }

    pub fn query_tenant_usage_series(
        &self,
        tenant_id: &str,
        since_ts: i64,
        bucket_secs: i64,
    ) -> Vec<TenantUsagePoint> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let raw_count: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM tenant_usage_samples WHERE tenant_id = ?1 AND ts >= ?2",
                params![tenant_id, since_ts],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let eff = if raw_count <= 96 {
            1
        } else {
            bucket_secs.max(900)
        };
        let sql = if eff <= 1 {
            r#"
            SELECT ts, disk_used_mb, inodes_used, bandwidth_gb
            FROM tenant_usage_samples
            WHERE tenant_id = ?1 AND ts >= ?2
            ORDER BY ts ASC
            LIMIT 160
            "#
        } else {
            r#"
            SELECT
                (ts / ?3) * ?3 AS bucket_ts,
                AVG(disk_used_mb),
                CAST(AVG(inodes_used) AS INTEGER),
                MAX(bandwidth_gb)
            FROM tenant_usage_samples
            WHERE tenant_id = ?1 AND ts >= ?2
            GROUP BY bucket_ts
            ORDER BY bucket_ts ASC
            LIMIT 160
            "#
        };
        let Ok(mut stmt) = guard.prepare(sql) else {
            return Vec::new();
        };
        let mapper = |row: &rusqlite::Row<'_>| {
            let ts: i64 = row.get(0)?;
            let label = chrono::DateTime::<Utc>::from_timestamp(ts, 0)
                .map(|dt| dt.format("%m-%d %H:%M").to_string())
                .unwrap_or_default();
            Ok(TenantUsagePoint {
                ts,
                label,
                disk_used_mb: round2_f64(row.get(1)?),
                inodes_used: row.get::<_, i64>(2)?.max(0) as u64,
                bandwidth_gb: round2_f64(row.get(3)?),
            })
        };
        if eff <= 1 {
            stmt.query_map(params![tenant_id, since_ts], mapper)
                .map(|r| r.flatten().collect())
                .unwrap_or_default()
        } else {
            stmt.query_map(params![tenant_id, since_ts, eff], mapper)
                .map(|r| r.flatten().collect())
                .unwrap_or_default()
        }
    }
}

fn round1_f64(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2_f64(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsTimeSeriesPoint {
    pub ts: i64,
    pub label: String,
    pub cpu_pct: f64,
    pub cpu_peak_pct: f64,
    pub ram_pct: f64,
    pub ram_peak_pct: f64,
    pub disk_pct: f64,
    pub load_1m: f64,
    pub net_in_mbps: f64,
    pub net_out_mbps: f64,
    pub ram_used_gb: f64,
    pub disk_used_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TenantUsagePoint {
    pub ts: i64,
    pub label: String,
    pub disk_used_mb: f64,
    pub inodes_used: u64,
    pub bandwidth_gb: f64,
}

pub fn validate_portal_domain(domain: &str) -> Result<(), String> {
    if domain.len() < 3 || domain.len() > 253 || !domain.contains('.') {
        return Err("Domain must be a valid FQDN (e.g. shop.example.com)".to_string());
    }
    if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
        return Err("Domain contains invalid dot placement".to_string());
    }
    for label in domain.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err("Domain contains invalid characters".to_string());
        }
    }
    Ok(())
}

fn hash_portal_password(plain: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Argon2id hashing failed: {e}"))
}

fn verify_portal_password(plain: &str, stored_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPasskeyRecord {
    pub id: String,
    pub username: String,
    pub name: String,
    pub rp_id: String,
    #[serde(skip_serializing)]
    pub credential_json: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

impl ControlPlaneDb {
    pub fn list_admin_passkeys(&self) -> Vec<AdminPasskeyRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, username, name, rp_id, credential_json, created_at, last_used_at \
             FROM admin_passkeys ORDER BY created_at DESC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |row| {
            Ok(AdminPasskeyRecord {
                id: row.get(0)?,
                username: row.get(1)?,
                name: row.get(2)?,
                rp_id: row.get(3)?,
                credential_json: row.get(4)?,
                created_at: row.get(5)?,
                last_used_at: row.get(6)?,
            })
        })
        .ok()
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn list_admin_passkeys_for_rp(&self, rp_id: &str) -> Vec<AdminPasskeyRecord> {
        let Ok(guard) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut stmt) = guard.prepare(
            "SELECT id, username, name, rp_id, credential_json, created_at, last_used_at \
             FROM admin_passkeys WHERE rp_id = ?1 ORDER BY created_at DESC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([rp_id], |row| {
            Ok(AdminPasskeyRecord {
                id: row.get(0)?,
                username: row.get(1)?,
                name: row.get(2)?,
                rp_id: row.get(3)?,
                credential_json: row.get(4)?,
                created_at: row.get(5)?,
                last_used_at: row.get(6)?,
            })
        })
        .ok()
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn count_admin_passkeys_for_rp(&self, rp_id: &str) -> usize {
        let Ok(guard) = self.conn.lock() else {
            return 0;
        };
        guard
            .query_row(
                "SELECT COUNT(*) FROM admin_passkeys WHERE rp_id = ?1",
                [rp_id],
                |row| row.get::<_, i64>(0),
            )
            .ok()
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0)
    }

    pub fn insert_admin_passkey(&self, rec: &AdminPasskeyRecord) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                "INSERT INTO admin_passkeys (id, username, name, rp_id, credential_json, created_at, last_used_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    rec.id,
                    rec.username,
                    rec.name,
                    rec.rp_id,
                    rec.credential_json,
                    rec.created_at,
                    rec.last_used_at,
                ],
            )
            .map_err(|e| format!("failed to store passkey: {e}"))?;
        Ok(())
    }

    pub fn update_admin_passkey_usage(
        &self,
        id: &str,
        credential_json: &str,
        last_used_at: &str,
    ) -> Result<(), String> {
        let guard = self.conn.lock().map_err(|_| "DB lock poisoned".to_string())?;
        guard
            .execute(
                "UPDATE admin_passkeys SET credential_json = ?1, last_used_at = ?2 WHERE id = ?3",
                params![credential_json, last_used_at, id],
            )
            .map_err(|e| format!("failed to update passkey usage: {e}"))?;
        Ok(())
    }

    pub fn delete_admin_passkey(&self, id: &str) -> bool {
        let Ok(guard) = self.conn.lock() else {
            return false;
        };
        guard
            .execute("DELETE FROM admin_passkeys WHERE id = ?1", [id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_persists_fleet_nodes_audit_alerts_mailer_and_webhooks() {
        let db = ControlPlaneDb::open_in_memory().unwrap();
        let node = PersistedFleetNode {
            id: "sg-edge".into(),
            name: "Singapore Edge".into(),
            endpoint: "http://vpanel-edge-sg:9443".into(),
            bearer_token: Some("secret".into()),
            region: "Singapore".into(),
            connection_mode: "mtls-agent".into(),
            status: "online".into(),
            hostname: Some("vps-sg-edge-02".into()),
            version: Some("0.4.0".into()),
            last_checked: "2026-12-29 00:00:00 UTC".into(),
        };
        db.upsert_fleet_node(&node).unwrap();
        assert_eq!(db.load_fleet_nodes().len(), 1);

        db.append_audit("supardi", "127.0.0.1", "system", "Registered node", "sg-edge", "ok");
        assert_eq!(db.list_audit_logs(10).len(), 1);

        let ch = AlertChannelRecord {
            id: "alrt-1".into(),
            name: "Ops Discord".into(),
            channel_type: "discord".into(),
            gateway: None,
            target: "https://discord.com/api/webhooks/test".into(),
            enabled: true,
            events: vec!["server.offline".into()],
            last_tested: None,
        };
        db.upsert_alert_channel(&ch).unwrap();
        assert_eq!(db.list_alert_channels().len(), 1);

        let mut mailer = db.get_system_mailer();
        mailer.mode = "external-smtp".into();
        mailer.host = "smtp.resend.com".into();
        db.save_system_mailer(&mailer).unwrap();
        assert_eq!(db.get_system_mailer().mode, "external-smtp");

        let wh = StoredDeployWebhook {
            id: "wh-1".into(),
            slug: "api-prod".into(),
            name: "API Prod".into(),
            source: "github".into(),
            target_type: "docker".into(),
            target_name: "api-app".into(),
            branch: "main".into(),
            secret_plain: "whsec_0123456789abcdef".into(),
            secret_prefix: "whsec_0123...cdef".into(),
            endpoint_path: "/api/v1/webhooks/deploy/api-prod".into(),
            verify_hmac: true,
            enabled: true,
            last_triggered: "Never".into(),
            last_status: "never".into(),
        };
        db.upsert_deploy_webhook(&wh).unwrap();
        assert_eq!(db.list_deploy_webhooks().len(), 1);
        assert!(db.get_webhook_by_slug("api-prod").is_some());

        assert!(db.delete_fleet_node("sg-edge"));
        assert!(db.delete_alert_channel("alrt-1"));
        assert!(db.delete_deploy_webhook("wh-1"));
    }
}
