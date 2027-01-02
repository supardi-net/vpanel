use std::fs;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::time::Duration;

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use tar::Archive;
use tracing::{info, warn};
use vpanel_core::{constant_time_eq, ApiMessage};

const DEFAULT_GITHUB_REPO: &str = "supardi-net/vpanel";

#[derive(Clone)]
pub struct AgentUpdaterState {
    bearer_token: Option<String>,
}

impl AgentUpdaterState {
    pub fn new(bearer_token: Option<String>) -> Self {
        Self { bearer_token }
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<(), StatusCode> {
        let Some(expected) = self.bearer_token.as_deref() else {
            return Ok(());
        };
        let Some(auth) = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        else {
            return Err(StatusCode::UNAUTHORIZED);
        };
        let Some(provided) = auth.strip_prefix("Bearer ").map(str::trim) else {
            return Err(StatusCode::UNAUTHORIZED);
        };
        if constant_time_eq(provided.as_bytes(), expected.as_bytes()) {
            Ok(())
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    }
}

pub fn build_agent_updater_router(state: AgentUpdaterState) -> Router {
    Router::new()
        .route("/api/v1/agent/self-update", post(agent_self_update_handler))
        .with_state(state)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AgentSelfUpdateRequest {
    version: Option<String>,
}

fn detect_linux_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "amd64",
    }
}

fn parse_sha256sums(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*').trim_start_matches("./");
        if name == filename && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn validate_release_version(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("latest") {
        return Ok("latest".to_string());
    }
    let clean = trimmed.trim_start_matches('v');
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        return Err(format!("Invalid release version '{raw}' (expected 'latest' or 'vX.Y.Z')"));
    }
    Ok(format!("v{clean}"))
}

fn apply_agent_tarball_atomic(
    tarball_bytes: &[u8],
    expected_sha256: &str,
    bin_dir: &Path,
) -> Result<(String, usize), String> {
    let actual_sha = hex::encode(Sha256::digest(tarball_bytes));
    if !constant_time_eq(
        actual_sha.as_bytes(),
        expected_sha256.to_ascii_lowercase().as_bytes(),
    ) {
        return Err(format!(
            "SHA-256 checksum mismatch: expected {expected_sha256}, got {actual_sha}"
        ));
    }

    let tmp_dir = std::env::temp_dir().join(format!(
        "vpanel-agent-update-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed creating temp dir: {e}"))?;

    let decoder = GzDecoder::new(Cursor::new(tarball_bytes));
    let mut archive = Archive::new(decoder);
    let mut extracted_agent: Option<PathBuf> = None;
    let mut extracted_sidecars: Vec<(String, PathBuf)> = Vec::new();

    for entry_res in archive
        .entries()
        .map_err(|e| format!("Failed reading tarball entries: {e}"))?
    {
        let mut entry = entry_res.map_err(|e| format!("Corrupt tarball entry: {e}"))?;
        let Some(fname) = entry
            .path()
            .map_err(|e| format!("Invalid tarball entry path: {e}"))?
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
        else {
            continue;
        };
        if fname == "vpanel-agent" {
            let dest = tmp_dir.join("vpanel-agent");
            entry
                .unpack(&dest)
                .map_err(|e| format!("Failed extracting vpanel-agent: {e}"))?;
            let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o755));
            extracted_agent = Some(dest);
        } else if fname.starts_with("vpanel-plugin-")
            && fname
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            let dest = tmp_dir.join(&fname);
            entry
                .unpack(&dest)
                .map_err(|e| format!("Failed extracting {fname}: {e}"))?;
            let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o755));
            extracted_sidecars.push((fname, dest));
        }
    }

    let Some(agent_src) = extracted_agent else {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("Release tarball did not contain 'vpanel-agent' binary".to_string());
    };

    fs::create_dir_all(bin_dir).map_err(|e| format!("Failed creating {}: {e}", bin_dir.display()))?;
    let target_agent = bin_dir.join("vpanel-agent");
    let backup_agent = bin_dir.join("vpanel-agent.bak");
    if target_agent.is_file() {
        let _ = fs::copy(&target_agent, &backup_agent);
    }

    let staged_agent = bin_dir.join("vpanel-agent.new");
    fs::copy(&agent_src, &staged_agent)
        .map_err(|e| format!("Failed staging vpanel-agent: {e}"))?;
    let _ = fs::set_permissions(&staged_agent, fs::Permissions::from_mode(0o755));
    fs::rename(&staged_agent, &target_agent)
        .map_err(|e| format!("Failed atomic swap of vpanel-agent: {e}"))?;

    let mut swapped_sidecars = 0usize;
    for (fname, src) in extracted_sidecars {
        let staged = bin_dir.join(format!("{fname}.new"));
        let target = bin_dir.join(&fname);
        if fs::copy(&src, &staged).is_ok() {
            let _ = fs::set_permissions(&staged, fs::Permissions::from_mode(0o755));
            if fs::rename(&staged, &target).is_ok() {
                swapped_sidecars += 1;
            }
        }
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    Ok((actual_sha, swapped_sidecars))
}

fn schedule_detached_agent_restart() {
    if cfg!(test) {
        return;
    }
    let spawned = StdCommand::new("systemd-run")
        .args([
            "--no-block",
            "--collect",
            "--unit=vpanel-agent-self-restart",
            "/bin/sh",
            "-c",
            "sleep 1 && systemctl restart vpanel-agent.service",
        ])
        .spawn();
    if spawned.is_err() {
        let _ = StdCommand::new("/bin/sh")
            .args(["-c", "sleep 1 && systemctl restart vpanel-agent.service"])
            .spawn();
    }
}

async fn agent_self_update_handler(
    State(state): State<AgentUpdaterState>,
    headers: HeaderMap,
    body: Option<Json<AgentSelfUpdateRequest>>,
) -> Response {
    if let Err(code) = state.authorize(&headers) {
        return (
            code,
            Json(ApiMessage {
                ok: false,
                message: "Unauthorized".to_string(),
            }),
        )
            .into_response();
    }

    let requested_raw = body
        .and_then(|Json(b)| b.version)
        .unwrap_or_else(|| "latest".to_string());
    let target_tag = match validate_release_version(&requested_raw) {
        Ok(v) => v,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: msg,
                }),
            )
                .into_response();
        }
    };

    let repo = std::env::var("VPANEL_GITHUB_REPO")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_GITHUB_REPO.to_string());
    let arch = detect_linux_arch();
    let tarball = format!("vpanel-agent-linux-{arch}.tar.gz");
    let base_url = if target_tag == "latest" {
        format!("https://github.com/{repo}/releases/latest/download")
    } else {
        format!("https://github.com/{repo}/releases/download/{target_tag}")
    };

    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .user_agent(format!("vpanel-agent/{}", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Failed initializing HTTP client: {e}"),
                }),
            )
                .into_response();
        }
    };

    let sums_url = format!("{base_url}/SHA256SUMS.txt");
    let sums_text = match client.get(&sums_url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.text().await {
            Ok(t) => t,
            Err(e) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(ApiMessage {
                        ok: false,
                        message: format!("Failed reading SHA256SUMS.txt: {e}"),
                    }),
                )
                    .into_response();
            }
        },
        Ok(resp) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: format!("SHA256SUMS.txt download returned HTTP {}", resp.status()),
                }),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Could not reach {sums_url}: {e}"),
                }),
            )
                .into_response();
        }
    };

    let Some(expected_sha) = parse_sha256sums(&sums_text, &tarball) else {
        return (
            StatusCode::BAD_GATEWAY,
            Json(ApiMessage {
                ok: false,
                message: format!("Checksum entry for {tarball} not found in SHA256SUMS.txt"),
            }),
        )
            .into_response();
    };

    let tarball_url = format!("{base_url}/{tarball}");
    let tarball_bytes = match client.get(&tarball_url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(ApiMessage {
                        ok: false,
                        message: format!("Failed reading agent tarball stream: {e}"),
                    }),
                )
                    .into_response();
            }
        },
        Ok(resp) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Tarball download returned HTTP {}", resp.status()),
                }),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(ApiMessage {
                    ok: false,
                    message: format!("Could not download {tarball_url}: {e}"),
                }),
            )
                .into_response();
        }
    };

    let bin_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("/usr/local/bin"));

    match apply_agent_tarball_atomic(&tarball_bytes, &expected_sha, &bin_dir) {
        Ok((sha, sidecars)) => {
            info!(
                previous = env!("CARGO_PKG_VERSION"),
                target = %target_tag,
                sidecars,
                sha256 = %sha,
                "vpanel-agent verified atomic self-update applied; scheduling restart"
            );
            schedule_detached_agent_restart();
            Json(json!({
                "ok": true,
                "previousVersion": env!("CARGO_PKG_VERSION"),
                "targetVersion": target_tag,
                "sidecarsUpdated": sidecars,
                "sha256": sha,
                "message": format!("Verified SHA-256 & updated vpanel-agent + {sidecars} sidecars ({target_tag}); restarting service…")
            }))
            .into_response()
        }
        Err(err) => {
            warn!(error = %err, "vpanel-agent self-update rejected");
            (
                StatusCode::BAD_REQUEST,
                Json(ApiMessage {
                    ok: false,
                    message: err,
                }),
            )
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use tar::Builder;

    #[test]
    fn agent_tarball_atomic_swap_verifies_sha256_and_extracts_sidecars() {
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        {
            let mut tar = Builder::new(&mut gz);
            for (name, bytes) in [
                ("vpanel-agent", b"new-agent-binary".as_slice()),
                ("vpanel-plugin-docker", b"new-docker-sidecar".as_slice()),
                ("vpanel-plugin-nginx", b"new-nginx-sidecar".as_slice()),
            ] {
                let mut header = tar::Header::new_gnu();
                header.set_size(bytes.len() as u64);
                header.set_mode(0o755);
                header.set_cksum();
                tar.append_data(&mut header, name, bytes).unwrap();
            }
            tar.finish().unwrap();
        }
        let tarball = gz.finish().unwrap();
        let good_sha = hex::encode(Sha256::digest(&tarball));

        let dir = std::env::temp_dir().join("vpanel-agent-updater-unit-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("vpanel-agent"), b"old-agent-binary").unwrap();

        // Bad checksum must be rejected
        assert!(apply_agent_tarball_atomic(&tarball, &"0".repeat(64), &dir).is_err());

        // Valid checksum swaps agent + 2 sidecars and creates backup
        let (sha, sidecars) = apply_agent_tarball_atomic(&tarball, &good_sha, &dir).unwrap();
        assert_eq!(sha, good_sha);
        assert_eq!(sidecars, 2);
        assert_eq!(fs::read(dir.join("vpanel-agent")).unwrap(), b"new-agent-binary");
        assert_eq!(fs::read(dir.join("vpanel-agent.bak")).unwrap(), b"old-agent-binary");
        assert_eq!(
            fs::read(dir.join("vpanel-plugin-docker")).unwrap(),
            b"new-docker-sidecar"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
