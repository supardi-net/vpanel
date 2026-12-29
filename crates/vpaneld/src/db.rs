use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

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

#[derive(Clone)]
pub struct ControlPlaneDb {
    conn: Arc<Mutex<Connection>>,
}

impl ControlPlaneDb {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(data_dir)
            .map_err(|e| format!("failed to create data dir {}: {e}", data_dir.display()))?;
        let db_path = data_dir.join("vpanel.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("failed to open SQLite DB {}: {e}", db_path.display()))?;
        Self::init_schema(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("failed to open memory DB: {e}"))?;
        Self::init_schema(conn)
    }

    fn init_schema(conn: Connection) -> Result<Self, String> {
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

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
            "#,
        )
        .map_err(|e| format!("failed to initialize SQLite schema: {e}"))?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    // ---------- Fleet Nodes ----------

    pub fn upsert_fleet_node(&self, node: &PersistedFleetNode) -> Result<(), String> {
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
                    node.bearer_token,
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
            Ok(PersistedFleetNode {
                id: row.get(0)?,
                name: row.get(1)?,
                endpoint: row.get(2)?,
                bearer_token: row.get(3)?,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_persists_fleet_nodes_and_audit_logs() {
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
            version: Some("0.3.0".into()),
            last_checked: "2026-12-29 00:00:00 UTC".into(),
        };
        db.upsert_fleet_node(&node).unwrap();
        let nodes = db.load_fleet_nodes();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].id, "sg-edge");

        db.append_audit("supardi", "127.0.0.1", "system", "Registered node", "sg-edge", "ok");
        let logs = db.list_audit_logs(10);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].target, "sg-edge");

        assert!(db.delete_fleet_node("sg-edge"));
        assert!(db.load_fleet_nodes().is_empty());
    }
}
