use std::fs;
use std::path::Path;
use std::process::Command as StdCommand;

use serde::Serialize;
use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogSourceInfo {
    pub id: String,
    pub label: String,
    pub path: String,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLogResponse {
    pub ok: bool,
    pub source: String,
    pub path: String,
    pub total_lines: usize,
    pub lines: Vec<String>,
    pub sources: Vec<LogSourceInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub memory_mb: f64,
    pub status: String,
    pub cmd: String,
    pub protected: bool,
}

const LOG_CATALOG: &[(&str, &str, &[&str])] = &[
    (
        "nginx-error",
        "Nginx Error Log",
        &["/var/log/nginx/error.log", "/var/log/nginx/vpanel-error.log"],
    ),
    (
        "nginx-access",
        "Nginx Access Log",
        &["/var/log/nginx/access.log"],
    ),
    (
        "php-fpm",
        "PHP-FPM Log",
        &[
            "/var/log/php8.4-fpm.log",
            "/var/log/php8.3-fpm.log",
            "/var/log/php8.2-fpm.log",
            "/var/log/php-fpm.log",
        ],
    ),
    (
        "mail",
        "Mail Server (Postfix/Dovecot)",
        &["/var/log/mail.log", "/var/log/maillog", "/var/log/dovecot.log"],
    ),
    (
        "mariadb",
        "MariaDB / MySQL Log",
        &["/var/log/mysql/error.log", "/var/log/mariadb/mariadb.log"],
    ),
    (
        "postgres",
        "PostgreSQL Log",
        &[
            "/var/log/postgresql/postgresql-16-main.log",
            "/var/log/postgresql/postgresql-15-main.log",
            "/var/log/postgresql/postgresql-14-main.log",
        ],
    ),
    (
        "fail2ban",
        "Fail2Ban Intrusion Log",
        &["/var/log/fail2ban.log"],
    ),
    (
        "syslog",
        "System / Auth Log",
        &["/var/log/syslog", "/var/log/auth.log", "/var/log/messages"],
    ),
];

fn resolve_log_path(candidates: &[&str]) -> Option<String> {
    for &p in candidates {
        if Path::new(p).is_file() {
            return Some(p.to_string());
        }
    }
    None
}

pub fn list_log_sources() -> Vec<LogSourceInfo> {
    LOG_CATALOG
        .iter()
        .map(|(id, label, candidates)| {
            let found = resolve_log_path(candidates);
            LogSourceInfo {
                id: (*id).to_string(),
                label: (*label).to_string(),
                path: found
                    .clone()
                    .unwrap_or_else(|| candidates.first().copied().unwrap_or("").to_string()),
                available: found.is_some(),
            }
        })
        .collect()
}

pub fn read_system_logs(source_id: &str, max_lines: usize, query: Option<&str>) -> SystemLogResponse {
    let sources = list_log_sources();
    let limit = max_lines.clamp(10, 500);
    let clean_id = source_id.trim().to_ascii_lowercase();
    let chosen = LOG_CATALOG
        .iter()
        .find(|(id, _, _)| *id == clean_id)
        .unwrap_or(&LOG_CATALOG[0]);

    let resolved_path = resolve_log_path(chosen.2);
    let mut raw_lines: Vec<String> = Vec::new();
    let display_path: String;

    if let Some(ref path) = resolved_path {
        display_path = path.clone();
        if let Ok(bytes) = fs::read(path) {
            // Read only up to the last 256 KiB so huge logs never spike RAM
            let slice = if bytes.len() > 262_144 {
                &bytes[bytes.len() - 262_144..]
            } else {
                &bytes[..]
            };
            let text = String::from_utf8_lossy(slice);
            raw_lines = text.lines().map(String::from).collect();
        }
    } else {
        display_path = format!("journalctl ({})", chosen.0);
        if !cfg!(test) {
            let unit_hint = match chosen.0 {
                "nginx-error" | "nginx-access" => Some("nginx"),
                "php-fpm" => Some("php8.2-fpm"),
                "mail" => Some("postfix"),
                "mariadb" => Some("mariadb"),
                "postgres" => Some("postgresql"),
                "fail2ban" => Some("fail2ban"),
                _ => None,
            };
            let mut cmd = StdCommand::new("journalctl");
            cmd.args(["--no-pager", "-n", &limit.to_string()]);
            if let Some(u) = unit_hint {
                cmd.args(["-u", u]);
            }
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    raw_lines = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(String::from)
                        .collect();
                }
            }
        }
    }

    if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
        let needle = q.to_ascii_lowercase();
        raw_lines.retain(|line| line.to_ascii_lowercase().contains(&needle));
    }

    let total_lines = raw_lines.len();
    let lines = if raw_lines.len() > limit {
        raw_lines[raw_lines.len() - limit..].to_vec()
    } else {
        raw_lines
    };

    SystemLogResponse {
        ok: true,
        source: chosen.0.to_string(),
        path: display_path,
        total_lines,
        lines,
        sources,
    }
}

pub fn is_protected_process(pid: u32, name: &str) -> bool {
    let my_pid = std::process::id();
    if pid <= 1 || pid == my_pid {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "systemd" | "init" | "sshd" | "vpaneld" | "vpanel-agent" | "dockerd" | "containerd"
    )
}

pub fn list_top_processes(sort_by: &str, limit: usize) -> Vec<ProcessEntry> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut procs: Vec<ProcessEntry> = sys
        .processes()
        .values()
        .map(|p| {
            let pid = p.pid().as_u32();
            let name = p.name().to_string_lossy().to_string();
            let cmd = p
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ");
            let memory_mb = ((p.memory() as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
            let cpu_pct = (p.cpu_usage() * 10.0).round() / 10.0;
            ProcessEntry {
                pid,
                protected: is_protected_process(pid, &name),
                name,
                cpu_pct,
                memory_mb,
                status: format!("{:?}", p.status()),
                cmd: cmd.chars().take(140).collect(),
            }
        })
        .collect();

    if sort_by.eq_ignore_ascii_case("mem") || sort_by.eq_ignore_ascii_case("memory") {
        procs.sort_by(|a, b| {
            b.memory_mb
                .partial_cmp(&a.memory_mb)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        procs.sort_by(|a, b| {
            b.cpu_pct
                .partial_cmp(&a.cpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.memory_mb
                        .partial_cmp(&a.memory_mb)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
    }
    procs.truncate(limit.clamp(5, 100));
    procs
}

pub fn signal_process(pid: u32, signal: &str) -> Result<String, (u16, String)> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let Some(proc) = sys.process(sysinfo::Pid::from_u32(pid)) else {
        return Err((404, format!("Process PID {pid} not found")));
    };
    let name = proc.name().to_string_lossy().to_string();
    if is_protected_process(pid, &name) {
        return Err((
            403,
            format!("Self-Protection Guard: cannot signal critical process '{name}' (PID {pid})"),
        ));
    }
    let sig_arg = match signal.trim().to_ascii_uppercase().as_str() {
        "TERM" | "SIGTERM" => "-TERM",
        "KILL" | "SIGKILL" => "-KILL",
        "HUP" | "SIGHUP" => "-HUP",
        _ => {
            return Err((
                400,
                "Unsupported signal (allowed: TERM, KILL, HUP)".to_string(),
            ));
        }
    };
    if cfg!(test) {
        return Ok(format!("Simulated {sig_arg} to PID {pid} ({name})"));
    }
    let out = StdCommand::new("kill")
        .args([sig_arg, &pid.to_string()])
        .output()
        .map_err(|e| (500, format!("Failed running kill: {e}")))?;
    if !out.status.success() {
        return Err((
            500,
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(format!("Sent {sig_arg} to process '{name}' (PID {pid})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_self_protection_and_log_catalog_work() {
        assert!(is_protected_process(1, "systemd"));
        assert!(is_protected_process(std::process::id(), "cargo"));
        assert!(is_protected_process(9999, "vpaneld"));
        assert!(is_protected_process(9999, "sshd"));
        assert!(!is_protected_process(9999, "php-fpm8.2"));

        let err = signal_process(std::process::id(), "TERM").unwrap_err();
        assert_eq!(err.0, 403);

        let sources = list_log_sources();
        assert!(sources.iter().any(|s| s.id == "nginx-error"));
        let procs = list_top_processes("mem", 10);
        assert!(!procs.is_empty());
    }
}
