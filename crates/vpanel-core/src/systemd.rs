use std::process::Stdio;
use tokio::process::Command;

use crate::types::{ServiceActionResponse, SystemService};

pub fn validate_unit_name(unit: &str) -> Result<String, &'static str> {
    let trimmed = unit.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err("Invalid unit name length");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '@' | '_' | '.' | '-'))
    {
        return Err("Unit name contains disallowed characters");
    }
    if trimmed.starts_with('-') {
        return Err("Unit name cannot start with '-'");
    }
    Ok(trimmed.to_string())
}

pub async fn list_services(limit: usize) -> Vec<SystemService> {
    let output = Command::new("systemctl")
        .args([
            "list-units",
            "--type=service",
            "--all",
            "--no-pager",
            "--no-legend",
            "--plain",
        ])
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
    let mut services = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(unit) = parts.next() else { continue };
        let Some(_load) = parts.next() else { continue };
        let Some(active) = parts.next() else { continue };
        let Some(sub) = parts.next() else { continue };
        let description: String = parts.collect::<Vec<_>>().join(" ");

        let status = match active {
            "active" => "active",
            "failed" => "failed",
            _ => "inactive",
        };

        let managed_by_plugin = infer_plugin_owner(unit);
        services.push(SystemService {
            name: unit.to_string(),
            description: if description.is_empty() {
                unit.to_string()
            } else {
                description
            },
            status: status.to_string(),
            enabled_at_boot: status == "active",
            memory_mb: 0.0,
            cpu_percent: 0.0,
            pid: None,
            uptime: sub.to_string(),
            managed_by_plugin,
            logs: Vec::new(),
        });

        if services.len() >= limit {
            break;
        }
    }

    // Prioritize active/failed services first
    services.sort_by_key(|s| match s.status.as_str() {
        "failed" => 0,
        "active" => 1,
        _ => 2,
    });

    services
}

pub async fn service_logs(unit: &str, lines: usize) -> Result<Vec<String>, String> {
    let valid_unit = validate_unit_name(unit).map_err(|e| e.to_string())?;
    let clamped = lines.clamp(10, 300).to_string();

    let output = Command::new("journalctl")
        .args([
            "-u",
            &valid_unit,
            "-n",
            &clamped,
            "--no-pager",
            "--output=short-iso",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to invoke journalctl: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let entries: Vec<String> = stdout
        .lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    if entries.is_empty() && !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !stderr.is_empty() {
            return Ok(vec![format!("[journalctl] {stderr}")]);
        }
    }
    Ok(entries)
}

pub async fn service_action(unit: &str, action: &str) -> Result<ServiceActionResponse, String> {
    let valid_unit = validate_unit_name(unit).map_err(|e| e.to_string())?;
    let valid_action = match action {
        "start" | "stop" | "restart" | "reload" => action,
        _ => return Err("Unsupported action. Allowed: start, stop, restart, reload".to_string()),
    };

    let output = Command::new("systemctl")
        .args([valid_action, &valid_unit])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to execute systemctl: {e}"))?;

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let ok = output.status.success();
    let message = if ok {
        format!("systemctl {valid_action} {valid_unit} succeeded")
    } else if stderr.is_empty() {
        format!("systemctl {valid_action} {valid_unit} failed (requires root/polkit privilege)")
    } else {
        stderr
    };

    Ok(ServiceActionResponse {
        unit: valid_unit,
        action: valid_action.to_string(),
        ok,
        message,
    })
}

fn infer_plugin_owner(unit: &str) -> Option<String> {
    let lower = unit.to_ascii_lowercase();
    if lower.starts_with("nginx") {
        Some("nginx-proxy".to_string())
    } else if lower.starts_with("postfix") || lower.starts_with("dovecot") || lower.starts_with("rspamd") {
        Some("mail-suite".to_string())
    } else if lower.starts_with("postgresql") {
        Some("postgresql".to_string())
    } else if lower.starts_with("mariadb") || lower.starts_with("mysql") {
        Some("mariadb".to_string())
    } else if lower.starts_with("docker") || lower.starts_with("containerd") {
        Some("docker-engine".to_string())
    } else if lower.starts_with("redis") || lower.starts_with("valkey") {
        Some("redis-cache".to_string())
    } else if lower.starts_with("fail2ban") {
        Some("fail2ban-shield".to_string())
    } else if lower.starts_with("pdns") {
        Some("powerdns".to_string())
    } else if lower.starts_with("php") {
        Some("php-wp-toolkit".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_name_validation_rejects_injection() {
        assert!(validate_unit_name("nginx.service").is_ok());
        assert!(validate_unit_name("php8.3-fpm@site.service").is_ok());
        assert!(validate_unit_name("nginx; rm -rf /").is_err());
        assert!(validate_unit_name("--help").is_err());
        assert!(validate_unit_name("../etc/passwd").is_err());
    }
}
