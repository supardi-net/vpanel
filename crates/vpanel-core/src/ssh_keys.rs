//! Real Linux OpenSSH `authorized_keys` manager with RFC/OpenSSH SHA-256 fingerprinting.
//!
//! Reads and mutates `authorized_keys` cleanly without clobbering existing host keys,
//! enforces `0700` on `.ssh/` and `0600` on `authorized_keys`, and blocks malformed
//! or multi-line key injection payloads.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD as B64_STD, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const ALLOWED_ALGORITHMS: &[&str] = &["ssh-ed25519", "ssh-rsa", "ecdsa-sha2-nistp256"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyRecord {
    pub id: String,
    pub label: String,
    pub username: String,
    pub algorithm: String,
    pub fingerprint: String,
    pub public_key: String,
    pub added_at: String,
    pub last_used: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSshKeyRequest {
    pub label: String,
    #[serde(default = "default_ssh_user")]
    pub username: String,
    pub public_key: String,
}

fn default_ssh_user() -> String {
    "root".to_string()
}

pub fn resolve_authorized_keys_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("VPANEL_SSH_AUTHORIZED_KEYS") {
        if !explicit.trim().is_empty() {
            return PathBuf::from(explicit.trim());
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home.trim()).join(".ssh").join("authorized_keys");
        }
    }
    PathBuf::from("/root/.ssh/authorized_keys")
}

/// Computes the standard OpenSSH `SHA256:<base64-no-pad>` fingerprint from a base64 key blob.
pub fn compute_openssh_fingerprint(key_blob_b64: &str) -> Result<String, String> {
    let raw = B64_STD
        .decode(key_blob_b64.as_bytes())
        .map_err(|_| "Invalid base64 key material in SSH public key".to_string())?;
    if raw.len() < 16 {
        return Err("SSH public key material is too short to be valid".to_string());
    }
    let digest = Sha256::digest(&raw);
    let b64 = B64_STD.encode(digest).trim_end_matches('=').to_string();
    Ok(format!("SHA256:{b64}"))
}

fn stable_id_for_fingerprint(fp: &str) -> String {
    let digest = Sha256::digest(fp.as_bytes());
    format!("ssh-{}", URL_SAFE_NO_PAD.encode(&digest[..9]))
}

fn parse_authorized_keys_line(line: &str) -> Option<SshKeyRecord> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let mut parts = trimmed.splitn(3, char::is_whitespace);
    let alg = parts.next()?.trim();
    if !ALLOWED_ALGORITHMS.contains(&alg) {
        return None;
    }
    let blob = parts.next()?.trim();
    let fp = compute_openssh_fingerprint(blob).ok()?;
    let comment = parts.next().map(str::trim).unwrap_or("");

    let (username, label, added_at) = if let Some(meta) = comment.strip_prefix("vpanel:") {
        let segs: Vec<&str> = meta.splitn(3, '|').collect();
        (
            segs.first().copied().unwrap_or("root").to_string(),
            segs.get(1).copied().unwrap_or("SSH Key").to_string(),
            segs.get(2).copied().unwrap_or("Host key").to_string(),
        )
    } else {
        (
            "root".to_string(),
            if comment.is_empty() {
                "Authorized Host Key".to_string()
            } else {
                comment.to_string()
            },
            "Existing".to_string(),
        )
    };

    Some(SshKeyRecord {
        id: stable_id_for_fingerprint(&fp),
        label,
        username,
        algorithm: alg.to_string(),
        fingerprint: fp,
        public_key: format!("{alg} {blob}"),
        added_at,
        last_used: "Authorized".to_string(),
    })
}

pub fn list_ssh_keys_at(path: &Path) -> Vec<SshKeyRecord> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines().filter_map(parse_authorized_keys_line).collect()
}

pub fn list_ssh_keys() -> Vec<SshKeyRecord> {
    list_ssh_keys_at(&resolve_authorized_keys_path())
}

pub fn add_ssh_key_at(path: &Path, req: AddSshKeyRequest) -> Result<SshKeyRecord, String> {
    let label = req.label.trim().replace(['\n', '\r', '|'], " ");
    if label.is_empty() || label.len() > 80 {
        return Err("Key label must be 1-80 characters".to_string());
    }
    let username = req.username.trim().replace(['\n', '\r', '|', ' '], "");
    let username = if username.is_empty() {
        "root".to_string()
    } else {
        username
    };

    let raw_key = req.public_key.trim();
    if raw_key.contains('\n') || raw_key.contains('\r') || raw_key.contains('\0') {
        return Err("Public key must be a single line without newline characters".to_string());
    }

    let mut parts = raw_key.split_whitespace();
    let alg = parts
        .next()
        .ok_or_else(|| "SSH public key algorithm is required (e.g. ssh-ed25519)".to_string())?;
    if !ALLOWED_ALGORITHMS.contains(&alg) {
        return Err(format!(
            "Unsupported SSH key algorithm '{alg}'. Allowed: ssh-ed25519, ssh-rsa, ecdsa-sha2-nistp256"
        ));
    }
    let blob = parts
        .next()
        .ok_or_else(|| "SSH public key base64 body is missing".to_string())?;

    let fp = compute_openssh_fingerprint(blob)?;
    let id = stable_id_for_fingerprint(&fp);

    let existing = list_ssh_keys_at(path);
    if existing.iter().any(|k| k.fingerprint == fp) {
        return Err("This SSH public key is already authorized".to_string());
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating .ssh directory: {e}"))?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }

    let added_at = Utc::now().format("%Y-%m-%d").to_string();
    let line = format!("{alg} {blob} vpanel:{username}|{label}|{added_at}\n");

    let mut content = fs::read_to_string(path).unwrap_or_default();
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(&line);

    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content).map_err(|e| format!("Failed writing authorized_keys: {e}"))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    fs::rename(&tmp, path).map_err(|e| format!("Failed atomically updating authorized_keys: {e}"))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));

    Ok(SshKeyRecord {
        id,
        label,
        username,
        algorithm: alg.to_string(),
        fingerprint: fp,
        public_key: format!("{alg} {blob}"),
        added_at,
        last_used: "Just added".to_string(),
    })
}

pub fn add_ssh_key(req: AddSshKeyRequest) -> Result<SshKeyRecord, String> {
    add_ssh_key_at(&resolve_authorized_keys_path(), req)
}

pub fn delete_ssh_key_at(path: &Path, id: &str) -> Result<bool, String> {
    let raw = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Ok(false),
    };

    let mut kept = Vec::new();
    let mut removed = false;
    for line in raw.lines() {
        if let Some(parsed) = parse_authorized_keys_line(line) {
            if parsed.id == id {
                removed = true;
                continue;
            }
        }
        kept.push(line);
    }

    if !removed {
        return Ok(false);
    }

    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }

    let tmp = path.with_extension("tmp");
    fs::write(&tmp, out).map_err(|e| format!("Failed writing authorized_keys: {e}"))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    fs::rename(&tmp, path).map_err(|e| format!("Failed updating authorized_keys: {e}"))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));

    Ok(true)
}

pub fn delete_ssh_key(id: &str) -> Result<bool, String> {
    delete_ssh_key_at(&resolve_authorized_keys_path(), id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_ED25519: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl test@vpanel";

    #[test]
    fn adds_lists_and_deletes_ssh_keys_with_0600_and_real_sha256_fingerprint() {
        let dir = std::env::temp_dir().join(format!(
            "vpanel-ssh-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let path = dir.join(".ssh").join("authorized_keys");

        let rec = add_ssh_key_at(
            &path,
            AddSshKeyRequest {
                label: "MacBook Pro".into(),
                username: "supardi".into(),
                public_key: SAMPLE_ED25519.into(),
            },
        )
        .unwrap();

        assert!(rec.fingerprint.starts_with("SHA256:"));
        assert_eq!(rec.algorithm, "ssh-ed25519");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        // Duplicate key rejected
        assert!(add_ssh_key_at(
            &path,
            AddSshKeyRequest {
                label: "Dup".into(),
                username: "supardi".into(),
                public_key: SAMPLE_ED25519.into(),
            }
        )
        .is_err());

        // Multiline injection rejected
        assert!(add_ssh_key_at(
            &path,
            AddSshKeyRequest {
                label: "Evil".into(),
                username: "root".into(),
                public_key: format!("{SAMPLE_ED25519}\nssh-ed25519 AAAA"),
            }
        )
        .is_err());

        let listed = list_ssh_keys_at(&path);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, rec.id);

        assert!(delete_ssh_key_at(&path, &rec.id).unwrap());
        assert!(list_ssh_keys_at(&path).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
