use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::Utc;
use rand::{rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};

const SFTP_GROUP: &str = "vpanel-sftp";
const SSHD_DROPIN_PATH: &str = "/etc/ssh/sshd_config.d/90-vpanel-sftp.conf";

const PROTECTED_USERNAMES: &[&str] = &[
    "root",
    "daemon",
    "bin",
    "sys",
    "sync",
    "games",
    "man",
    "lp",
    "mail",
    "news",
    "uucp",
    "proxy",
    "www-data",
    "backup",
    "list",
    "irc",
    "nobody",
    "systemd-network",
    "systemd-resolve",
    "messagebus",
    "sshd",
    "nginx",
    "postgres",
    "mysql",
    "mariadb",
    "redis",
    "docker",
    "sudo",
    "wheel",
    "admin",
    "vpanel",
    "supardi",
];

const PROTECTED_PATHS: &[&str] = &[
    "/",
    "/bin",
    "/boot",
    "/dev",
    "/etc",
    "/lib",
    "/lib64",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/sys",
    "/usr",
];

/// Matches `FtpAccount` in `web/src/lib/api/types.ts` (plus optional backend fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpAccountRecord {
    pub id: String,
    pub username: String,
    pub protocol: String,
    pub root_directory: String,
    pub access: String,
    pub port: u16,
    pub quota_gb: u32,
    pub status: String,
    pub last_connected: String,
    #[serde(default)]
    pub os_provisioned: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSftpAccountRequest {
    pub username: String,
    pub protocol: String,
    pub root_directory: String,
    pub access: String,
    pub quota_gb: u32,
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSftpAccountResponse {
    pub ok: bool,
    pub account: SftpAccountRecord,
    pub generated_password: Option<String>,
    pub sshd_config_written: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpAccountActionResponse {
    pub ok: bool,
    pub account: Option<SftpAccountRecord>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub enum SftpError {
    BadRequest(String),
    Forbidden(String),
    NotFound(String),
    Internal(String),
}

#[derive(Debug, Clone)]
pub struct SftpAccountManager {
    store_path: PathBuf,
    sshd_dropin_path: PathBuf,
    provision_os: bool,
}

impl SftpAccountManager {
    pub fn new(base_dir: &Path) -> Self {
        let _ = fs::create_dir_all(base_dir);
        Self {
            store_path: base_dir.join("sftp-accounts.json"),
            sshd_dropin_path: PathBuf::from(SSHD_DROPIN_PATH),
            provision_os: is_running_as_root(),
        }
    }

    #[cfg(test)]
    pub fn new_for_test(base_dir: &Path, sshd_dropin_path: PathBuf) -> Self {
        let _ = fs::create_dir_all(base_dir);
        Self {
            store_path: base_dir.join("sftp-accounts.json"),
            sshd_dropin_path,
            provision_os: false,
        }
    }

    pub fn list(&self) -> Vec<SftpAccountRecord> {
        let Ok(raw) = fs::read_to_string(&self.store_path) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<SftpAccountRecord>>(&raw).unwrap_or_default()
    }

    pub fn create(
        &self,
        req: CreateSftpAccountRequest,
    ) -> Result<CreateSftpAccountResponse, SftpError> {
        let username = validate_sftp_username(&req.username)?;
        let root_directory = validate_chroot_directory(&req.root_directory)?;

        let protocol = match req.protocol.trim() {
            "sftp-chroot" => "sftp-chroot".to_string(),
            "ftps-tls" => "ftps-tls".to_string(),
            _ => {
                return Err(SftpError::BadRequest(
                    "Protocol must be 'sftp-chroot' or 'ftps-tls' (plain FTP is blocked)"
                        .to_string(),
                ))
            }
        };

        let access = match req.access.trim() {
            "read-write" => "read-write".to_string(),
            "read-only" => "read-only".to_string(),
            _ => {
                return Err(SftpError::BadRequest(
                    "Access must be 'read-write' or 'read-only'".to_string(),
                ))
            }
        };

        let quota_gb = req.quota_gb.clamp(1, 5000);
        let port = if protocol == "sftp-chroot" { 22 } else { 21 };

        let mut accounts = self.list();
        if accounts.iter().any(|a| a.username == username) {
            return Err(SftpError::BadRequest(format!(
                "SFTP/FTPS account '{username}' already exists"
            )));
        }

        let (effective_password, generated_password) = match req.password.as_deref().map(str::trim) {
            Some(p) if !p.is_empty() => {
                if p.len() < 8 {
                    return Err(SftpError::BadRequest(
                        "Password must be at least 8 characters".to_string(),
                    ));
                }
                if p.contains('\n') || p.contains('\r') || p.contains('\0') {
                    return Err(SftpError::BadRequest(
                        "Password contains invalid control characters".to_string(),
                    ));
                }
                (p.to_string(), None)
            }
            _ => {
                let generated = generate_strong_password(20);
                (generated.clone(), Some(generated))
            }
        };

        // Ensure chroot target directory exists when running with privileges
        let mut os_provisioned = false;
        if self.provision_os {
            let _ = fs::create_dir_all(&root_directory);
            os_provisioned = provision_linux_sftp_user(
                &username,
                &root_directory,
                &effective_password,
            );
        }

        let record = SftpAccountRecord {
            id: format!("sftp-{}", Utc::now().timestamp_millis()),
            username: username.clone(),
            protocol: protocol.clone(),
            root_directory: root_directory.clone(),
            access: access.clone(),
            port,
            quota_gb,
            status: "active".to_string(),
            last_connected: "Never".to_string(),
            os_provisioned,
        };

        accounts.insert(0, record.clone());
        self.persist(&accounts)?;
        let sshd_config_written = self.sync_sshd_dropin(&accounts);

        let message = if os_provisioned && sshd_config_written {
            format!(
                "Provisioned Linux nologin user '{username}' chrooted to {root_directory} and synced OpenSSH internal-sftp config"
            )
        } else if sshd_config_written {
            format!(
                "Saved SFTP account '{username}' and synced OpenSSH chroot drop-in ({root_directory})"
            )
        } else {
            format!(
                "Saved SFTP/FTPS account '{username}' chrooted to {root_directory} (OS useradd skipped: non-root or useradd unavailable)"
            )
        };

        Ok(CreateSftpAccountResponse {
            ok: true,
            account: record,
            generated_password,
            sshd_config_written,
            message,
        })
    }

    pub fn toggle_status(&self, id: &str) -> Result<SftpAccountActionResponse, SftpError> {
        let mut accounts = self.list();
        let Some(acc) = accounts.iter_mut().find(|a| a.id == id) else {
            return Err(SftpError::NotFound(format!(
                "SFTP/FTPS account '{id}' not found"
            )));
        };

        if PROTECTED_USERNAMES.contains(&acc.username.as_str()) {
            return Err(SftpError::Forbidden(format!(
                "Self-Protection Guard: cannot modify protected system account '{}'",
                acc.username
            )));
        }

        let next_locked = acc.status == "active";
        acc.status = if next_locked {
            "locked".to_string()
        } else {
            "active".to_string()
        };
        let username = acc.username.clone();
        let updated = acc.clone();

        if self.provision_os && updated.os_provisioned {
            let flag = if next_locked { "-L" } else { "-U" };
            let _ = Command::new("usermod").args([flag, &username]).output();
        }

        self.persist(&accounts)?;
        let _ = self.sync_sshd_dropin(&accounts);

        Ok(SftpAccountActionResponse {
            ok: true,
            account: Some(updated),
            message: if next_locked {
                format!("Locked transfer account '{username}'")
            } else {
                format!("Unlocked transfer account '{username}'")
            },
        })
    }

    pub fn delete(&self, id: &str) -> Result<SftpAccountActionResponse, SftpError> {
        let mut accounts = self.list();
        let Some(pos) = accounts.iter().position(|a| a.id == id) else {
            return Err(SftpError::NotFound(format!(
                "SFTP/FTPS account '{id}' not found"
            )));
        };

        let removed = accounts[pos].clone();
        if PROTECTED_USERNAMES.contains(&removed.username.as_str()) {
            return Err(SftpError::Forbidden(format!(
                "Self-Protection Guard: cannot delete protected system account '{}'",
                removed.username
            )));
        }

        accounts.remove(pos);

        // Delete OS user WITHOUT `-r` so files inside the chroot directory remain 100% intact!
        if self.provision_os && removed.os_provisioned {
            let _ = Command::new("userdel").arg(&removed.username).output();
        }

        self.persist(&accounts)?;
        let _ = self.sync_sshd_dropin(&accounts);

        Ok(SftpAccountActionResponse {
            ok: true,
            account: Some(removed.clone()),
            message: format!(
                "Removed transfer account '{}' (files in {} kept intact)",
                removed.username, removed.root_directory
            ),
        })
    }

    fn persist(&self, accounts: &[SftpAccountRecord]) -> Result<(), SftpError> {
        if let Some(parent) = self.store_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| SftpError::Internal(format!("Failed to create dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(accounts)
            .map_err(|e| SftpError::Internal(format!("Failed to serialize sftp accounts: {e}")))?;
        fs::write(&self.store_path, json)
            .map_err(|e| SftpError::Internal(format!("Failed to write sftp-accounts.json: {e}")))?;
        #[cfg(unix)]
        {
            let _ = fs::set_permissions(&self.store_path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    fn sync_sshd_dropin(&self, accounts: &[SftpAccountRecord]) -> bool {
        let Some(parent) = self.sshd_dropin_path.parent() else {
            return false;
        };
        if !parent.exists() && fs::create_dir_all(parent).is_err() {
            return false;
        }
        let rendered = render_sshd_chroot_config(accounts);
        if fs::write(&self.sshd_dropin_path, rendered).is_err() {
            return false;
        }
        #[cfg(unix)]
        {
            let _ = fs::set_permissions(&self.sshd_dropin_path, fs::Permissions::from_mode(0o600));
        }

        if self.provision_os {
            // Validate & reload sshd only if sshd binary exists and config test passes
            if let Ok(test) = Command::new("sshd").arg("-t").output() {
                if test.status.success() {
                    let _ = Command::new("systemctl").args(["reload", "ssh"]).output();
                    let _ = Command::new("systemctl").args(["reload", "sshd"]).output();
                }
            }
        }
        true
    }
}

pub fn render_sshd_chroot_config(accounts: &[SftpAccountRecord]) -> String {
    let mut out = String::from(
        "# Managed by vPanel Core (SFTP Chroot Manager)\n# Plain FTP is disabled. Only active internal-sftp accounts are allowed below.\n",
    );
    for acc in accounts {
        if acc.protocol != "sftp-chroot" || acc.status != "active" {
            continue;
        }
        let force_cmd = if acc.access == "read-only" {
            "internal-sftp -R"
        } else {
            "internal-sftp"
        };
        out.push_str(&format!(
            "\nMatch User {}\n    ChrootDirectory {}\n    ForceCommand {}\n    AllowTcpForwarding no\n    X11Forwarding no\n    PermitTunnel no\n    PasswordAuthentication yes\n",
            acc.username, acc.root_directory, force_cmd
        ));
    }
    out
}

pub fn validate_sftp_username(raw: &str) -> Result<String, SftpError> {
    let u = raw.trim().to_lowercase();
    if u.len() < 2 || u.len() > 32 {
        return Err(SftpError::BadRequest(
            "Username must be between 2 and 32 characters".to_string(),
        ));
    }
    let mut chars = u.chars();
    let first = chars.next().unwrap_or(' ');
    if !first.is_ascii_lowercase() {
        return Err(SftpError::BadRequest(
            "Username must start with a lowercase letter (a-z)".to_string(),
        ));
    }
    if !u
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(SftpError::BadRequest(
            "Username may only contain lowercase letters, digits, '_' and '-'".to_string(),
        ));
    }
    if PROTECTED_USERNAMES.contains(&u.as_str()) {
        return Err(SftpError::Forbidden(format!(
            "Self-Protection Guard: system/admin username '{u}' cannot be used for SFTP chroot"
        )));
    }
    Ok(u)
}

pub fn validate_chroot_directory(raw: &str) -> Result<String, SftpError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed.starts_with('/')
        || trimmed.contains('\0')
        || trimmed.contains('\n')
        || trimmed.contains('\r')
    {
        return Err(SftpError::BadRequest(
            "Chroot directory must be a valid absolute Unix path".to_string(),
        ));
    }

    let mut normalized = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::RootDir => normalized.push("/"),
            Component::Normal(p) => normalized.push(p),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(SftpError::BadRequest(
                    "Chroot directory must not contain '..' path traversal".to_string(),
                ));
            }
            Component::Prefix(_) => {
                return Err(SftpError::BadRequest(
                    "Unsupported path prefix".to_string(),
                ));
            }
        }
    }

    let clean = normalized.to_string_lossy().to_string();
    let clean_no_slash = clean.trim_end_matches('/');
    let compare = if clean_no_slash.is_empty() {
        "/"
    } else {
        clean_no_slash
    };

    for protected in PROTECTED_PATHS {
        if compare == *protected
            || (*protected != "/" && compare.starts_with(&format!("{protected}/")))
        {
            return Err(SftpError::Forbidden(format!(
                "Self-Protection Guard: '{compare}' is a protected OS directory and cannot be used as an SFTP chroot root"
            )));
        }
    }

    Ok(compare.to_string())
}

fn generate_strong_password(len: usize) -> String {
    const ALPHABET: &[u8] =
        b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%_-";
    let mut rng = OsRng;
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..ALPHABET.len());
            ALPHABET[idx] as char
        })
        .collect()
}

fn is_running_as_root() -> bool {
    #[cfg(unix)]
    {
        // Read /proc/self/status Uid line without needing libc
        if let Ok(status) = fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("Uid:") {
                    if let Some(euid) = rest.split_whitespace().nth(1) {
                        return euid == "0";
                    }
                }
            }
        }
        false
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn provision_linux_sftp_user(username: &str, home_dir: &str, password: &str) -> bool {
    // Ensure dedicated group exists
    let _ = Command::new("groupadd").args(["-f", SFTP_GROUP]).output();

    let nologin = if Path::new("/usr/sbin/nologin").exists() {
        "/usr/sbin/nologin"
    } else {
        "/sbin/nologin"
    };

    // Create nologin user if not already present in /etc/passwd
    let exists = Command::new("id")
        .arg(username)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !exists {
        let Ok(out) = Command::new("useradd")
            .args(["-M", "-s", nologin, "-g", SFTP_GROUP, "-d", home_dir, username])
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
    }

    // Set password securely via chpasswd stdin (never exposed in process args)
    if let Ok(mut child) = Command::new("chpasswd")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "{username}:{password}");
        }
        let _ = child.wait();
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sftp_self_protection_guard_and_lifecycle() {
        let dir = std::env::temp_dir().join(format!("vpanel-sftp-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let dropin = dir.join("90-vpanel-sftp.conf");
        let mgr = SftpAccountManager::new_for_test(&dir, dropin.clone());

        // Self-Protection Guard blocks system usernames & OS directories
        let bad_user = mgr.create(CreateSftpAccountRequest {
            username: "root".to_string(),
            protocol: "sftp-chroot".to_string(),
            root_directory: "/srv/sites/app".to_string(),
            access: "read-write".to_string(),
            quota_gb: 5,
            password: None,
        });
        assert!(matches!(bad_user, Err(SftpError::Forbidden(_))));

        let bad_path = mgr.create(CreateSftpAccountRequest {
            username: "sftp_dev".to_string(),
            protocol: "sftp-chroot".to_string(),
            root_directory: "/etc/ssh".to_string(),
            access: "read-only".to_string(),
            quota_gb: 5,
            password: None,
        });
        assert!(matches!(bad_path, Err(SftpError::Forbidden(_))));

        // Valid creation generates password and writes OpenSSH read-only Match User block
        let created = mgr
            .create(CreateSftpAccountRequest {
                username: "sftp_client".to_string(),
                protocol: "sftp-chroot".to_string(),
                root_directory: "/srv/vpanel-sandbox/sites/demo.test".to_string(),
                access: "read-only".to_string(),
                quota_gb: 10,
                password: None,
            })
            .expect("valid SFTP account should succeed");
        assert!(created.ok);
        assert!(created.generated_password.as_ref().is_some_and(|p| p.len() == 20));
        assert!(created.sshd_config_written);
        let conf = fs::read_to_string(&dropin).unwrap();
        assert!(conf.contains("Match User sftp_client"));
        assert!(conf.contains("ForceCommand internal-sftp -R"));

        // Lock removes active Match User block
        let locked = mgr.toggle_status(&created.account.id).unwrap();
        assert_eq!(locked.account.unwrap().status, "locked");
        let conf_locked = fs::read_to_string(&dropin).unwrap();
        assert!(!conf_locked.contains("Match User sftp_client"));

        // Delete removes account cleanly
        let deleted = mgr.delete(&created.account.id).unwrap();
        assert!(deleted.ok);
        assert!(mgr.list().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
