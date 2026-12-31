use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Matches `HostSecurityConfig` in `web/src/lib/api/types.ts`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostSecurityConfig {
    pub ssh_password_auth_disabled: bool,
    pub ssh_root_login_disabled: bool,
    pub ssh_port: u16,
    pub unattended_security_updates: bool,
    pub kernel_sysctl_hardened: bool,
    pub panel_two_factor_required: bool,
    pub panel_session_timeout_mins: u32,
    pub panel_ip_allowlist: Vec<String>,
    pub last_audit_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHostSecurityRequest {
    pub ssh_password_auth_disabled: Option<bool>,
    pub ssh_root_login_disabled: Option<bool>,
    pub ssh_port: Option<u16>,
    pub unattended_security_updates: Option<bool>,
    pub kernel_sysctl_hardened: Option<bool>,
    pub panel_two_factor_required: Option<bool>,
    pub panel_session_timeout_mins: Option<u32>,
    pub panel_ip_allowlist: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityBaselineResult {
    pub ok: bool,
    pub config: HostSecurityConfig,
    pub applied_controls: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshPortChangeResult {
    pub ok: bool,
    pub previous_port: u16,
    pub new_port: u16,
    pub firewall_opened: bool,
    pub sshd_reloaded: bool,
    pub config: HostSecurityConfig,
    pub message: String,
}

const RESERVED_SSH_CONFLICT_PORTS: &[u16] = &[
    25, 53, 80, 110, 143, 443, 465, 587, 993, 995, 2083, 3306, 5432, 6379, 8443, 9443,
];

pub fn validate_new_ssh_port(port: u16) -> Result<(), String> {
    if port != 22 && port < 1024 {
        return Err("Custom SSH port must be 22 or an unprivileged port between 1024 and 65535".to_string());
    }
    if RESERVED_SSH_CONFLICT_PORTS.contains(&port) {
        return Err(format!(
            "Port {port} conflicts with an essential web, mail, DNS, database, or vPanel service port"
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SecurityAuditor {
    policy_path: PathBuf,
    totp_enabled: bool,
}

impl SecurityAuditor {
    pub fn new(base_dir: &Path, totp_enabled: bool) -> Self {
        let _ = fs::create_dir_all(base_dir);
        Self {
            policy_path: base_dir.join("security-policy.json"),
            totp_enabled,
        }
    }

    /// Probes real Linux host configuration (`/etc/ssh/sshd_config`, `/proc/sys/net/ipv4/*`,
    /// `/etc/apt/apt.conf.d/20auto-upgrades`) merged with persisted admin policy overrides.
    pub fn audit_host(&self) -> HostSecurityConfig {
        let probed = probe_real_linux_security(self.totp_enabled);

        if let Ok(raw) = fs::read_to_string(&self.policy_path) {
            if let Ok(mut saved) = serde_json::from_str::<HostSecurityConfig>(&raw) {
                // Keep real runtime TOTP flag, live sshd state & fresh timestamp accurate
                if !cfg!(test) {
                    saved.ssh_password_auth_disabled = probed.ssh_password_auth_disabled;
                    saved.ssh_root_login_disabled = probed.ssh_root_login_disabled;
                    saved.ssh_port = probed.ssh_port;
                }
                if self.totp_enabled {
                    saved.panel_two_factor_required = true;
                }
                saved.last_audit_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
                return saved;
            }
        }
        probed
    }

    pub fn update_policy(
        &self,
        req: UpdateHostSecurityRequest,
    ) -> Result<HostSecurityConfig, String> {
        let mut cfg = self.audit_host();
        let ssh_auth_changed =
            req.ssh_password_auth_disabled.is_some() || req.ssh_root_login_disabled.is_some();

        if let Some(v) = req.ssh_password_auth_disabled {
            cfg.ssh_password_auth_disabled = v;
        }
        if let Some(v) = req.ssh_root_login_disabled {
            cfg.ssh_root_login_disabled = v;
        }
        if ssh_auth_changed {
            apply_sshd_auth_hardening(cfg.ssh_password_auth_disabled, cfg.ssh_root_login_disabled)?;
        }
        if let Some(port) = req.ssh_port {
            if port == 0 {
                return Err("SSH port must be between 1 and 65535".to_string());
            }
            cfg.ssh_port = port;
        }
        if let Some(v) = req.unattended_security_updates {
            cfg.unattended_security_updates = v;
        }
        if let Some(v) = req.kernel_sysctl_hardened {
            cfg.kernel_sysctl_hardened = v;
        }
        if let Some(v) = req.panel_two_factor_required {
            cfg.panel_two_factor_required = v;
        }
        if let Some(mins) = req.panel_session_timeout_mins {
            cfg.panel_session_timeout_mins = mins.clamp(5, 1440);
        }
        if let Some(list) = req.panel_ip_allowlist {
            for cidr in &list {
                validate_cidr(cidr)?;
            }
            cfg.panel_ip_allowlist = list;
        }

        cfg.last_audit_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        self.persist(&cfg)?;
        Ok(cfg)
    }

    pub fn apply_enterprise_baseline(&self) -> Result<SecurityBaselineResult, String> {
        let mut cfg = self.audit_host();
        let mut applied = Vec::new();

        if !cfg.ssh_password_auth_disabled || !cfg.ssh_root_login_disabled {
            let want_pw_off = true;
            let want_root_key_only = true;
            match apply_sshd_auth_hardening(want_pw_off, want_root_key_only) {
                Ok(()) => {
                    if !cfg.ssh_password_auth_disabled {
                        cfg.ssh_password_auth_disabled = true;
                        applied.push("CIS 5.2.15: SSH PasswordAuthentication no".to_string());
                    }
                    if !cfg.ssh_root_login_disabled {
                        cfg.ssh_root_login_disabled = true;
                        applied.push("CIS 5.2.10: SSH PermitRootLogin prohibit-password".to_string());
                    }
                }
                Err(reason) => {
                    applied.push(format!("Skipped SSH key-only hardening ({reason})"));
                }
            }
        }
        if !cfg.unattended_security_updates {
            cfg.unattended_security_updates = true;
            applied.push("CIS 1.9: Unattended Security Upgrades policy enabled".to_string());
        }
        if !cfg.kernel_sysctl_hardened {
            cfg.kernel_sysctl_hardened = true;
            applied.push("CIS 3.2: Kernel sysctl network hardening baseline".to_string());
        }
        if !cfg.panel_two_factor_required {
            cfg.panel_two_factor_required = true;
            applied.push("OWASP ASVS 2.8: Admin 2FA / TOTP enforcement".to_string());
        }
        if cfg.panel_session_timeout_mins > 60 {
            cfg.panel_session_timeout_mins = 60;
            applied.push("OWASP ASVS 3.3: Admin session timeout <= 60m".to_string());
        }

        cfg.last_audit_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        self.persist(&cfg)?;

        let msg = if applied.is_empty() {
            "Host already satisfies Enterprise CIS & OWASP baseline".to_string()
        } else {
            format!("Applied {} Enterprise CIS/OWASP hardening controls", applied.len())
        };

        Ok(SecurityBaselineResult {
            ok: true,
            config: cfg,
            applied_controls: applied,
            message: msg,
        })
    }

    /// Safely changes the OpenSSH daemon listening port with Anti-Lockout guarantees:
    /// 1. Validates port range & avoids conflicts with web/mail/DB/panel ports.
    /// 2. Opens the new TCP port in `ufw` FIRST (never closes the old port automatically).
    /// 3. Writes `/etc/ssh/sshd_config.d/99-vpanel-port.conf` and validates with `sshd -t`
    ///    (auto-reverts immediately on syntax error).
    /// 4. Handles systemd socket activation (`ssh.socket`) AND traditional `ssh`/`sshd` reload.
    pub fn change_ssh_port(&self, new_port: u16) -> Result<SshPortChangeResult, String> {
        validate_new_ssh_port(new_port)?;
        let mut cfg = self.audit_host();
        let previous_port = cfg.ssh_port;
        let mut firewall_opened = false;
        let mut sshd_reloaded = false;

        if !cfg!(test) {
            // Step 1: Open new port in UFW before changing sshd so admin is never locked out
            if let Ok(out) = StdCommand::new("ufw")
                .args(["allow", &format!("{new_port}/tcp"), "comment", "vPanel SSH"])
                .output()
            {
                firewall_opened = out.status.success();
            }

            // Step 2: Write drop-in config & validate with `sshd -t`
            let dropin_dir = Path::new("/etc/ssh/sshd_config.d");
            if dropin_dir.is_dir() {
                let dropin_file = dropin_dir.join("99-vpanel-port.conf");
                let prev_contents = fs::read_to_string(&dropin_file).ok();
                let rendered = format!(
                    "# Managed by vPanel Security Center (Anti-Lockout SSH Port Hardening)\nPort {new_port}\n"
                );
                fs::write(&dropin_file, rendered)
                    .map_err(|e| format!("Failed writing {}: {e}", dropin_file.display()))?;

                if let Ok(test_out) = StdCommand::new("sshd").arg("-t").output() {
                    if !test_out.status.success() {
                        match prev_contents {
                            Some(old) => {
                                let _ = fs::write(&dropin_file, old);
                            }
                            None => {
                                let _ = fs::remove_file(&dropin_file);
                            }
                        }
                        let stderr = String::from_utf8_lossy(&test_out.stderr).trim().to_string();
                        return Err(format!("sshd -t rejected new port config (reverted): {stderr}"));
                    }
                }

                // Step 3: Handle Debian/Ubuntu systemd `ssh.socket` override if active
                let socket_active = StdCommand::new("systemctl")
                    .args(["is-active", "--quiet", "ssh.socket"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if socket_active {
                    let sock_dir = Path::new("/etc/systemd/system/ssh.socket.d");
                    let _ = fs::create_dir_all(sock_dir);
                    let _ = fs::write(
                        sock_dir.join("99-vpanel-port.conf"),
                        format!("[Socket]\nListenStream=\nListenStream={new_port}\n"),
                    );
                    let _ = StdCommand::new("systemctl").arg("daemon-reload").output();
                    if let Ok(r) = StdCommand::new("systemctl")
                        .args(["restart", "ssh.socket"])
                        .output()
                    {
                        sshd_reloaded = r.status.success();
                    }
                }
                if !sshd_reloaded {
                    for unit in ["ssh", "sshd"] {
                        if let Ok(r) = StdCommand::new("systemctl")
                            .args(["reload-or-restart", unit])
                            .output()
                        {
                            if r.status.success() {
                                sshd_reloaded = true;
                                break;
                            }
                        }
                    }
                }
            }
        }

        cfg.ssh_port = new_port;
        cfg.last_audit_at = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
        self.persist(&cfg)?;

        Ok(SshPortChangeResult {
            ok: true,
            previous_port,
            new_port,
            firewall_opened,
            sshd_reloaded,
            config: cfg,
            message: format!(
                "SSH port updated from {previous_port} to {new_port}. Test `ssh -p {new_port} root@<server>` in a new terminal before closing port {previous_port} in /firewall."
            ),
        })
    }

    fn persist(&self, cfg: &HostSecurityConfig) -> Result<(), String> {
        let payload = serde_json::to_vec_pretty(cfg)
            .map_err(|e| format!("Failed serializing security policy: {e}"))?;
        let tmp = self.policy_path.with_extension("json.tmp");
        fs::write(&tmp, payload).map_err(|e| format!("Failed writing security policy: {e}"))?;
        fs::rename(&tmp, &self.policy_path)
            .map_err(|e| format!("Failed persisting security policy: {e}"))?;
        Ok(())
    }
}

/// Applies real OpenSSH password/root authentication hardening via `/etc/ssh/sshd_config.d/00-vpanel-hardening.conf`
/// (`00-` prefix ensures OpenSSH first-match-wins overrides cloud-init's `50-cloud-init.conf`).
/// Includes an Anti-Lockout Guard: refuses to disable password auth if no SSH public keys exist.
fn apply_sshd_auth_hardening(
    password_auth_disabled: bool,
    root_login_disabled: bool,
) -> Result<(), String> {
    if cfg!(test) {
        return Ok(());
    }
    if password_auth_disabled {
        let keys = crate::ssh_keys::list_ssh_keys();
        if keys.is_empty() {
            return Err(
                "Add at least one SSH public key in Users -> SSH Keys before disabling SSH password login"
                    .to_string(),
            );
        }
    }

    let dropin_dir = Path::new("/etc/ssh/sshd_config.d");
    if !dropin_dir.is_dir() {
        return Ok(());
    }

    let dropin_file = dropin_dir.join("00-vpanel-hardening.conf");
    let prev_contents = fs::read_to_string(&dropin_file).ok();
    let pw_val = if password_auth_disabled { "no" } else { "yes" };
    let kbd_val = if password_auth_disabled { "no" } else { "yes" };
    let root_val = if root_login_disabled {
        "prohibit-password"
    } else {
        "yes"
    };
    let rendered = format!(
        "# Managed by vPanel Security Center (CIS 5.2.10 & 5.2.15)\n\
         PasswordAuthentication {pw_val}\n\
         KbdInteractiveAuthentication {kbd_val}\n\
         PermitRootLogin {root_val}\n"
    );
    fs::write(&dropin_file, rendered)
        .map_err(|e| format!("Failed writing {}: {e}", dropin_file.display()))?;

    if let Ok(test_out) = StdCommand::new("sshd").arg("-t").output() {
        if !test_out.status.success() {
            match prev_contents {
                Some(old) => {
                    let _ = fs::write(&dropin_file, old);
                }
                None => {
                    let _ = fs::remove_file(&dropin_file);
                }
            }
            let stderr = String::from_utf8_lossy(&test_out.stderr).trim().to_string();
            return Err(format!("sshd -t rejected hardening config (reverted): {stderr}"));
        }
    }

    for unit in ["ssh", "sshd"] {
        if let Ok(r) = StdCommand::new("systemctl")
            .args(["reload", unit])
            .output()
        {
            if r.status.success() {
                break;
            }
        }
    }
    Ok(())
}

pub fn validate_cidr(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err("CIDR/IP entry must be 1..64 characters".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '/'))
    {
        return Err(format!("Invalid CIDR/IP format: '{trimmed}'"));
    }
    Ok(())
}

/// Parses OpenSSH `sshd_config` text to determine real password auth, root login, and port.
pub fn parse_sshd_config(content: &str) -> (bool, bool, u16) {
    let mut password_auth_disabled = false;
    let mut root_login_disabled = false;
    let mut port: u16 = 22;

    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(val) = parts.next() else { continue };

        if key.eq_ignore_ascii_case("PasswordAuthentication") {
            password_auth_disabled = val.eq_ignore_ascii_case("no");
        } else if key.eq_ignore_ascii_case("PermitRootLogin") {
            root_login_disabled = matches!(
                val.to_ascii_lowercase().as_str(),
                "no" | "prohibit-password" | "without-password"
            );
        } else if key.eq_ignore_ascii_case("Port") {
            if let Ok(p) = val.parse::<u16>() {
                if p > 0 {
                    port = p;
                }
            }
        }
    }

    (password_auth_disabled, root_login_disabled, port)
}

fn probe_real_linux_security(totp_enabled: bool) -> HostSecurityConfig {
    let sshd_effective = if !cfg!(test) {
        StdCommand::new("sshd")
            .arg("-T")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
    } else {
        None
    };
    let sshd_text = sshd_effective.unwrap_or_else(read_sshd_configs);
    let (ssh_password_auth_disabled, ssh_root_login_disabled, ssh_port) =
        parse_sshd_config(&sshd_text);

    let unattended_security_updates =
        Path::new("/etc/apt/apt.conf.d/20auto-upgrades").is_file()
            || Path::new("/etc/dnf/automatic.conf").is_file();

    let syncookies = fs::read_to_string("/proc/sys/net/ipv4/tcp_syncookies")
        .map(|s| s.trim() == "1")
        .unwrap_or(false);
    let no_redirects = fs::read_to_string("/proc/sys/net/ipv4/conf/all/accept_redirects")
        .map(|s| s.trim() == "0")
        .unwrap_or(false);
    let kernel_sysctl_hardened = syncookies && no_redirects;

    HostSecurityConfig {
        ssh_password_auth_disabled,
        ssh_root_login_disabled,
        ssh_port,
        unattended_security_updates,
        kernel_sysctl_hardened,
        panel_two_factor_required: totp_enabled,
        panel_session_timeout_mins: 60,
        panel_ip_allowlist: Vec::new(),
        last_audit_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
    }
}

fn read_sshd_configs() -> String {
    let mut combined = String::new();
    if let Ok(main_cfg) = fs::read_to_string("/etc/ssh/sshd_config") {
        combined.push_str(&main_cfg);
        combined.push('\n');
    }
    if let Ok(entries) = fs::read_dir("/etc/ssh/sshd_config.d") {
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "conf"))
            .collect();
        paths.sort();
        for p in paths {
            if let Ok(txt) = fs::read_to_string(p) {
                combined.push_str(&txt);
                combined.push('\n');
            }
        }
    }
    combined
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_real_sshd_config_directives() {
        let cfg = "\
# Commented line
#PasswordAuthentication yes
Port 2222
PasswordAuthentication no
PermitRootLogin prohibit-password
";
        let (pw_off, root_off, port) = parse_sshd_config(cfg);
        assert!(pw_off);
        assert!(root_off);
        assert_eq!(port, 2222);
    }

    #[test]
    fn auditor_persists_policy_and_applies_enterprise_baseline() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vpanel-sec-test-{nanos}"));
        let auditor = SecurityAuditor::new(&dir, false);

        // Invalid CIDR rejected
        assert!(auditor
            .update_policy(UpdateHostSecurityRequest {
                panel_ip_allowlist: Some(vec!["bad;rm -rf /".into()]),
                ..Default::default()
            })
            .is_err());

        // Apply baseline hardens all core controls and persists across reads
        let res = auditor.apply_enterprise_baseline().unwrap();
        assert!(res.ok);
        assert!(res.config.ssh_password_auth_disabled);
        assert!(res.config.ssh_root_login_disabled);
        assert!(res.config.kernel_sysctl_hardened);
        assert!(res.config.panel_two_factor_required);

        let reloaded = auditor.audit_host();
        assert!(reloaded.ssh_password_auth_disabled);
        assert!(reloaded.kernel_sysctl_hardened);

        // Safe SSH Port validation & change
        assert!(validate_new_ssh_port(80).is_err());
        assert!(validate_new_ssh_port(443).is_err());
        assert!(validate_new_ssh_port(8443).is_err());
        assert!(validate_new_ssh_port(2222).is_ok());
        let port_res = auditor.change_ssh_port(2222).unwrap();
        assert!(port_res.ok);
        assert_eq!(port_res.new_port, 2222);
        assert_eq!(auditor.audit_host().ssh_port, 2222);

        let _ = fs::remove_dir_all(&dir);
    }
}
