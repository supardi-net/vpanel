use std::process::Stdio;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::types::{ApiMessage, CronJob};

const DISABLED_PREFIX: &str = "#vpanel-disabled: ";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CronRunResult {
    pub ok: bool,
    pub id: String,
    pub exit_code: i32,
    pub output: String,
    pub ran_at: String,
    pub duration_ms: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCronJobRequest {
    pub name: String,
    pub schedule: String,
    pub command: String,
}

pub fn validate_cron_schedule(schedule: &str) -> Result<String, &'static str> {
    let trimmed = schedule.trim();
    if matches!(
        trimmed,
        "@reboot" | "@yearly" | "@annually" | "@monthly" | "@weekly" | "@daily" | "@midnight" | "@hourly"
    ) {
        return Ok(trimmed.to_string());
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() != 5 {
        return Err("Cron schedule must have 5 fields (min hour dom mon dow) or an @preset");
    }
    for part in &parts {
        if !part
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '*' | '/' | '-' | ','))
        {
            return Err("Cron schedule contains invalid characters");
        }
    }
    Ok(parts.join(" "))
}

pub fn validate_cron_command(command: &str) -> Result<String, &'static str> {
    let trimmed = command.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return Err("Cron command must be between 1 and 512 characters");
    }
    if trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\0') {
        return Err("Cron command must be a single line");
    }
    Ok(trimmed.to_string())
}

pub async fn list_cron_jobs() -> Vec<CronJob> {
    let output = Command::new("crontab")
        .arg("-l")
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

    let user = std::env::var("USER").unwrap_or_else(|_| "root".to_string());
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_crontab(&stdout, &user)
}

pub fn parse_crontab(content: &str, user: &str) -> Vec<CronJob> {
    let mut jobs = Vec::new();
    let mut pending_name: Option<String> = None;

    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            pending_name = None;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# vpanel:") {
            pending_name = Some(rest.trim().to_string());
            continue;
        }
        let (enabled, effective) = if let Some(rest) = trimmed.strip_prefix(DISABLED_PREFIX) {
            (false, rest.trim())
        } else if trimmed.starts_with('#') {
            continue;
        } else {
            (true, trimmed)
        };
        // Skip env var assignments like MAILTO="" or PATH=...
        if let Some((lhs, _)) = effective.split_once('=') {
            if !lhs.contains(char::is_whitespace) {
                continue;
            }
        }

        let (schedule, command) = if effective.starts_with('@') {
            let mut parts = effective.splitn(2, char::is_whitespace);
            let Some(sched) = parts.next() else { continue };
            let Some(cmd) = parts.next() else { continue };
            (sched.to_string(), cmd.trim().to_string())
        } else {
            let parts: Vec<&str> = effective.splitn(6, char::is_whitespace).collect();
            if parts.len() < 6 {
                continue;
            }
            (parts[0..5].join(" "), parts[5].trim().to_string())
        };

        let name = pending_name
            .take()
            .unwrap_or_else(|| format!("Cron job #{}", idx + 1));

        jobs.push(CronJob {
            id: format!("cron-line-{}", idx + 1),
            name,
            human_schedule: describe_schedule(&schedule),
            schedule,
            command,
            user: user.to_string(),
            enabled,
            last_run: "-".to_string(),
            last_status: "never".to_string(),
            next_run: if enabled {
                "Scheduled".to_string()
            } else {
                "Paused".to_string()
            },
        });
    }

    jobs
}

pub async fn add_cron_job(req: CreateCronJobRequest) -> Result<ApiMessage, String> {
    let schedule = validate_cron_schedule(&req.schedule).map_err(|e| e.to_string())?;
    let command = validate_cron_command(&req.command).map_err(|e| e.to_string())?;
    let clean_name: String = req
        .name
        .trim()
        .chars()
        .filter(|c| *c != '\n' && *c != '\r')
        .take(80)
        .collect();

    let existing = Command::new("crontab")
        .arg("-l")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let mut updated = existing.trim_end().to_string();
    if !updated.is_empty() {
        updated.push('\n');
    }
    if !clean_name.is_empty() {
        updated.push_str(&format!("# vpanel: {clean_name}\n"));
    }
    updated.push_str(&format!("{schedule} {command}\n"));

    install_crontab(&updated).await?;
    Ok(ApiMessage {
        ok: true,
        message: format!("Cron job '{}' added", clean_name),
    })
}

pub async fn delete_cron_job(id: &str) -> Result<ApiMessage, String> {
    let line_num: usize = id
        .strip_prefix("cron-line-")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| "Invalid cron job ID".to_string())?;

    let existing = Command::new("crontab")
        .arg("-l")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("Failed to read crontab: {e}"))?;

    if !existing.status.success() {
        return Err("No active crontab found".to_string());
    }
    let content = String::from_utf8_lossy(&existing.stdout);
    let lines: Vec<&str> = content.lines().collect();
    if line_num == 0 || line_num > lines.len() {
        return Err("Cron job line not found".to_string());
    }

    let mut kept = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let one_based = idx + 1;
        // Also drop the immediately preceding `# vpanel:` tag if present
        if one_based + 1 == line_num && line.trim().starts_with("# vpanel:") {
            continue;
        }
        if one_based == line_num {
            continue;
        }
        kept.push(*line);
    }

    let mut updated = kept.join("\n");
    if !updated.is_empty() {
        updated.push('\n');
    }
    install_crontab(&updated).await?;
    Ok(ApiMessage {
        ok: true,
        message: format!("Removed cron job {id}"),
    })
}

pub async fn toggle_cron_job(id: &str) -> Result<ApiMessage, String> {
    let line_num: usize = id
        .strip_prefix("cron-line-")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| "Invalid cron job ID".to_string())?;

    let existing = Command::new("crontab")
        .arg("-l")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("Failed to read crontab: {e}"))?;

    if !existing.status.success() {
        return Err("No active crontab found".to_string());
    }
    let content = String::from_utf8_lossy(&existing.stdout);
    let mut lines: Vec<String> = content.lines().map(ToString::to_string).collect();
    if line_num == 0 || line_num > lines.len() {
        return Err("Cron job line not found".to_string());
    }

    let target = lines[line_num - 1].trim().to_string();
    let now_enabled = if let Some(rest) = target.strip_prefix(DISABLED_PREFIX) {
        lines[line_num - 1] = rest.trim().to_string();
        true
    } else {
        lines[line_num - 1] = format!("{DISABLED_PREFIX}{target}");
        false
    };

    let mut updated = lines.join("\n");
    if !updated.is_empty() {
        updated.push('\n');
    }
    install_crontab(&updated).await?;
    Ok(ApiMessage {
        ok: true,
        message: if now_enabled {
            format!("Enabled cron job {id}")
        } else {
            format!("Paused cron job {id}")
        },
    })
}

pub async fn run_cron_job_now(id: &str) -> Result<CronRunResult, String> {
    let jobs = list_cron_jobs().await;
    let job = jobs
        .into_iter()
        .find(|j| j.id == id)
        .ok_or_else(|| format!("Cron job '{id}' not found in crontab"))?;

    let started = Instant::now();
    let exec_future = Command::new("/bin/sh")
        .arg("-c")
        .arg(&job.command)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    let output = tokio::time::timeout(Duration::from_secs(15), exec_future)
        .await
        .map_err(|_| "Cron command timed out after 15 seconds".to_string())?
        .map_err(|e| format!("Failed executing cron command: {e}"))?;

    let duration_ms = started.elapsed().as_millis() as u64;
    let exit_code = output.status.code().unwrap_or(-1);
    let mut combined = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.trim().is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&stderr);
    }
    if combined.trim().is_empty() {
        combined = "(command completed with no output)".to_string();
    }
    let truncated: String = combined.chars().take(8192).collect();

    Ok(CronRunResult {
        ok: output.status.success(),
        id: id.to_string(),
        exit_code,
        output: truncated,
        ran_at: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        duration_ms,
    })
}

async fn install_crontab(content: &str) -> Result<(), String> {
    let mut child = Command::new("crontab")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn crontab: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write crontab stdin: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed waiting for crontab: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "crontab rejected the updated schedule".to_string()
        } else {
            stderr
        })
    }
}

fn describe_schedule(schedule: &str) -> String {
    match schedule {
        "* * * * *" => "Every minute".to_string(),
        "*/5 * * * *" => "Every 5 minutes".to_string(),
        "0 * * * *" | "@hourly" => "Every hour".to_string(),
        "0 0 * * *" | "@daily" | "@midnight" => "Daily at 00:00".to_string(),
        "0 3 * * *" => "Daily at 03:00".to_string(),
        "0 0 * * 0" | "@weekly" => "Weekly on Sunday".to_string(),
        "@reboot" => "On system boot".to_string(),
        other => format!("Cron ({other})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_parses_crontab() {
        assert!(validate_cron_schedule("0 3 * * *").is_ok());
        assert!(validate_cron_schedule("@daily").is_ok());
        assert!(validate_cron_schedule("* * *").is_err());
        assert!(validate_cron_command("echo ok\nrm -rf /").is_err());

        let sample = "\
PATH=/usr/local/bin:/usr/bin
# vpanel: Nightly Backup
0 3 * * * /usr/local/bin/restic backup /srv
";
        let parsed = parse_crontab(sample, "root");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "Nightly Backup");
        assert_eq!(parsed[0].schedule, "0 3 * * *");
        assert_eq!(parsed[0].human_schedule, "Daily at 03:00");
    }
}
