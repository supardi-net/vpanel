use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
            "#,
        )
        .map_err(|e| format!("failed to initialize SQLite schema: {e}"))?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            cipher_key,
        })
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
