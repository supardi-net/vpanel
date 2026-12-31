use std::process::Stdio;
use serde::Deserialize;
use tokio::process::Command;

use crate::types::{ApiMessage, FirewallRule, FirewallStatusResponse};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFirewallRuleRequest {
    pub port: String,
    pub protocol: String,
    pub action: String,
    pub source: Option<String>,
    pub comment: Option<String>,
}

pub fn validate_firewall_request(req: &CreateFirewallRuleRequest) -> Result<(), &'static str> {
    let port = req.port.trim();
    if port.is_empty() || port.len() > 16 {
        return Err("Invalid port specification");
    }
    if !port.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '-') {
        return Err("Port must contain only digits or range separator (e.g. 443 or 8000:8100)");
    }
    let proto = req.protocol.trim().to_ascii_lowercase();
    if !matches!(proto.as_str(), "tcp" | "udp" | "any") {
        return Err("Protocol must be tcp, udp, or any");
    }
    let action = req.action.trim().to_ascii_lowercase();
    if !matches!(action.as_str(), "allow" | "deny") {
        return Err("Action must be allow or deny");
    }
    // Anti-Lockout Guard: never deny SSH (22) or vPanel Admin (8443)
    if action == "deny" && matches!(port, "22" | "8443") {
        return Err("Anti-Lockout Guard blocked denying SSH (22) or vPanel Admin (8443)");
    }
    if let Some(src) = &req.source {
        let s = src.trim();
        if !s.is_empty()
            && s != "Anywhere"
            && !s
                .chars()
                .all(|c| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '/'))
        {
            return Err("Invalid source CIDR/IP format");
        }
    }
    Ok(())
}

pub async fn get_firewall_status() -> FirewallStatusResponse {
    // 1. Try UFW first
    if let Ok(out) = Command::new("ufw")
        .args(["status", "numbered"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
    {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            return parse_ufw_status(&stdout);
        }
    }

    // 2. Try nftables fallback
    if let Ok(out) = Command::new("nft")
        .args(["list", "ruleset"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
    {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let active = stdout.contains("table ");
            return FirewallStatusResponse {
                backend: "nftables".to_string(),
                active,
                default_inbound: if stdout.contains("policy drop") {
                    "deny".to_string()
                } else {
                    "allow".to_string()
                },
                rules: Vec::new(),
            };
        }
    }

    FirewallStatusResponse {
        backend: "none (requires ufw or nftables with root privileges)".to_string(),
        active: false,
        default_inbound: "allow".to_string(),
        rules: Vec::new(),
    }
}

pub async fn add_firewall_rule(req: CreateFirewallRuleRequest) -> Result<ApiMessage, String> {
    validate_firewall_request(&req).map_err(|e| e.to_string())?;

    let port_spec = if req.protocol.eq_ignore_ascii_case("any") {
        req.port.trim().to_string()
    } else {
        format!("{}/{}", req.port.trim(), req.protocol.to_ascii_lowercase())
    };
    let action = req.action.to_ascii_lowercase();

    let mut args = vec![action.clone()];
    if let Some(src) = &req.source {
        let s = src.trim();
        if !s.is_empty() && !s.eq_ignore_ascii_case("anywhere") {
            args.push("from".to_string());
            args.push(s.to_string());
            args.push("to".to_string());
            args.push("any".to_string());
            args.push("port".to_string());
            args.push(req.port.trim().to_string());
        } else {
            args.push(port_spec.clone());
        }
    } else {
        args.push(port_spec.clone());
    }

    if let Some(comment) = &req.comment {
        let clean: String = comment
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
            .take(64)
            .collect();
        if !clean.is_empty() {
            args.push("comment".to_string());
            args.push(clean);
        }
    }

    let output = Command::new("ufw")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to invoke ufw: {e}"))?;

    if output.status.success() {
        Ok(ApiMessage {
            ok: true,
            message: format!("Applied UFW rule: {} {}", action, port_spec),
        })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "ufw returned non-zero status (requires root privilege)".to_string()
        } else {
            stderr
        })
    }
}

pub async fn delete_firewall_rule(rule_number: &str) -> Result<ApiMessage, String> {
    if !rule_number.chars().all(|c| c.is_ascii_digit()) || rule_number.is_empty() {
        return Err("Rule ID must be a numeric UFW rule index".to_string());
    }
    let output = Command::new("ufw")
        .args(["--force", "delete", rule_number])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to invoke ufw: {e}"))?;

    if output.status.success() {
        Ok(ApiMessage {
            ok: true,
            message: format!("Deleted UFW rule #{rule_number}"),
        })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "Failed to delete rule (requires root privilege)".to_string()
        } else {
            stderr
        })
    }
}

pub async fn toggle_firewall_global(enable: bool) -> Result<ApiMessage, String> {
    if enable {
        // Anti-Lockout Guard: always guarantee SSH (22), HTTPS (443), HTTP (80), & vPanel Admin (8443) stay open before enabling UFW
        for (port, comment) in [
            ("22/tcp", "vPanel Anti-Lockout SSH"),
            ("80/tcp", "vPanel Anti-Lockout HTTP"),
            ("443/tcp", "vPanel Anti-Lockout HTTPS"),
            ("8443/tcp", "vPanel Anti-Lockout Admin"),
        ] {
            let _ = Command::new("ufw")
                .args(["allow", port, "comment", comment])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        }
    }

    let action = if enable { "enable" } else { "disable" };
    let output = Command::new("ufw")
        .args(["--force", action])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to invoke ufw: {e}"))?;

    if output.status.success() {
        Ok(ApiMessage {
            ok: true,
            message: if enable {
                "UFW firewall enabled (SSH 22 & vPanel 8443 protected)".to_string()
            } else {
                "UFW firewall disabled".to_string()
            },
        })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("ufw {action} failed (requires NET_ADMIN / root privileges)")
        } else {
            stderr
        })
    }
}

pub fn parse_ufw_status(stdout: &str) -> FirewallStatusResponse {
    let active = stdout
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("Status: active"));
    let mut rules = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some((idx_part, rest)) = trimmed.split_once(']') else {
            continue;
        };
        let id = idx_part.trim_start_matches('[').trim().to_string();
        let rest = rest.trim();

        let (rule_part, comment) = match rest.split_once('#') {
            Some((r, c)) => (r.trim(), c.trim().to_string()),
            None => (rest, String::new()),
        };

        let tokens: Vec<&str> = rule_part.split_whitespace().collect();
        if tokens.len() < 3 {
            continue;
        }
        let port_proto = tokens[0];
        let (port, protocol) = match port_proto.split_once('/') {
            Some((p, pr)) => (p.to_string(), pr.to_ascii_lowercase()),
            None => (port_proto.to_string(), "any".to_string()),
        };
        // UFW IPv6 lines include "(v6)" right after the port/proto token:
        // e.g. "[ 6] 22/tcp (v6)                ALLOW IN    Anywhere (v6)             # SSH"
        let action_idx = if tokens.get(1).is_some_and(|t| *t == "(v6)") {
            2
        } else {
            1
        };
        let Some(action_tok) = tokens.get(action_idx) else {
            continue;
        };
        let action = if action_tok.eq_ignore_ascii_case("ALLOW") {
            "allow"
        } else {
            "deny"
        };
        let dir_idx = action_idx + 1;
        let (direction, source_idx) = match tokens.get(dir_idx) {
            Some(t) if t.eq_ignore_ascii_case("OUT") => ("out", dir_idx + 1),
            Some(t) if t.eq_ignore_ascii_case("IN") || t.eq_ignore_ascii_case("FWD") => {
                ("in", dir_idx + 1)
            }
            _ => ("in", dir_idx),
        };
        let source = tokens
            .get(source_idx..)
            .map(|s| s.join(" "))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Anywhere".to_string());

        rules.push(FirewallRule {
            id,
            port,
            protocol,
            direction: direction.to_string(),
            action: action.to_string(),
            source,
            comment,
            enabled: true,
            managed_by_plugin: None,
        });
    }

    FirewallStatusResponse {
        backend: "ufw".to_string(),
        active,
        default_inbound: "deny".to_string(),
        rules,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anti_lockout_guard_blocks_denying_ssh_and_panel_port() {
        let bad_ssh = CreateFirewallRuleRequest {
            port: "22".into(),
            protocol: "tcp".into(),
            action: "deny".into(),
            source: None,
            comment: None,
        };
        assert!(validate_firewall_request(&bad_ssh).is_err());

        let ok_https = CreateFirewallRuleRequest {
            port: "443".into(),
            protocol: "tcp".into(),
            action: "allow".into(),
            source: Some("Anywhere".into()),
            comment: Some("HTTPS".into()),
        };
        assert!(validate_firewall_request(&ok_https).is_ok());
    }

    #[test]
    fn parses_ufw_numbered_output() {
        let sample = "\
Status: active

     To                         Action      From
     --                         ------      ----
[ 1] 22/tcp                     ALLOW IN    Anywhere                   # SSH
[ 2] 443/tcp                    ALLOW IN    Anywhere                   # HTTPS
[ 3] 22/tcp (v6)                ALLOW IN    Anywhere (v6)              # SSH
";
        let parsed = parse_ufw_status(sample);
        assert!(parsed.active);
        assert_eq!(parsed.rules.len(), 3);
        assert_eq!(parsed.rules[0].port, "22");
        assert_eq!(parsed.rules[0].action, "allow");
        assert_eq!(parsed.rules[0].comment, "SSH");
        assert_eq!(parsed.rules[1].port, "443");
        assert_eq!(parsed.rules[2].port, "22");
        assert_eq!(parsed.rules[2].action, "allow");
        assert_eq!(parsed.rules[2].direction, "in");
        assert_eq!(parsed.rules[2].source, "Anywhere (v6)");
        assert_eq!(parsed.rules[2].comment, "SSH");
    }
}
