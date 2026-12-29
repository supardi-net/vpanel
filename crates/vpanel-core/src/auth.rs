use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand::RngCore;
use sha1::Sha1;
use sha2::Sha256;

use crate::types::AuthSessionInfo;

type HmacSha256 = Hmac<Sha256>;
type HmacSha1 = Hmac<Sha1>;

pub const SESSION_COOKIE_NAME: &str = "vpanel_session";

#[derive(Clone)]
pub struct AuthManager {
    inner: Arc<AuthInner>,
}

struct AuthInner {
    admin_username: String,
    admin_password_hash: String,
    totp_secret_bytes: Option<Vec<u8>>,
    signing_key: [u8; 32],
    require_auth: bool,
    sessions: RwLock<HashMap<String, AuthSessionInfo>>,
}

impl AuthManager {
    pub fn new(
        admin_username: impl Into<String>,
        admin_password_plain: &str,
        totp_secret_base32: Option<&str>,
        require_auth: bool,
    ) -> Self {
        let admin_password_hash =
            hash_password(admin_password_plain).expect("failed to hash admin password with Argon2id");
        let mut signing_key = [0u8; 32];
        OsRng.fill_bytes(&mut signing_key);

        let totp_secret_bytes = totp_secret_base32.and_then(decode_base32);

        Self {
            inner: Arc::new(AuthInner {
                admin_username: admin_username.into(),
                admin_password_hash,
                totp_secret_bytes,
                signing_key,
                require_auth,
                sessions: RwLock::new(HashMap::new()),
            }),
        }
    }

    pub fn require_auth(&self) -> bool {
        self.inner.require_auth
    }

    pub fn totp_enabled(&self) -> bool {
        self.inner.totp_secret_bytes.is_some()
    }

    pub fn verify_credentials(
        &self,
        username: &str,
        password: &str,
        totp_code: Option<&str>,
    ) -> Result<(), &'static str> {
        if username.trim() != self.inner.admin_username {
            return Err("Invalid username or password");
        }
        if !verify_password(password, &self.inner.admin_password_hash) {
            return Err("Invalid username or password");
        }
        if let Some(secret) = &self.inner.totp_secret_bytes {
            let code = totp_code.unwrap_or("").trim();
            if !verify_totp_now(secret, code) {
                return Err("Invalid 6-digit 2FA TOTP code");
            }
        }
        Ok(())
    }

    pub fn create_session(&self, username: &str, method: &str) -> (String, AuthSessionInfo) {
        let mut id_bytes = [0u8; 18];
        OsRng.fill_bytes(&mut id_bytes);
        let session_id = URL_SAFE_NO_PAD.encode(id_bytes);
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

        let info = AuthSessionInfo {
            id: session_id.clone(),
            username: username.to_string(),
            role: "owner".to_string(),
            created_at: now.clone(),
            last_active: now,
            method: method.to_string(),
        };

        if let Ok(mut guard) = self.inner.sessions.write() {
            guard.insert(session_id.clone(), info.clone());
        }

        let token = self.sign_token(&session_id);
        (token, info)
    }

    pub fn verify_cookie_header(&self, cookie_header: Option<&str>) -> Option<AuthSessionInfo> {
        let raw = cookie_header?;
        let token = extract_cookie(raw, SESSION_COOKIE_NAME)?;
        let session_id = self.verify_token(&token)?;

        let mut guard = self.inner.sessions.write().ok()?;
        let session = guard.get_mut(&session_id)?;
        session.last_active = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        Some(session.clone())
    }

    pub fn revoke_by_cookie(&self, cookie_header: Option<&str>) -> bool {
        let Some(raw) = cookie_header else {
            return false;
        };
        let Some(token) = extract_cookie(raw, SESSION_COOKIE_NAME) else {
            return false;
        };
        let Some(session_id) = self.verify_token(&token) else {
            return false;
        };
        self.revoke_session(&session_id)
    }

    pub fn revoke_session(&self, session_id: &str) -> bool {
        if let Ok(mut guard) = self.inner.sessions.write() {
            return guard.remove(session_id).is_some();
        }
        false
    }

    pub fn list_sessions(&self) -> Vec<AuthSessionInfo> {
        self.inner
            .sessions
            .read()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn build_set_cookie(&self, token: &str) -> String {
        format!(
            "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age=43200"
        )
    }

    pub fn build_clear_cookie(&self) -> String {
        format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
    }

    fn sign_token(&self, session_id: &str) -> String {
        let mut mac =
            HmacSha256::new_from_slice(&self.inner.signing_key).expect("HMAC accepts any key size");
        mac.update(session_id.as_bytes());
        let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        format!("{session_id}.{sig}")
    }

    fn verify_token(&self, token: &str) -> Option<String> {
        let (session_id, sig_b64) = token.split_once('.')?;
        let sig_bytes = URL_SAFE_NO_PAD.decode(sig_b64).ok()?;
        let mut mac =
            HmacSha256::new_from_slice(&self.inner.signing_key).expect("HMAC accepts any key size");
        mac.update(session_id.as_bytes());
        mac.verify_slice(&sig_bytes).ok()?;
        Some(session_id.to_string())
    }
}

pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    Ok(argon2.hash_password(password.as_bytes(), &salt)?.to_string())
}

pub fn verify_password(password: &str, phc_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn extract_cookie(cookie_header: &str, name: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// RFC 4648 Base32 decoder (case-insensitive, ignores spaces & '=' padding).
pub fn decode_base32(input: &str) -> Option<Vec<u8>> {
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;
    let mut out = Vec::new();

    for ch in input.chars() {
        if ch.is_whitespace() || ch == '=' || ch == '-' {
            continue;
        }
        let val = match ch.to_ascii_uppercase() {
            'A'..='Z' => (ch.to_ascii_uppercase() as u8) - b'A',
            '2'..='7' => (ch as u8) - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | (val as u32);
        bits_left += 5;
        if bits_left >= 8 {
            bits_left -= 8;
            out.push(((buffer >> bits_left) & 0xFF) as u8);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// RFC 6238 TOTP (6 digits, 30-second step, HMAC-SHA1).
pub fn generate_totp_at(secret: &[u8], unix_secs: u64) -> String {
    let counter = unix_secs / 30;
    let mut mac = HmacSha1::new_from_slice(secret).expect("HMAC-SHA1 accepts any key size");
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 0x0f) as usize;
    let binary = (((digest[offset] & 0x7f) as u32) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);
    format!("{:06}", binary % 1_000_000)
}

pub fn verify_totp_now(secret: &[u8], code: &str) -> bool {
    let clean: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    if clean.len() != 6 {
        return false;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    for drift in [-30_i64, 0, 30] {
        let ts = now.saturating_add_signed(drift);
        if generate_totp_at(secret, ts) == clean {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_hashes_and_verifies_password() {
        let hash = hash_password("s3cur3-vPanel!").expect("hash");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("s3cur3-vPanel!", &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn rfc6238_totp_and_base32_verify_correctly() {
        // RFC 6238 test vector secret: "12345678901234567890" -> Base32 "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        let secret = decode_base32("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").expect("base32");
        assert_eq!(secret, b"12345678901234567890");
        // At t=59, RFC 6238 SHA1 6-digit code is 287082
        assert_eq!(generate_totp_at(&secret, 59), "287082");
    }

    #[test]
    fn signed_session_cookie_lifecycle_works() {
        let mgr = AuthManager::new("admin", "secret123", None, true);
        assert!(mgr.verify_credentials("admin", "secret123", None).is_ok());
        assert!(mgr.verify_credentials("admin", "badpass", None).is_err());

        let (token, session) = mgr.create_session("admin", "password");
        let header = format!("foo=bar; {SESSION_COOKIE_NAME}={token}");
        let verified = mgr.verify_cookie_header(Some(&header)).expect("valid session");
        assert_eq!(verified.id, session.id);
        assert_eq!(verified.username, "admin");

        // Tampered token must fail
        let tampered = format!("{SESSION_COOKIE_NAME}={token}x");
        assert!(mgr.verify_cookie_header(Some(&tampered)).is_none());

        // Revoked session must fail
        assert!(mgr.revoke_session(&session.id));
        assert!(mgr.verify_cookie_header(Some(&header)).is_none());
    }
}
