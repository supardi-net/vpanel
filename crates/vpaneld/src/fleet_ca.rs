use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::sync::{Arc, RwLock};

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetCaInfo {
    pub ready: bool,
    pub subject: String,
    pub fingerprint_sha256: String,
    pub expires_at: String,
    pub mtls_client_ready: bool,
    pub ca_cert_pem: String,
    pub ca_cert_path: String,
    pub active_join_tokens: Vec<JoinTokenView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinTokenView {
    pub id: String,
    pub label: String,
    pub region: String,
    pub control_url: String,
    pub created_at: String,
    pub expires_at: String,
    pub consumed: bool,
    pub consumed_by: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StoredJoinToken {
    pub id: String,
    pub token_hash: String,
    pub label: String,
    pub region: String,
    pub control_url: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub consumed: bool,
    pub consumed_by: Option<String>,
}

impl From<&StoredJoinToken> for JoinTokenView {
    fn from(t: &StoredJoinToken) -> Self {
        Self {
            id: t.id.clone(),
            label: t.label.clone(),
            region: t.region.clone(),
            control_url: t.control_url.clone(),
            created_at: t.created_at.to_rfc3339(),
            expires_at: t.expires_at.to_rfc3339(),
            consumed: t.consumed,
            consumed_by: t.consumed_by.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedAgentCertBundle {
    pub ca_cert_pem: String,
    pub agent_cert_pem: String,
    pub agent_key_pem: String,
    pub fingerprint_sha256: String,
    pub expires_at: String,
}

#[derive(Clone)]
pub struct FleetCaManager {
    pki_dir: PathBuf,
    tokens: Arc<RwLock<HashMap<String, StoredJoinToken>>>,
}

fn chmod_0600(path: &Path) {
    #[cfg(unix)]
    {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

fn sha256_hex(input: &str) -> String {
    hex::encode(Sha256::digest(input.as_bytes()))
}

fn openssl_available() -> bool {
    StdCommand::new("openssl")
        .arg("version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn cert_metadata(cert_path: &Path) -> (String, String, String) {
    if !cert_path.is_file() || !openssl_available() {
        return (
            "CN=vPanel Fleet Internal CA".to_string(),
            String::new(),
            String::new(),
        );
    }
    let fp = StdCommand::new("openssl")
        .args(["x509", "-in"])
        .arg(cert_path)
        .args(["-noout", "-fingerprint", "-sha256"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .split_once('=')
                .map(|(_, v)| v.trim().to_string())
                .unwrap_or_default()
        })
        .unwrap_or_default();

    let enddate = StdCommand::new("openssl")
        .args(["x509", "-in"])
        .arg(cert_path)
        .args(["-noout", "-enddate"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .split_once('=')
                .map(|(_, v)| v.trim().to_string())
                .unwrap_or_default()
        })
        .unwrap_or_default();

    let subject = StdCommand::new("openssl")
        .args(["x509", "-in"])
        .arg(cert_path)
        .args(["-noout", "-subject"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .trim_start_matches("subject=")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "CN=vPanel Fleet Internal CA".to_string());

    (subject, fp, enddate)
}

fn sanitize_san_dns(raw: &str) -> Option<String> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.is_empty() || clean.len() > 253 {
        return None;
    }
    if clean
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        Some(clean)
    } else {
        None
    }
}

impl FleetCaManager {
    pub fn init(data_dir: &Path) -> Self {
        let pki_dir = data_dir.join("fleet-pki");
        let _ = fs::create_dir_all(&pki_dir);
        #[cfg(unix)]
        {
            let _ = fs::set_permissions(&pki_dir, fs::Permissions::from_mode(0o700));
        }
        let mgr = Self {
            pki_dir,
            tokens: Arc::new(RwLock::new(HashMap::new())),
        };
        let _ = mgr.ensure_ca_and_control_client();
        mgr
    }

    pub fn ca_cert_path(&self) -> PathBuf {
        self.pki_dir.join("ca.crt")
    }

    pub fn ca_key_path(&self) -> PathBuf {
        self.pki_dir.join("ca.key")
    }

    pub fn control_client_pem_path(&self) -> PathBuf {
        self.pki_dir.join("control-client.pem")
    }

    pub fn ensure_ca_and_control_client(&self) -> Result<(), String> {
        if !openssl_available() {
            return Err("openssl binary not found on PATH".to_string());
        }
        fs::create_dir_all(&self.pki_dir).map_err(|e| format!("mkdir fleet-pki failed: {e}"))?;

        let ca_key = self.ca_key_path();
        let ca_crt = self.ca_cert_path();

        if !ca_key.is_file() || !ca_crt.is_file() {
            let gen_key = StdCommand::new("openssl")
                .args(["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out"])
                .arg(&ca_key)
                .output()
                .map_err(|e| format!("openssl ecparam failed: {e}"))?;
            if !gen_key.status.success() {
                return Err(String::from_utf8_lossy(&gen_key.stderr).trim().to_string());
            }
            chmod_0600(&ca_key);

            let ext_cfg = self.pki_dir.join("ca-ext.cnf");
            fs::write(
                &ext_cfg,
                "[req]\n\
                 distinguished_name = dn\n\
                 x509_extensions = v3_ca\n\
                 prompt = no\n\
                 [dn]\n\
                 CN = vPanel Fleet Internal CA\n\
                 O = vPanel Control Plane\n\
                 [v3_ca]\n\
                 basicConstraints = critical, CA:TRUE, pathlen:0\n\
                 keyUsage = critical, keyCertSign, cRLSign\n\
                 subjectKeyIdentifier = hash\n",
            )
            .map_err(|e| format!("write ca-ext.cnf failed: {e}"))?;

            let req = StdCommand::new("openssl")
                .args(["req", "-x509", "-new", "-sha256", "-days", "3650", "-key"])
                .arg(&ca_key)
                .args(["-config"])
                .arg(&ext_cfg)
                .args(["-out"])
                .arg(&ca_crt)
                .output()
                .map_err(|e| format!("openssl req CA failed: {e}"))?;
            let _ = fs::remove_file(&ext_cfg);
            if !req.status.success() {
                return Err(String::from_utf8_lossy(&req.stderr).trim().to_string());
            }
        }

        // Provision Control Plane mTLS client identity bundle (`control-client.pem`)
        let client_pem = self.control_client_pem_path();
        if !client_pem.is_file() {
            let client_key = self.pki_dir.join("control-client.key");
            let client_csr = self.pki_dir.join("control-client.csr");
            let client_crt = self.pki_dir.join("control-client.crt");
            let client_ext = self.pki_dir.join("control-client-ext.cnf");

            let gk = StdCommand::new("openssl")
                .args(["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out"])
                .arg(&client_key)
                .output()
                .map_err(|e| format!("openssl client key failed: {e}"))?;
            if !gk.status.success() {
                return Err(String::from_utf8_lossy(&gk.stderr).trim().to_string());
            }
            chmod_0600(&client_key);

            let csr = StdCommand::new("openssl")
                .args(["req", "-new", "-key"])
                .arg(&client_key)
                .args(["-subj", "/CN=vpanel-control-plane/O=vPanel Fleet", "-out"])
                .arg(&client_csr)
                .output()
                .map_err(|e| format!("openssl client csr failed: {e}"))?;
            if !csr.status.success() {
                return Err(String::from_utf8_lossy(&csr.stderr).trim().to_string());
            }

            fs::write(
                &client_ext,
                "basicConstraints = CA:FALSE\n\
                 keyUsage = critical, digitalSignature\n\
                 extendedKeyUsage = clientAuth\n",
            )
            .map_err(|e| format!("write client ext failed: {e}"))?;

            let sign = StdCommand::new("openssl")
                .args(["x509", "-req", "-in"])
                .arg(&client_csr)
                .args(["-CA"])
                .arg(&ca_crt)
                .args(["-CAkey"])
                .arg(&ca_key)
                .args([
                    "-CAcreateserial",
                    "-out",
                ])
                .arg(&client_crt)
                .args(["-days", "825", "-sha256", "-extfile"])
                .arg(&client_ext)
                .output()
                .map_err(|e| format!("openssl sign client cert failed: {e}"))?;

            let _ = fs::remove_file(&client_csr);
            let _ = fs::remove_file(&client_ext);
            if !sign.status.success() {
                return Err(String::from_utf8_lossy(&sign.stderr).trim().to_string());
            }

            let crt_str = fs::read_to_string(&client_crt).unwrap_or_default();
            let key_str = fs::read_to_string(&client_key).unwrap_or_default();
            fs::write(&client_pem, format!("{crt_str}\n{key_str}"))
                .map_err(|e| format!("write control-client.pem failed: {e}"))?;
            chmod_0600(&client_pem);
        }

        Ok(())
    }

    pub fn info(&self) -> FleetCaInfo {
        let _ = self.ensure_ca_and_control_client();
        let ca_crt = self.ca_cert_path();
        let ready = ca_crt.is_file() && self.ca_key_path().is_file();
        let ca_cert_pem = fs::read_to_string(&ca_crt).unwrap_or_default();
        let (subject, fp, expires_at) = cert_metadata(&ca_crt);
        let now = Utc::now();
        let mut active_join_tokens: Vec<JoinTokenView> = self
            .tokens
            .read()
            .map(|g| {
                g.values()
                    .filter(|t| !t.consumed && t.expires_at > now)
                    .map(JoinTokenView::from)
                    .collect()
            })
            .unwrap_or_default();
        active_join_tokens.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        FleetCaInfo {
            ready,
            subject,
            fingerprint_sha256: fp,
            expires_at,
            mtls_client_ready: self.control_client_pem_path().is_file(),
            ca_cert_pem,
            ca_cert_path: ca_crt.display().to_string(),
            active_join_tokens,
        }
    }

    pub fn create_join_token(
        &self,
        label: String,
        region: String,
        control_url: String,
        ttl_minutes: i64,
    ) -> (StoredJoinToken, String) {
        let ttl = ttl_minutes.clamp(5, 60);
        let raw_token = format!("vpj_{}", random_hex(24));
        let token_id = format!("jt-{}", random_hex(6));
        let now = Utc::now();
        let entry = StoredJoinToken {
            id: token_id.clone(),
            token_hash: sha256_hex(&raw_token),
            label,
            region,
            control_url,
            created_at: now,
            expires_at: now + ChronoDuration::minutes(ttl),
            consumed: false,
            consumed_by: None,
        };
        if let Ok(mut guard) = self.tokens.write() {
            // Prune expired tokens
            guard.retain(|_, v| !v.consumed && v.expires_at > now);
            guard.insert(token_id, entry.clone());
        }
        (entry, raw_token)
    }

    pub fn revoke_join_token(&self, token_id: &str) -> bool {
        self.tokens
            .write()
            .map(|mut g| g.remove(token_id).is_some())
            .unwrap_or(false)
    }

    /// Atomically verifies and consumes a single-use join token (constant-time hash check).
    pub fn consume_join_token(
        &self,
        raw_token: &str,
        consumer_label: &str,
    ) -> Result<StoredJoinToken, String> {
        let clean = raw_token.trim();
        if clean.len() < 16 || !clean.starts_with("vpj_") {
            return Err("Invalid join token format".to_string());
        }
        let target_hash = sha256_hex(clean);
        let now = Utc::now();
        let mut guard = self
            .tokens
            .write()
            .map_err(|_| "Fleet CA token store lock poisoned".to_string())?;

        let mut matched_id: Option<String> = None;
        for (id, tok) in guard.iter() {
            if vpanel_core::constant_time_eq(tok.token_hash.as_bytes(), target_hash.as_bytes()) {
                matched_id = Some(id.clone());
                break;
            }
        }
        let Some(id) = matched_id else {
            return Err("Join token is invalid, revoked, or expired".to_string());
        };
        let tok = guard.get_mut(&id).ok_or_else(|| "Join token missing".to_string())?;
        if tok.consumed {
            return Err("Join token has already been used".to_string());
        }
        if tok.expires_at <= now {
            return Err("Join token has expired — generate a fresh 15m token in /servers".to_string());
        }
        tok.consumed = true;
        tok.consumed_by = Some(consumer_label.to_string());
        Ok(tok.clone())
    }

    /// Generates an ECDSA P-256 server+client mTLS certificate for a joining `vpanel-agent`
    /// signed by the Control Plane's Internal CA.
    pub fn issue_agent_certificate(
        &self,
        node_id: &str,
        hostname: &str,
        ip: Option<&str>,
    ) -> Result<SignedAgentCertBundle, String> {
        self.ensure_ca_and_control_client()?;

        let work_dir = self
            .pki_dir
            .join(format!("enroll-{}-{}", random_hex(4), Utc::now().timestamp_millis()));
        fs::create_dir_all(&work_dir).map_err(|e| format!("mkdir enroll temp failed: {e}"))?;

        let key_path = work_dir.join("agent.key");
        let csr_path = work_dir.join("agent.csr");
        let crt_path = work_dir.join("agent.crt");
        let ext_path = work_dir.join("agent-ext.cnf");

        let result = (|| -> Result<SignedAgentCertBundle, String> {
            let gk = StdCommand::new("openssl")
                .args(["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out"])
                .arg(&key_path)
                .output()
                .map_err(|e| format!("openssl agent key failed: {e}"))?;
            if !gk.status.success() {
                return Err(String::from_utf8_lossy(&gk.stderr).trim().to_string());
            }
            chmod_0600(&key_path);

            let safe_cn = sanitize_san_dns(hostname)
                .or_else(|| sanitize_san_dns(node_id))
                .unwrap_or_else(|| "vpanel-agent".to_string());

            let csr = StdCommand::new("openssl")
                .args(["req", "-new", "-key"])
                .arg(&key_path)
                .args([
                    "-subj",
                    &format!("/CN={safe_cn}/O=vPanel Fleet Agent"),
                    "-out",
                ])
                .arg(&csr_path)
                .output()
                .map_err(|e| format!("openssl agent csr failed: {e}"))?;
            if !csr.status.success() {
                return Err(String::from_utf8_lossy(&csr.stderr).trim().to_string());
            }

            let mut sans: Vec<String> = vec![
                format!("DNS:{safe_cn}"),
                "DNS:localhost".to_string(),
                "IP:127.0.0.1".to_string(),
            ];
            if let Some(raw_ip) = ip.map(str::trim).filter(|s| !s.is_empty()) {
                if let Ok(parsed_ip) = raw_ip.parse::<IpAddr>() {
                    let ip_san = format!("IP:{parsed_ip}");
                    if !sans.contains(&ip_san) {
                        sans.push(ip_san);
                    }
                } else if let Some(dns) = sanitize_san_dns(raw_ip) {
                    let dns_san = format!("DNS:{dns}");
                    if !sans.contains(&dns_san) {
                        sans.push(dns_san);
                    }
                }
            }

            fs::write(
                &ext_path,
                format!(
                    "basicConstraints = CA:FALSE\n\
                     keyUsage = critical, digitalSignature, keyEncipherment\n\
                     extendedKeyUsage = serverAuth, clientAuth\n\
                     subjectAltName = {}\n",
                    sans.join(", ")
                ),
            )
            .map_err(|e| format!("write agent-ext.cnf failed: {e}"))?;

            let sign = StdCommand::new("openssl")
                .args(["x509", "-req", "-in"])
                .arg(&csr_path)
                .args(["-CA"])
                .arg(self.ca_cert_path())
                .args(["-CAkey"])
                .arg(self.ca_key_path())
                .args(["-CAcreateserial", "-out"])
                .arg(&crt_path)
                .args(["-days", "825", "-sha256", "-extfile"])
                .arg(&ext_path)
                .output()
                .map_err(|e| format!("openssl sign agent cert failed: {e}"))?;
            if !sign.status.success() {
                return Err(String::from_utf8_lossy(&sign.stderr).trim().to_string());
            }

            let (_, fp, expires_at) = cert_metadata(&crt_path);
            let ca_cert_pem = fs::read_to_string(self.ca_cert_path())
                .map_err(|e| format!("read ca.crt failed: {e}"))?;
            let agent_cert_pem = fs::read_to_string(&crt_path)
                .map_err(|e| format!("read agent.crt failed: {e}"))?;
            let agent_key_pem = fs::read_to_string(&key_path)
                .map_err(|e| format!("read agent.key failed: {e}"))?;

            Ok(SignedAgentCertBundle {
                ca_cert_pem,
                agent_cert_pem,
                agent_key_pem,
                fingerprint_sha256: fp,
                expires_at,
            })
        })();

        let _ = fs::remove_dir_all(&work_dir);
        result
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJoinTokenRequest {
    pub label: Option<String>,
    pub region: Option<String>,
    pub control_url: Option<String>,
    pub ttl_minutes: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrollAgentRequest {
    pub join_token: String,
    pub name: Option<String>,
    pub hostname: String,
    pub ip: Option<String>,
    pub port: Option<u16>,
    pub region: Option<String>,
    pub endpoint: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_ca_signs_agent_cert_and_enforces_single_use_join_tokens() {
        let dir = std::env::temp_dir().join(format!(
            "vpanel-fleet-ca-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        let mgr = FleetCaManager::init(&dir);

        let info = mgr.info();
        assert!(info.ready, "CA should initialize cleanly with openssl");
        assert!(info.mtls_client_ready, "Control plane mTLS client identity must be provisioned");
        assert!(info.ca_cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(!info.fingerprint_sha256.is_empty());

        let (tok, raw) = mgr.create_join_token(
            "SG Edge 02".to_string(),
            "Singapore".to_string(),
            "https://panel.example.test".to_string(),
            15,
        );
        assert!(raw.starts_with("vpj_"));
        assert_eq!(mgr.info().active_join_tokens.len(), 1);

        // Consuming once succeeds
        let consumed = mgr.consume_join_token(&raw, "edge-sg-02").unwrap();
        assert_eq!(consumed.id, tok.id);
        // Replaying the same token fails (single-use)
        assert!(mgr.consume_join_token(&raw, "attacker").is_err());

        // Sign an agent certificate with IP + DNS SAN
        let bundle = mgr
            .issue_agent_certificate("node-sg-02", "edge-sg-02.internal", Some("10.10.0.22"))
            .unwrap();
        assert!(bundle.agent_cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(bundle.agent_key_pem.contains("BEGIN EC PRIVATE KEY") || bundle.agent_key_pem.contains("BEGIN PRIVATE KEY"));
        assert!(bundle.ca_cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(!bundle.fingerprint_sha256.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
