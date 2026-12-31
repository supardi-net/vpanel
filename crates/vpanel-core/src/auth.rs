use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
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
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::types::AuthSessionInfo;

type HmacSha256 = Hmac<Sha256>;
type HmacSha1 = Hmac<Sha1>;

pub const SESSION_COOKIE_NAME: &str = "vpanel_session";
const SESSION_TTL_SECS: u64 = 60 * 60 * 24 * 7; // 7 days

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSession {
    info: AuthSessionInfo,
    expires_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelUserView {
    pub id: String,
    pub username: String,
    pub full_name: String,
    pub email: String,
    pub role: String, // "owner" | "admin" | "operator"
    pub shell: String,
    pub sudo: bool,
    pub last_login: String,
    pub status: String, // "active" | "locked"
    pub two_factor_enabled: bool,
    pub passkey_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredPanelUser {
    view: PanelUserView,
    password_hash: String,
    totp_secret_base32: Option<String>,
    #[serde(default)]
    pending_totp_secret_base32: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePanelUserRequest {
    pub username: String,
    #[serde(default)]
    pub full_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default = "default_user_role")]
    pub role: String,
    #[serde(default = "default_user_shell")]
    pub shell: String,
    #[serde(default)]
    pub sudo: bool,
    #[serde(default)]
    pub password: Option<String>,
}

fn default_user_role() -> String {
    "operator".to_string()
}

fn default_user_shell() -> String {
    "/bin/bash".to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedPanelUserResponse {
    pub user: PanelUserView,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generated_password: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleTotpResponse {
    pub user: PanelUserView,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub totp_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub otpauth_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTokenView {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub scopes: Vec<String>,
    pub created_at: String,
    pub last_used: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredApiToken {
    view: ApiTokenView,
    token_sha256: String,
    expires_at_epoch: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiTokenRequest {
    pub name: String,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default = "default_token_expires_days")]
    pub expires_days: u64,
}

fn default_token_expires_days() -> u64 {
    90
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedApiTokenResponse {
    pub token: ApiTokenView,
    pub secret: String,
}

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
    cookie_secure: bool,
    sessions_file: Option<PathBuf>,
    users_file: Option<PathBuf>,
    tokens_file: Option<PathBuf>,
    sessions: RwLock<HashMap<String, PersistedSession>>,
    users: RwLock<Vec<StoredPanelUser>>,
    tokens: RwLock<Vec<StoredApiToken>>,
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn set_mode(path: &Path, mode: u32) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

fn load_or_create_signing_key(data_dir: &Path) -> [u8; 32] {
    if let Ok(env_secret) = std::env::var("VPANEL_SESSION_SECRET") {
        let trimmed = env_secret.trim();
        if !trimmed.is_empty() {
            let hash = Sha256::digest(trimmed.as_bytes());
            let mut key = [0u8; 32];
            key.copy_from_slice(&hash);
            return key;
        }
    }

    let _ = fs::create_dir_all(data_dir);
    set_mode(data_dir, 0o700);
    let key_path = data_dir.join("session.key");
    if let Ok(raw) = fs::read(&key_path) {
        if raw.len() == 32 {
            set_mode(&key_path, 0o600);
            let mut key = [0u8; 32];
            key.copy_from_slice(&raw);
            return key;
        }
    }

    let mut key = [0u8; 32];
    OsRng.fill_bytes(&mut key);
    let tmp_path = data_dir.join("session.key.tmp");
    if fs::write(&tmp_path, key).is_ok() {
        set_mode(&tmp_path, 0o600);
        let _ = fs::rename(&tmp_path, &key_path);
        set_mode(&key_path, 0o600);
    }
    key
}

fn load_persisted_sessions(path: &Path) -> HashMap<String, PersistedSession> {
    let now = unix_now_secs();
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let Ok(mut map) = serde_json::from_str::<HashMap<String, PersistedSession>>(&raw) else {
        return HashMap::new();
    };
    map.retain(|_, s| s.expires_at_epoch > now);
    map
}

fn seed_owner_user(
    admin_username: &str,
    admin_password_hash: &str,
    totp_secret_base32: Option<&str>,
) -> StoredPanelUser {
    StoredPanelUser {
        view: PanelUserView {
            id: "usr-owner".to_string(),
            username: admin_username.to_string(),
            full_name: format!("{} (Owner)", admin_username),
            email: format!("{admin_username}@localhost"),
            role: "owner".to_string(),
            shell: "/bin/bash".to_string(),
            sudo: true,
            last_login: "Active".to_string(),
            status: "active".to_string(),
            two_factor_enabled: totp_secret_base32.is_some(),
            passkey_count: 0,
        },
        password_hash: admin_password_hash.to_string(),
        totp_secret_base32: totp_secret_base32.map(ToString::to_string),
        pending_totp_secret_base32: None,
    }
}

fn load_or_seed_users(
    path: &Path,
    admin_username: &str,
    admin_password_hash: &str,
    totp_secret_base32: Option<&str>,
) -> Vec<StoredPanelUser> {
    let mut users = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<StoredPanelUser>>(&raw).ok())
        .unwrap_or_default();

    if let Some(owner) = users.iter_mut().find(|u| u.view.role == "owner") {
        owner.view.username = admin_username.to_string();
        owner.password_hash = admin_password_hash.to_string();
        if totp_secret_base32.is_some() {
            owner.totp_secret_base32 = totp_secret_base32.map(ToString::to_string);
            owner.view.two_factor_enabled = true;
        }
    } else {
        users.insert(
            0,
            seed_owner_user(admin_username, admin_password_hash, totp_secret_base32),
        );
    }
    users
}

fn load_persisted_tokens(path: &Path) -> Vec<StoredApiToken> {
    let now = unix_now_secs();
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(mut list) = serde_json::from_str::<Vec<StoredApiToken>>(&raw) else {
        return Vec::new();
    };
    list.retain(|t| t.expires_at_epoch > now);
    list
}

fn encode_base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;
    for &b in bytes {
        buffer = (buffer << 8) | (b as u32);
        bits_left += 8;
        while bits_left >= 5 {
            bits_left -= 5;
            let idx = ((buffer >> bits_left) & 0x1f) as usize;
            out.push(ALPHABET[idx] as char);
        }
    }
    if bits_left > 0 {
        let idx = ((buffer << (5 - bits_left)) & 0x1f) as usize;
        out.push(ALPHABET[idx] as char);
    }
    out
}

impl AuthManager {
    pub fn new(
        admin_username: impl Into<String>,
        admin_password_plain: &str,
        totp_secret_base32: Option<&str>,
        require_auth: bool,
    ) -> Self {
        let admin_username = admin_username.into();
        let admin_password_hash =
            hash_password(admin_password_plain).expect("failed to hash admin password with Argon2id");
        let mut signing_key = [0u8; 32];
        OsRng.fill_bytes(&mut signing_key);

        let totp_secret_bytes = totp_secret_base32.and_then(decode_base32);
        let owner = seed_owner_user(&admin_username, &admin_password_hash, totp_secret_base32);

        Self {
            inner: Arc::new(AuthInner {
                admin_username,
                admin_password_hash,
                totp_secret_bytes,
                signing_key,
                require_auth,
                cookie_secure: false,
                sessions_file: None,
                users_file: None,
                tokens_file: None,
                sessions: RwLock::new(HashMap::new()),
                users: RwLock::new(vec![owner]),
                tokens: RwLock::new(Vec::new()),
            }),
        }
    }

    /// Production constructor: persists HMAC signing key (`0600`), active sessions (`0600`),
    /// panel users (`users.json` `0600`), and SHA-256 hashed API tokens (`api-tokens.json` `0600`)
    /// inside `data_dir` so restarting or upgrading `vpaneld` never logs out active admins.
    pub fn with_persistence(
        admin_username: impl Into<String>,
        admin_password_plain: &str,
        totp_secret_base32: Option<&str>,
        require_auth: bool,
        data_dir: &Path,
    ) -> Self {
        let admin_username = admin_username.into();
        let admin_password_hash =
            hash_password(admin_password_plain).expect("failed to hash admin password with Argon2id");
        let signing_key = load_or_create_signing_key(data_dir);
        let totp_secret_bytes = totp_secret_base32.and_then(decode_base32);
        let sessions_file = data_dir.join("sessions.json");
        let users_file = data_dir.join("users.json");
        let tokens_file = data_dir.join("api-tokens.json");
        let loaded_sessions = load_persisted_sessions(&sessions_file);
        let loaded_users = load_or_seed_users(
            &users_file,
            &admin_username,
            &admin_password_hash,
            totp_secret_base32,
        );
        let loaded_tokens = load_persisted_tokens(&tokens_file);
        let cookie_secure = matches!(
            std::env::var("VPANEL_COOKIE_SECURE").ok().as_deref(),
            Some("1" | "true" | "TRUE")
        );

        let mgr = Self {
            inner: Arc::new(AuthInner {
                admin_username,
                admin_password_hash,
                totp_secret_bytes,
                signing_key,
                require_auth,
                cookie_secure,
                sessions_file: Some(sessions_file),
                users_file: Some(users_file),
                tokens_file: Some(tokens_file),
                sessions: RwLock::new(loaded_sessions),
                users: RwLock::new(loaded_users),
                tokens: RwLock::new(loaded_tokens),
            }),
        };
        mgr.persist_sessions();
        mgr.persist_users();
        mgr.persist_tokens();
        mgr
    }

    fn persist_users(&self) {
        let Some(path) = &self.inner.users_file else {
            return;
        };
        let Ok(guard) = self.inner.users.read() else {
            return;
        };
        if let Ok(json) = serde_json::to_string_pretty(&*guard) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                set_mode(&tmp, 0o600);
                let _ = fs::rename(&tmp, path);
                set_mode(path, 0o600);
            }
        }
    }

    fn persist_tokens(&self) {
        let Some(path) = &self.inner.tokens_file else {
            return;
        };
        let now = unix_now_secs();
        let snapshot: Vec<StoredApiToken> = match self.inner.tokens.read() {
            Ok(guard) => guard
                .iter()
                .filter(|t| t.expires_at_epoch > now)
                .cloned()
                .collect(),
            Err(_) => return,
        };
        if let Ok(json) = serde_json::to_string_pretty(&snapshot) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                set_mode(&tmp, 0o600);
                let _ = fs::rename(&tmp, path);
                set_mode(path, 0o600);
            }
        }
    }

    fn persist_sessions(&self) {
        let Some(path) = &self.inner.sessions_file else {
            return;
        };
        let now = unix_now_secs();
        let snapshot = match self.inner.sessions.read() {
            Ok(guard) => {
                let mut filtered = HashMap::new();
                for (k, v) in guard.iter() {
                    if v.expires_at_epoch > now {
                        filtered.insert(k.clone(), v.clone());
                    }
                }
                filtered
            }
            Err(_) => return,
        };
        if let Ok(json) = serde_json::to_string_pretty(&snapshot) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                set_mode(&tmp, 0o600);
                let _ = fs::rename(&tmp, path);
                set_mode(path, 0o600);
            }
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
        let uname = username.trim();
        let matched = self.inner.users.read().ok().and_then(|g| {
            g.iter()
                .find(|u| u.view.username.eq_ignore_ascii_case(uname))
                .cloned()
        });

        if let Some(user) = matched {
            if user.view.status == "locked" {
                return Err("Account is locked by administrator");
            }
            if !verify_password(password, &user.password_hash) {
                return Err("Invalid username or password");
            }
            let secret_opt = user
                .totp_secret_base32
                .as_deref()
                .and_then(decode_base32)
                .or_else(|| {
                    if user.view.role == "owner" {
                        self.inner.totp_secret_bytes.clone()
                    } else {
                        None
                    }
                });
            if user.view.two_factor_enabled {
                if let Some(secret) = secret_opt {
                    let code = totp_code.unwrap_or("").trim();
                    if !verify_totp_now(&secret, code) {
                        return Err("Invalid 6-digit 2FA TOTP code");
                    }
                }
            }
            if let Ok(mut guard) = self.inner.users.write() {
                if let Some(u) = guard.iter_mut().find(|u| u.view.id == user.view.id) {
                    u.view.last_login = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
                }
            }
            self.persist_users();
            return Ok(());
        }

        if uname != self.inner.admin_username {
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

    pub fn list_users(&self) -> Vec<PanelUserView> {
        self.inner
            .users
            .read()
            .map(|g| g.iter().map(|u| u.view.clone()).collect())
            .unwrap_or_default()
    }

    pub fn create_user(
        &self,
        req: CreatePanelUserRequest,
    ) -> Result<CreatedPanelUserResponse, &'static str> {
        let username = req.username.trim().to_ascii_lowercase();
        if username.is_empty()
            || username.len() > 32
            || !username
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
        {
            return Err("Username must be 1-32 lowercase alphanumeric characters");
        }

        let role = match req.role.trim() {
            "admin" => "admin",
            "operator" => "operator",
            _ => "operator",
        };

        let (plain_pw, generated_password) = match req.password.as_deref().map(str::trim) {
            Some(p) if p.len() >= 8 => (p.to_string(), None),
            Some(p) if !p.is_empty() => return Err("Password must be at least 8 characters"),
            _ => {
                let mut raw = [0u8; 14];
                OsRng.fill_bytes(&mut raw);
                let pw = format!("vp_{}", URL_SAFE_NO_PAD.encode(raw));
                (pw.clone(), Some(pw))
            }
        };

        let password_hash = hash_password(&plain_pw).map_err(|_| "Password hashing failed")?;

        let mut guard = self
            .inner
            .users
            .write()
            .map_err(|_| "Users lock poisoned")?;
        if guard
            .iter()
            .any(|u| u.view.username.eq_ignore_ascii_case(&username))
        {
            return Err("A user with this username already exists");
        }

        let view = PanelUserView {
            id: format!("usr-{}", Utc::now().timestamp_millis()),
            username: username.clone(),
            full_name: if req.full_name.trim().is_empty() {
                username.clone()
            } else {
                req.full_name.trim().to_string()
            },
            email: if req.email.trim().is_empty() {
                format!("{username}@localhost")
            } else {
                req.email.trim().to_string()
            },
            role: role.to_string(),
            shell: if req.shell.trim().is_empty() {
                "/bin/bash".to_string()
            } else {
                req.shell.trim().to_string()
            },
            sudo: req.sudo,
            last_login: "Never".to_string(),
            status: "active".to_string(),
            two_factor_enabled: false,
            passkey_count: 0,
        };

        guard.push(StoredPanelUser {
            view: view.clone(),
            password_hash,
            totp_secret_base32: None,
            pending_totp_secret_base32: None,
        });
        drop(guard);
        self.persist_users();

        Ok(CreatedPanelUserResponse {
            user: view,
            generated_password,
        })
    }

    pub fn toggle_user_status(&self, id: &str) -> Result<PanelUserView, &'static str> {
        let mut guard = self
            .inner
            .users
            .write()
            .map_err(|_| "Users lock poisoned")?;
        let user = guard
            .iter_mut()
            .find(|u| u.view.id == id)
            .ok_or("User not found")?;
        if user.view.role == "owner" {
            return Err("Self-Protection Guard: owner account cannot be locked");
        }
        user.view.status = if user.view.status == "active" {
            "locked".to_string()
        } else {
            "active".to_string()
        };
        let out = user.view.clone();
        drop(guard);
        self.persist_users();
        Ok(out)
    }

    pub fn toggle_user_totp(&self, id: &str) -> Result<ToggleTotpResponse, &'static str> {
        let mut guard = self
            .inner
            .users
            .write()
            .map_err(|_| "Users lock poisoned")?;
        let user = guard
            .iter_mut()
            .find(|u| u.view.id == id)
            .ok_or("User not found")?;

        let (totp_secret, otpauth_uri) = if user.view.two_factor_enabled {
            user.view.two_factor_enabled = false;
            user.totp_secret_base32 = None;
            user.pending_totp_secret_base32 = None;
            (None, None)
        } else {
            // Two-step activation (anti-lockout): generate a pending secret WITHOUT activating 2FA yet.
            // 2FA only becomes active after `verify_user_totp` succeeds with a valid 6-digit OTP code.
            let mut secret = [0u8; 20];
            OsRng.fill_bytes(&mut secret);
            let b32 = encode_base32(&secret);
            let uri = format!(
                "otpauth://totp/vPanel:{}?secret={b32}&issuer=vPanel",
                user.view.username
            );
            user.pending_totp_secret_base32 = Some(b32.clone());
            (Some(b32), Some(uri))
        };

        let out = user.view.clone();
        drop(guard);
        self.persist_users();

        Ok(ToggleTotpResponse {
            user: out,
            totp_secret,
            otpauth_uri,
        })
    }

    /// Verifies a 6-digit RFC 6238 TOTP code. If the user has a pending enrollment secret,
    /// a valid 6-digit code promotes it to active and enables 2FA (`two_factor_enabled = true`).
    pub fn verify_user_totp(&self, id: &str, code: &str) -> Result<bool, &'static str> {
        let mut guard = self
            .inner
            .users
            .write()
            .map_err(|_| "Users lock poisoned")?;
        let user = guard
            .iter_mut()
            .find(|u| u.view.id == id)
            .ok_or("User not found")?;

        if let Some(pending_b32) = user.pending_totp_secret_base32.clone() {
            let secret_bytes = decode_base32(&pending_b32)
                .ok_or("Pending 2FA TOTP secret is invalid")?;
            if verify_totp_now(&secret_bytes, code.trim()) {
                user.totp_secret_base32 = Some(pending_b32);
                user.pending_totp_secret_base32 = None;
                user.view.two_factor_enabled = true;
                drop(guard);
                self.persist_users();
                return Ok(true);
            }
            return Ok(false);
        }

        let secret_bytes = user
            .totp_secret_base32
            .as_deref()
            .and_then(decode_base32)
            .or_else(|| {
                if user.view.role == "owner" {
                    self.inner.totp_secret_bytes.clone()
                } else {
                    None
                }
            })
            .ok_or("2FA TOTP is not enabled or pending for this user")?;
        Ok(verify_totp_now(&secret_bytes, code.trim()))
    }

    pub fn list_api_tokens(&self) -> Vec<ApiTokenView> {
        let now = unix_now_secs();
        self.inner
            .tokens
            .read()
            .map(|g| {
                g.iter()
                    .filter(|t| t.expires_at_epoch > now)
                    .map(|t| t.view.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn create_api_token(
        &self,
        req: CreateApiTokenRequest,
    ) -> Result<CreatedApiTokenResponse, &'static str> {
        let name = req.name.trim().to_string();
        if name.is_empty() || name.len() > 80 {
            return Err("Token name must be 1-80 characters");
        }
        let scopes = if req.scopes.is_empty() {
            vec!["metrics:read".to_string()]
        } else {
            req.scopes
        };
        let days = req.expires_days.clamp(1, 3650);

        let mut raw = [0u8; 32];
        OsRng.fill_bytes(&mut raw);
        let secret = format!("vpk_live_{}", URL_SAFE_NO_PAD.encode(raw));
        let token_sha256 = hex::encode(Sha256::digest(secret.as_bytes()));
        let prefix = format!("{}...", &secret[..14]);

        let now = Utc::now();
        let expires_dt = now + chrono::Duration::days(days as i64);
        let view = ApiTokenView {
            id: format!("tok-{}", now.timestamp_millis()),
            name,
            prefix,
            scopes,
            created_at: now.format("%Y-%m-%d").to_string(),
            last_used: "Never".to_string(),
            expires_at: expires_dt.format("%Y-%m-%d").to_string(),
        };

        let stored = StoredApiToken {
            view: view.clone(),
            token_sha256,
            expires_at_epoch: unix_now_secs() + days * 86_400,
        };

        if let Ok(mut guard) = self.inner.tokens.write() {
            guard.insert(0, stored);
        }
        self.persist_tokens();

        Ok(CreatedApiTokenResponse {
            token: view,
            secret,
        })
    }

    pub fn revoke_api_token(&self, id: &str) -> bool {
        let removed = if let Ok(mut guard) = self.inner.tokens.write() {
            let before = guard.len();
            guard.retain(|t| t.view.id != id);
            guard.len() < before
        } else {
            false
        };
        if removed {
            self.persist_tokens();
        }
        removed
    }

    pub fn verify_api_token(&self, raw_bearer: &str) -> Option<ApiTokenView> {
        if !raw_bearer.starts_with("vpk_live_") {
            return None;
        }
        let provided_hash = hex::encode(Sha256::digest(raw_bearer.as_bytes()));
        let now_epoch = unix_now_secs();
        let mut guard = self.inner.tokens.write().ok()?;
        let found = guard
            .iter_mut()
            .find(|t| t.token_sha256 == provided_hash && t.expires_at_epoch > now_epoch)?;
        found.view.last_used = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        let view = found.view.clone();
        drop(guard);
        self.persist_tokens();
        Some(view)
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

        let entry = PersistedSession {
            info: info.clone(),
            expires_at_epoch: unix_now_secs() + SESSION_TTL_SECS,
        };

        if let Ok(mut guard) = self.inner.sessions.write() {
            guard.insert(session_id.clone(), entry);
        }
        self.persist_sessions();

        let token = self.sign_token(&session_id);
        (token, info)
    }

    pub fn verify_cookie_header(&self, cookie_header: Option<&str>) -> Option<AuthSessionInfo> {
        let raw = cookie_header?;
        let token = extract_cookie(raw, SESSION_COOKIE_NAME)?;
        let session_id = self.verify_token(&token)?;

        let now_epoch = unix_now_secs();
        let mut guard = self.inner.sessions.write().ok()?;
        let session = guard.get_mut(&session_id)?;
        if session.expires_at_epoch <= now_epoch {
            guard.remove(&session_id);
            drop(guard);
            self.persist_sessions();
            return None;
        }
        session.info.last_active = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        Some(session.info.clone())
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
        let removed = if let Ok(mut guard) = self.inner.sessions.write() {
            guard.remove(session_id).is_some()
        } else {
            false
        };
        if removed {
            self.persist_sessions();
        }
        removed
    }

    pub fn list_sessions(&self) -> Vec<AuthSessionInfo> {
        let now_epoch = unix_now_secs();
        self.inner
            .sessions
            .read()
            .map(|g| {
                g.values()
                    .filter(|s| s.expires_at_epoch > now_epoch)
                    .map(|s| s.info.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn build_set_cookie(&self, token: &str) -> String {
        let secure = if self.inner.cookie_secure {
            "; Secure"
        } else {
            ""
        };
        format!(
            "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}{secure}"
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

    #[test]
    fn persisted_sessions_survive_auth_manager_restart() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vpanel-auth-persist-{nanos}"));

        let mgr1 = AuthManager::with_persistence("admin", "secret123", None, true, &dir);
        let (token, session) = mgr1.create_session("admin", "argon2id");
        let header = format!("{SESSION_COOKIE_NAME}={token}");
        assert!(mgr1.verify_cookie_header(Some(&header)).is_some());

        // Simulate daemon restart with a brand new AuthManager pointing to the same data_dir
        let mgr2 = AuthManager::with_persistence("admin", "secret123", None, true, &dir);
        let verified = mgr2.verify_cookie_header(Some(&header));
        assert_eq!(verified.map(|s| s.id), Some(session.id.clone()));

        assert!(mgr2.revoke_session(&session.id));
        let mgr3 = AuthManager::with_persistence("admin", "secret123", None, true, &dir);
        assert!(mgr3.verify_cookie_header(Some(&header)).is_none());

        // Scoped API Token: stored ONLY as SHA-256 hash, survives restart, authenticates & revokes cleanly
        let created_tok = mgr3
            .create_api_token(CreateApiTokenRequest {
                name: "CI Runner".into(),
                scopes: vec!["metrics:read".into()],
                expires_days: 30,
            })
            .unwrap();
        assert!(created_tok.secret.starts_with("vpk_live_"));
        let disk_tokens = fs::read_to_string(dir.join("api-tokens.json")).unwrap();
        assert!(!disk_tokens.contains(&created_tok.secret));

        let mgr4 = AuthManager::with_persistence("admin", "secret123", None, true, &dir);
        assert!(mgr4.verify_api_token(&created_tok.secret).is_some());
        assert!(mgr4.revoke_api_token(&created_tok.token.id));
        assert!(mgr4.verify_api_token(&created_tok.secret).is_none());

        // Panel Users: create operator, verify Argon2id login, lock blocks login, owner cannot be locked
        let created_usr = mgr4
            .create_user(CreatePanelUserRequest {
                username: "ops1".into(),
                full_name: "Ops One".into(),
                email: "ops1@vpanel.dev".into(),
                role: "operator".into(),
                shell: "/bin/bash".into(),
                sudo: false,
                password: Some("StrongPass123!".into()),
            })
            .unwrap();
        assert!(mgr4.verify_credentials("ops1", "StrongPass123!", None).is_ok());
        assert!(mgr4.toggle_user_status("usr-owner").is_err());
        let locked = mgr4.toggle_user_status(&created_usr.user.id).unwrap();
        assert_eq!(locked.status, "locked");
        assert!(mgr4.verify_credentials("ops1", "StrongPass123!", None).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
