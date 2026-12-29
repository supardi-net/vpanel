//! Real Linux OS Package & Security CVE Update Inspector (`apt`).
//!
//! Strictly isolated from `.vpkg` plugins: inspects host OS upgradable packages
//! via `apt list --upgradable` and applies upgrades non-interactively with strict
//! package-name validation (zero `sh -c` shell interpolation).

use std::process::Stdio;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsPackageUpdateRecord {
    pub id: String,
    pub pkg: String,
    pub current_version: String,
    pub candidate_version: String,
    pub is_security_cve: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cve_id: Option<String>,
    pub size_kb: u64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApplyOsUpdatesRequest {
    #[serde(default)]
    pub security_only: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyOsUpdatesResponse {
    pub ok: bool,
    pub upgraded_count: usize,
    pub message: String,
}

pub fn parse_apt_upgradable(stdout: &str) -> Vec<OsPackageUpdateRecord> {
    let mut updates = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("Listing") || !trimmed.contains('/') {
            continue;
        }
        // Format: `openssl/bookworm-security 3.0.15-1~deb12u1 amd64 [upgradable from: 3.0.14-1~deb12u1]`
        let Some((pkg_suite, rest)) = trimmed.split_once(' ') else {
            continue;
        };
        let Some((pkg, suite)) = pkg_suite.split_once('/') else {
            continue;
        };
        if !is_valid_deb_pkg_name(pkg) {
            continue;
        }
        let mut rest_parts = rest.split_whitespace();
        let candidate = rest_parts.next().unwrap_or("").to_string();
        let current = rest
            .split("[upgradable from:")
            .nth(1)
            .map(|s| s.trim_end_matches(']').trim().to_string())
            .unwrap_or_else(|| "installed".to_string());

        let is_security = suite.to_ascii_lowercase().contains("security");

        updates.push(OsPackageUpdateRecord {
            id: format!("os-pkg-{pkg}"),
            pkg: pkg.to_string(),
            current_version: current,
            candidate_version: candidate,
            is_security_cve: is_security,
            cve_id: if is_security {
                Some("Debian/Ubuntu Security Advisory".to_string())
            } else {
                None
            },
            size_kb: 0,
        });
    }
    updates
}

fn is_valid_deb_pkg_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))
}

pub async fn list_os_updates() -> Vec<OsPackageUpdateRecord> {
    let output = Command::new("apt")
        .args(["list", "--upgradable"])
        .env("LC_ALL", "C")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    let Ok(out) = output else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_apt_upgradable(&stdout)
}

pub async fn apply_os_updates(security_only: bool) -> Result<ApplyOsUpdatesResponse, String> {
    let pending = list_os_updates().await;
    let targets: Vec<String> = pending
        .into_iter()
        .filter(|u| !security_only || u.is_security_cve)
        .map(|u| u.pkg)
        .filter(|p| is_valid_deb_pkg_name(p))
        .collect();

    if targets.is_empty() {
        return Ok(ApplyOsUpdatesResponse {
            ok: true,
            upgraded_count: 0,
            message: if security_only {
                "No pending OS security CVE updates.".to_string()
            } else {
                "All OS packages are already up to date.".to_string()
            },
        });
    }

    let mut args = vec![
        "-y".to_string(),
        "-o".to_string(),
        "Dpkg::Options::=--force-confdef".to_string(),
        "-o".to_string(),
        "Dpkg::Options::=--force-confold".to_string(),
        "install".to_string(),
        "--only-upgrade".to_string(),
    ];
    args.extend(targets.iter().cloned());

    let output = Command::new("apt-get")
        .args(&args)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed executing apt-get: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "apt-get returned non-zero status (requires root privileges)".to_string()
        } else {
            stderr.chars().take(300).collect()
        });
    }

    Ok(ApplyOsUpdatesResponse {
        ok: true,
        upgraded_count: targets.len(),
        message: format!(
            "Applied {} OS package update(s) without modifying any .vpkg plugins.",
            targets.len()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_apt_upgradable_and_identifies_security_updates() {
        let sample = "\
Listing...
openssl/bookworm-security 3.0.15-1~deb12u1 amd64 [upgradable from: 3.0.14-1~deb12u1]
curl/bookworm 7.88.1-10+deb12u8 amd64 [upgradable from: 7.88.1-10+deb12u7]
";
        let list = parse_apt_upgradable(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].pkg, "openssl");
        assert!(list[0].is_security_cve);
        assert_eq!(list[0].current_version, "3.0.14-1~deb12u1");
        assert_eq!(list[0].candidate_version, "3.0.15-1~deb12u1");
        assert_eq!(list[1].pkg, "curl");
        assert!(!list[1].is_security_cve);
    }
}
