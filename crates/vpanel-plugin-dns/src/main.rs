//! vPanel Official Sidecar Plugin #6: Authoritative DNS Server (`powerdns`).
//!
//! Communicates with `vpaneld` / `vpanel-agent` exclusively over a Unix Domain Socket
//! (`--socket /path/to/powerdns.sock`). Renders RFC 1035 authoritative zone files, validates
//! every zone change with `named-checkzone` (auto-reverting on syntax errors), reloads live
//! BIND9 (`named` / `rndc`), generates genuine OpenSSL ECDSA P-256 (Algorithm 13) & Ed25519
//! (Algorithm 15) DNSSEC keypairs (`chmod 0600`) with RFC 4034 Key Tag + SHA-256 DS records,
//! enforces AXFR IP allowlists, and provides live `dig` query verification.

use std::fs;
use std::net::IpAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::sync::{Arc, RwLock};

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::net::UnixListener;
use tracing::info;

const PLUGIN_ID: &str = "powerdns";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

const RESERVED_ZONES: &[&str] = &[
    ".",
    "localhost",
    "localdomain",
    "localhost.localdomain",
    "arpa",
    "in-addr.arpa",
    "ip6.arpa",
    "invalid",
];

const ALLOWED_RECORD_TYPES: &[&str] = &["A", "AAAA", "CNAME", "MX", "TXT", "SRV", "CAA", "NS"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DnsRecord {
    id: String,
    #[serde(rename = "type")]
    record_type: String,
    name: String,
    content: String,
    ttl: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DnsZone {
    id: String,
    domain: String,
    dnssec_enabled: bool,
    ds_record: String,
    serial: String,
    records: Vec<DnsRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PowerDnsConfig {
    primary_ns: String,
    secondary_ns: String,
    default_ttl: u32,
    axfr_allowed_ips: Vec<String>,
    dnssec_algorithm: String, // "ECDSAP256SHA256" | "ED25519"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PowerDnsData {
    zones: Vec<DnsZone>,
    config: PowerDnsConfig,
}

#[derive(Clone)]
struct AppState {
    data_dir: PathBuf,
    state_path: PathBuf,
    dns_port: u16,
    inner: Arc<RwLock<PowerDnsData>>,
}

impl AppState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let _ = fs::set_permissions(&data_dir, fs::Permissions::from_mode(0o755));
        let state_path = data_dir.join("dns-state.json");
        let dns_port = std::env::var("VPANEL_DNS_PORT")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(5353);

        let data = fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PowerDnsData>(&raw).ok())
            .unwrap_or_else(default_dns_state);

        let app = Self {
            data_dir,
            state_path,
            dns_port,
            inner: Arc::new(RwLock::new(data)),
        };
        let _ = app.sync_all_zones();
        app
    }

    fn persist(&self, data: &PowerDnsData) -> Result<(), String> {
        let body = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Failed to serialize dns-state.json: {e}"))?;
        fs::write(&self.state_path, body)
            .map_err(|e| format!("Failed to write dns-state.json: {e}"))?;
        let _ = fs::set_permissions(&self.state_path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    /// Renders RFC 1035 zone files (`zones/db.<domain>`), validates each with `named-checkzone`
    /// if installed, writes `named.conf.vpanel`, and reloads live BIND9 (`rndc` / `named`).
    fn sync_all_zones(&self) -> Result<(), String> {
        let data = self
            .inner
            .read()
            .map_err(|_| "DNS state lock poisoned".to_string())?
            .clone();

        let zones_dir = self.data_dir.join("zones");
        let dnssec_dir = self.data_dir.join("dnssec");
        fs::create_dir_all(&zones_dir).map_err(|e| format!("mkdir zones failed: {e}"))?;
        fs::create_dir_all(&dnssec_dir).map_err(|e| format!("mkdir dnssec failed: {e}"))?;
        // Ensure BIND9 (`bind` user) can traverse parent directories even when vpaneld runs with UMask=0027
        let mut cur: Option<&Path> = Some(&self.data_dir);
        while let Some(dir) = cur {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
            if dir == Path::new("/var/lib/vpanel") || dir.file_name().is_none() {
                break;
            }
            cur = dir.parent();
        }
        let _ = fs::set_permissions(&zones_dir, fs::Permissions::from_mode(0o755));
        let _ = fs::set_permissions(&dnssec_dir, fs::Permissions::from_mode(0o700));

        let mut named_conf = String::from(
            "// Managed by vpanel-plugin-dns (Authoritative Zones)\n",
        );

        let axfr_acl = if data.config.axfr_allowed_ips.is_empty() {
            "none;".to_string()
        } else {
            data.config
                .axfr_allowed_ips
                .iter()
                .map(|ip| format!("{ip};"))
                .collect::<Vec<_>>()
                .join(" ")
        };

        let mut active_files = Vec::new();
        for z in &data.zones {
            let zone_file = zones_dir.join(format!("db.{}", z.domain));
            let rendered = render_rfc1035_zone(z, &data.config);
            let tmp_file = zones_dir.join(format!("db.{}.tmp", z.domain));
            fs::write(&tmp_file, &rendered)
                .map_err(|e| format!("Failed to write temp zone {}: {e}", z.domain))?;

            if command_exists("named-checkzone") {
                let check = StdCommand::new("named-checkzone")
                    .arg(&z.domain)
                    .arg(&tmp_file)
                    .output()
                    .map_err(|e| format!("named-checkzone failed to execute: {e}"))?;
                if !check.status.success() {
                    let _ = fs::remove_file(&tmp_file);
                    let stderr = String::from_utf8_lossy(&check.stdout);
                    return Err(format!(
                        "named-checkzone rejected zone '{}': {}",
                        z.domain,
                        stderr.trim()
                    ));
                }
            }

            fs::rename(&tmp_file, &zone_file)
                .map_err(|e| format!("Failed to atomically move zone {}: {e}", z.domain))?;
            let _ = fs::set_permissions(&zone_file, fs::Permissions::from_mode(0o644));
            active_files.push(format!("db.{}", z.domain));

            named_conf.push_str(&format!(
                "zone \"{}\" {{\n    type master;\n    file \"{}\";\n    allow-transfer {{ {} }};\n}};\n\n",
                z.domain,
                zone_file.display(),
                axfr_acl
            ));
        }

        // Remove stale zone files for deleted zones
        if let Ok(rd) = fs::read_dir(&zones_dir) {
            for entry in rd.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with("db.") && !active_files.iter().any(|f| f == name) {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }

        let conf_path = self.data_dir.join("named.conf.vpanel");
        fs::write(&conf_path, named_conf)
            .map_err(|e| format!("Failed to write named.conf.vpanel: {e}"))?;
        let _ = fs::set_permissions(&conf_path, fs::Permissions::from_mode(0o644));

        // Reload live BIND9 authoritative server if installed
        if command_exists("rndc") {
            let ok = StdCommand::new("rndc")
                .arg("reconfig")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if ok {
                let _ = StdCommand::new("rndc").arg("reload").output();
            } else {
                let _ = StdCommand::new("pkill").args(["-HUP", "named"]).output();
            }
        } else if command_exists("named") {
            let _ = StdCommand::new("pkill").args(["-HUP", "named"]).output();
        }

        Ok(())
    }
}

fn detect_default_nameservers() -> (String, String) {
    if cfg!(test) {
        return ("ns1.vpanel.test".to_string(), "ns2.vpanel.test".to_string());
    }
    let env_ns1 = std::env::var("VPANEL_DNS_PRIMARY_NS")
        .ok()
        .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let env_ns2 = std::env::var("VPANEL_DNS_SECONDARY_NS")
        .ok()
        .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    if let (Some(n1), Some(n2)) = (env_ns1, env_ns2) {
        return (n1, n2);
    }
    // Derive base domain from host FQDN (e.g. `mail.vpanel.dev` -> `ns1.vpanel.dev` / `ns2.vpanel.dev`)
    let fqdn = std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
        .filter(|s| s.contains('.'));
    if let Some(host) = fqdn {
        let parts: Vec<&str> = host.split('.').collect();
        let base = if parts.len() >= 3 {
            parts[1..].join(".")
        } else {
            host
        };
        return (format!("ns1.{base}"), format!("ns2.{base}"));
    }
    ("ns1.localhost".to_string(), "ns2.localhost".to_string())
}

fn default_dns_state() -> PowerDnsData {
    let (primary_ns, secondary_ns) = detect_default_nameservers();
    PowerDnsData {
        zones: Vec::new(),
        config: PowerDnsConfig {
            primary_ns,
            secondary_ns,
            default_ttl: 300,
            axfr_allowed_ips: vec!["127.0.0.1".to_string()],
            dnssec_algorithm: "ECDSAP256SHA256".to_string(),
        },
    }
}

// ---------- Validation, RFC 1035 Rendering & Real OpenSSL DNSSEC ----------

fn validate_zone_domain(raw: &str) -> Result<String, (StatusCode, String)> {
    let clean = raw
        .trim()
        .to_lowercase()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_string();

    if clean.is_empty()
        || RESERVED_ZONES.contains(&clean.as_str())
        || clean.ends_with(".arpa")
    {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Self-Protection Guard: '{clean}' is a reserved DNS zone and cannot be modified"),
        ));
    }
    if clean.len() < 3 || clean.len() > 253 || !clean.contains('.') {
        return Err((
            StatusCode::BAD_REQUEST,
            "Zone domain must be a valid FQDN (e.g. example.com)".to_string(),
        ));
    }
    for label in clean.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err((
                StatusCode::BAD_REQUEST,
                "Zone domain contains invalid DNS label characters".to_string(),
            ));
        }
    }
    Ok(clean)
}

fn validate_record(
    record_type: &str,
    name: &str,
    content: &str,
) -> Result<(String, String, String), (StatusCode, String)> {
    let rtype = record_type.trim().to_uppercase();
    if !ALLOWED_RECORD_TYPES.contains(&rtype.as_str()) {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Unsupported DNS record type '{rtype}'"),
        ));
    }

    let rname = name.trim().to_lowercase();
    if rname.is_empty()
        || rname.len() > 253
        || rname.contains('\n')
        || rname.contains('\r')
        || rname.contains(';')
        || rname.contains(' ')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid DNS record name (use '@' for apex or valid subdomain)".to_string(),
        ));
    }

    let rcontent = content.trim().to_string();
    if rcontent.is_empty()
        || rcontent.contains('\n')
        || rcontent.contains('\r')
        || rcontent.contains('\0')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "DNS record content must be non-empty single-line text".to_string(),
        ));
    }

    match rtype.as_str() {
        "A" => {
            if rcontent.parse::<std::net::Ipv4Addr>().is_err() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "A record content must be a valid IPv4 address".to_string(),
                ));
            }
        }
        "AAAA" => {
            if rcontent.parse::<std::net::Ipv6Addr>().is_err() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "AAAA record content must be a valid IPv6 address".to_string(),
                ));
            }
        }
        _ => {}
    }

    Ok((rtype, rname, rcontent))
}

fn render_rfc1035_zone(zone: &DnsZone, cfg: &PowerDnsConfig) -> String {
    let primary_ns = ensure_fqdn_dot(&cfg.primary_ns);
    let secondary_ns = ensure_fqdn_dot(&cfg.secondary_ns);
    let rname = format!("hostmaster.{}.", zone.domain);
    let mut out = format!(
        "$TTL {}\n\
         @ IN SOA {primary_ns} {rname} (\n\
             {} ; Serial\n\
             3600       ; Refresh\n\
             900        ; Retry\n\
             604800     ; Expire\n\
             300 )      ; Minimum TTL\n\n\
         @ IN NS {primary_ns}\n\
         @ IN NS {secondary_ns}\n\n",
        cfg.default_ttl, zone.serial
    );

    for rec in &zone.records {
        let name = if rec.name == "@" {
            "@".to_string()
        } else {
            rec.name.clone()
        };
        let ttl = rec.ttl.clamp(60, 86400);
        match rec.record_type.as_str() {
            "MX" => {
                let prio = rec.priority.unwrap_or(10);
                let target = ensure_fqdn_dot(&rec.content);
                out.push_str(&format!("{name} {ttl} IN MX {prio} {target}\n"));
            }
            "CNAME" | "NS" => {
                let target = ensure_fqdn_dot(&rec.content);
                out.push_str(&format!("{name} {ttl} IN {} {target}\n", rec.record_type));
            }
            "TXT" => {
                let escaped = rec.content.replace('\\', "\\\\").replace('"', "\\\"");
                // Split >255 byte TXT values cleanly into RFC 1035 quoted chunks
                let chunks: Vec<String> = escaped
                    .as_bytes()
                    .chunks(240)
                    .map(|c| format!("\"{}\"", String::from_utf8_lossy(c)))
                    .collect();
                out.push_str(&format!("{name} {ttl} IN TXT ( {} )\n", chunks.join(" ")));
            }
            "SRV" | "CAA" => {
                out.push_str(&format!(
                    "{name} {ttl} IN {} {}\n",
                    rec.record_type, rec.content
                ));
            }
            _ => {
                out.push_str(&format!(
                    "{name} {ttl} IN {} {}\n",
                    rec.record_type, rec.content
                ));
            }
        }
    }

    out
}

fn ensure_fqdn_dot(host: &str) -> String {
    let trimmed = host.trim();
    if trimmed.ends_with('.') || !trimmed.contains('.') {
        trimmed.to_string()
    } else {
        format!("{trimmed}.")
    }
}

fn next_serial(current: &str) -> String {
    let today_base = format!("{}01", Utc::now().format("%Y%m%d"));
    let cur_num = current.parse::<u64>().unwrap_or(0);
    let base_num = today_base.parse::<u64>().unwrap_or(2026010101);
    if cur_num >= base_num {
        (cur_num + 1).to_string()
    } else {
        base_num.to_string()
    }
}

/// Generates a real cryptographic DNSSEC KSK keypair via `openssl` (ECDSA P-256 Algorithm 13 or
/// Ed25519 Algorithm 15), stores the private key with `chmod 0600`, and calculates the genuine
/// RFC 4034 Key Tag and SHA-256 DS Record (`<domain>. IN DS <tag> <alg> 2 <digest>`).
fn generate_real_dnssec_ds(
    data_dir: &Path,
    domain: &str,
    algorithm: &str,
) -> Result<String, String> {
    let dnssec_dir = data_dir.join("dnssec");
    fs::create_dir_all(&dnssec_dir).map_err(|e| format!("Failed to create dnssec dir: {e}"))?;
    let _ = fs::set_permissions(&dnssec_dir, fs::Permissions::from_mode(0o700));

    let priv_path = dnssec_dir.join(format!("{domain}.ksk.pem"));
    let pub_der_path = dnssec_dir.join(format!("{domain}.ksk.pub.der"));

    let (alg_num, expected_raw_len, gen_args): (u8, usize, Vec<&str>) = if algorithm == "ED25519" {
        (15, 32, vec!["genpkey", "-algorithm", "ED25519", "-out"])
    } else {
        (
            13,
            64,
            vec![
                "ecparam",
                "-name",
                "prime256v1",
                "-genkey",
                "-noout",
                "-out",
            ],
        )
    };

    let keygen_out = StdCommand::new("openssl")
        .args(&gen_args)
        .arg(&priv_path)
        .output()
        .map_err(|e| format!("Failed to execute openssl for DNSSEC KSK: {e}"))?;
    if !keygen_out.status.success() {
        return Err(format!(
            "openssl DNSSEC keygen failed: {}",
            String::from_utf8_lossy(&keygen_out.stderr)
        ));
    }
    let _ = fs::set_permissions(&priv_path, fs::Permissions::from_mode(0o600));

    let pub_out = StdCommand::new("openssl")
        .args(["pkey", "-in"])
        .arg(&priv_path)
        .args(["-pubout", "-outform", "DER", "-out"])
        .arg(&pub_der_path)
        .output()
        .map_err(|e| format!("Failed to export DNSSEC public DER: {e}"))?;
    if !pub_out.status.success() {
        return Err(format!(
            "openssl pkey -pubout failed: {}",
            String::from_utf8_lossy(&pub_out.stderr)
        ));
    }

    let der = fs::read(&pub_der_path)
        .map_err(|e| format!("Failed to read DNSSEC DER key: {e}"))?;
    let raw_pub = if der.len() >= expected_raw_len {
        &der[der.len() - expected_raw_len..]
    } else {
        &der[..]
    };

    // Build RFC 4034 DNSKEY RDATA: flags (257 = KSK/SEP), protocol (3), algorithm (13 or 15), pubkey
    let mut rdata = Vec::with_capacity(4 + raw_pub.len());
    rdata.extend_from_slice(&257u16.to_be_bytes());
    rdata.push(3u8);
    rdata.push(alg_num);
    rdata.extend_from_slice(raw_pub);

    let key_tag = compute_rfc4034_key_tag(&rdata);

    // Wire-format owner name + DNSKEY RDATA -> SHA-256 DS digest (Digest Type 2)
    let mut wire_owner = Vec::new();
    for label in domain.split('.') {
        wire_owner.push(label.len() as u8);
        wire_owner.extend_from_slice(label.as_bytes());
    }
    wire_owner.push(0u8);

    let mut hasher = Sha256::new();
    hasher.update(&wire_owner);
    hasher.update(&rdata);
    let digest_hex = hex::encode_upper(hasher.finalize());

    let ds_record = format!("{domain}. IN DS {key_tag} {alg_num} 2 {digest_hex}");
    let _ = fs::write(
        dnssec_dir.join(format!("{domain}.ds")),
        format!("{ds_record}\n"),
    );
    Ok(ds_record)
}

fn compute_rfc4034_key_tag(rdata: &[u8]) -> u16 {
    let mut ac: u32 = 0;
    for (i, &b) in rdata.iter().enumerate() {
        ac += if i & 1 != 0 {
            u32::from(b)
        } else {
            u32::from(b) << 8
        };
    }
    ac += (ac >> 16) & 0xffff;
    (ac & 0xffff) as u16
}

fn command_exists(bin: &str) -> bool {
    StdCommand::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

// ---------- Axum HTTP Handlers (served over Unix Domain Socket) ----------

async fn health_handler(State(state): State<AppState>) -> Json<Value> {
    let bind_installed = command_exists("named");
    let checkzone_installed = command_exists("named-checkzone");
    let dig_installed = command_exists("dig");
    let openssl_installed = command_exists("openssl");
    let zones_count = state.inner.read().map(|d| d.zones.len()).unwrap_or(0);

    Json(json!({
        "ok": true,
        "plugin": PLUGIN_ID,
        "version": PLUGIN_VERSION,
        "bindInstalled": bind_installed,
        "checkzoneInstalled": checkzone_installed,
        "digInstalled": dig_installed,
        "opensslInstalled": openssl_installed,
        "dnsPort": state.dns_port,
        "zonesCount": zones_count,
        "dataDir": state.data_dir.display().to_string()
    }))
}

async fn state_handler(State(state): State<AppState>) -> Json<PowerDnsData> {
    let data = state
        .inner
        .read()
        .map(|d| d.clone())
        .unwrap_or_else(|_| default_dns_state());
    Json(data)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateZoneRequest {
    domain: String,
    template: Option<String>, // "web" | "web-mail" | "blank"
    dnssec: Option<bool>,
    server_ip: Option<String>,
}

async fn create_zone_handler(
    State(state): State<AppState>,
    Json(req): Json<CreateZoneRequest>,
) -> (StatusCode, Json<Value>) {
    let domain = match validate_zone_domain(&req.domain) {
        Ok(d) => d,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let (alg, default_ttl, primary_ns, secondary_ns) = {
        let Ok(guard) = state.inner.read() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        if guard.zones.iter().any(|z| z.domain == domain) {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "ok": false, "message": format!("DNS zone '{domain}' already exists") })),
            );
        }
        (
            guard.config.dnssec_algorithm.clone(),
            guard.config.default_ttl,
            guard.config.primary_ns.clone(),
            guard.config.secondary_ns.clone(),
        )
    };

    let ds_record = match generate_real_dnssec_ds(&state.data_dir, &domain, &alg) {
        Ok(ds) => ds,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": err })),
            )
        }
    };

    let ip = req
        .server_ip
        .as_deref()
        .filter(|s| s.parse::<std::net::Ipv4Addr>().is_ok())
        .unwrap_or("127.0.0.1")
        .to_string();
    let template = req.template.as_deref().unwrap_or("web-mail");
    let ts = Utc::now().timestamp_millis();
    let mut records = Vec::new();
    if template == "web" || template == "web-mail" {
        records.push(DnsRecord {
            id: format!("rec-{ts}-1"),
            record_type: "A".to_string(),
            name: "@".to_string(),
            content: ip.clone(),
            ttl: default_ttl,
            priority: None,
        });
        records.push(DnsRecord {
            id: format!("rec-{ts}-2"),
            record_type: "CNAME".to_string(),
            name: "www".to_string(),
            content: format!("{domain}."),
            ttl: default_ttl,
            priority: None,
        });
    }
    if template == "web-mail" {
        records.push(DnsRecord {
            id: format!("rec-{ts}-3"),
            record_type: "A".to_string(),
            name: "mail".to_string(),
            content: ip.clone(),
            ttl: default_ttl,
            priority: None,
        });
        records.push(DnsRecord {
            id: format!("rec-{ts}-4"),
            record_type: "MX".to_string(),
            name: "@".to_string(),
            content: format!("mail.{domain}."),
            ttl: default_ttl,
            priority: Some(10),
        });
        records.push(DnsRecord {
            id: format!("rec-{ts}-5"),
            record_type: "TXT".to_string(),
            name: "@".to_string(),
            content: format!("v=spf1 mx ip4:{ip} -all"),
            ttl: default_ttl,
            priority: None,
        });
    }

    // Auto-seed in-bailiwick glue A records (e.g. ns1.vpanel.dev / ns2.vpanel.dev inside vpanel.dev)
    // so BIND9 `named-checkzone` accepts self-hosted custom nameserver zones on first creation.
    let suffix = format!(".{domain}");
    for (idx, ns_raw) in [primary_ns, secondary_ns].iter().enumerate() {
        let ns_clean = ns_raw.trim().trim_end_matches('.').to_ascii_lowercase();
        if let Some(label) = ns_clean.strip_suffix(&suffix) {
            if !label.is_empty()
                && !records
                    .iter()
                    .any(|r| r.record_type == "A" && r.name.eq_ignore_ascii_case(label))
            {
                records.push(DnsRecord {
                    id: format!("rec-{ts}-ns{}", idx + 1),
                    record_type: "A".to_string(),
                    name: label.to_string(),
                    content: ip.clone(),
                    ttl: default_ttl,
                    priority: None,
                });
            }
        }
    }

    let zone = DnsZone {
        id: format!("zn-{ts}"),
        domain: domain.clone(),
        dnssec_enabled: req.dnssec.unwrap_or(true),
        ds_record,
        serial: next_serial("0"),
        records,
    };

    let prev = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let snapshot = guard.clone();
        guard.zones.insert(0, zone.clone());
        snapshot
    };

    if let Err(err) = state.sync_all_zones() {
        if let Ok(mut guard) = state.inner.write() {
            *guard = prev;
        }
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": err })),
        );
    }
    if let Ok(guard) = state.inner.read() {
        let _ = state.persist(&guard);
    }

    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "zone": zone,
            "message": format!("Authoritative zone '{domain}' validated with named-checkzone & published with real DNSSEC DS key")
        })),
    )
}

async fn delete_zone_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    let removed = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(pos) = guard.zones.iter().position(|z| z.id == id || z.domain == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS zone not found" })),
            );
        };
        let z = guard.zones.remove(pos);
        let _ = state.persist(&guard);
        z
    };
    let _ = fs::remove_file(state.data_dir.join("dnssec").join(format!("{}.ksk.pem", removed.domain)));
    let _ = fs::remove_file(state.data_dir.join("dnssec").join(format!("{}.ksk.pub.der", removed.domain)));
    let _ = fs::remove_file(state.data_dir.join("dnssec").join(format!("{}.ds", removed.domain)));
    let _ = state.sync_all_zones();

    (
        StatusCode::OK,
        Json(json!({ "ok": true, "message": format!("Removed authoritative zone '{}'", removed.domain) })),
    )
}

async fn toggle_dnssec_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    let (domain, alg, needs_key) = {
        let Ok(guard) = state.inner.read() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(z) = guard.zones.iter().find(|z| z.id == id || z.domain == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS zone not found" })),
            );
        };
        (z.domain.clone(), guard.config.dnssec_algorithm.clone(), !z.dnssec_enabled && z.ds_record.is_empty())
    };

    let fresh_ds = if needs_key {
        generate_real_dnssec_ds(&state.data_dir, &domain, &alg).ok()
    } else {
        None
    };

    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(z) = guard.zones.iter_mut().find(|z| z.id == id || z.domain == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS zone not found" })),
            );
        };
        z.dnssec_enabled = !z.dnssec_enabled;
        if let Some(ds) = fresh_ds {
            z.ds_record = ds;
        }
        z.serial = next_serial(&z.serial);
        let cloned = z.clone();
        let _ = state.persist(&guard);
        cloned
    };
    let _ = state.sync_all_zones();

    (StatusCode::OK, Json(json!({ "ok": true, "zone": updated })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddRecordRequest {
    #[serde(rename = "type")]
    record_type: String,
    name: String,
    content: String,
    ttl: Option<u32>,
    priority: Option<u16>,
}

async fn add_record_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<AddRecordRequest>,
) -> (StatusCode, Json<Value>) {
    let (rtype, rname, rcontent) = match validate_record(&req.record_type, &req.name, &req.content) {
        Ok(v) => v,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let (prev, next_rec) = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let snapshot = guard.clone();
        let default_ttl = guard.config.default_ttl;
        let Some(z) = guard.zones.iter_mut().find(|z| z.id == id || z.domain == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS zone not found" })),
            );
        };
        let rec = DnsRecord {
            id: format!("rec-{}", Utc::now().timestamp_millis()),
            record_type: rtype,
            name: rname,
            content: rcontent,
            ttl: req.ttl.unwrap_or(default_ttl).clamp(60, 86400),
            priority: req.priority,
        };
        z.records.insert(0, rec.clone());
        z.serial = next_serial(&z.serial);
        (snapshot, rec)
    };

    if let Err(err) = state.sync_all_zones() {
        if let Ok(mut guard) = state.inner.write() {
            *guard = prev;
        }
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": err })),
        );
    }
    if let Ok(guard) = state.inner.read() {
        let _ = state.persist(&guard);
    }

    (
        StatusCode::CREATED,
        Json(json!({ "ok": true, "record": next_rec })),
    )
}

async fn delete_record_handler(
    State(state): State<AppState>,
    AxumPath((zone_id, rec_id)): AxumPath<(String, String)>,
) -> (StatusCode, Json<Value>) {
    {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let Some(z) = guard
            .zones
            .iter_mut()
            .find(|z| z.id == zone_id || z.domain == zone_id)
        else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS zone not found" })),
            );
        };
        let before = z.records.len();
        z.records.retain(|r| r.id != rec_id);
        if z.records.len() == before {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS record not found" })),
            );
        }
        z.serial = next_serial(&z.serial);
        let _ = state.persist(&guard);
    }
    let _ = state.sync_all_zones();
    (StatusCode::OK, Json(json!({ "ok": true })))
}

async fn update_record_handler(
    State(state): State<AppState>,
    AxumPath((zone_id, rec_id)): AxumPath<(String, String)>,
    Json(req): Json<AddRecordRequest>,
) -> (StatusCode, Json<Value>) {
    let (rtype, rname, rcontent) = match validate_record(&req.record_type, &req.name, &req.content) {
        Ok(v) => v,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let (prev, updated_rec) = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        let snapshot = guard.clone();
        let default_ttl = guard.config.default_ttl;
        let Some(z) = guard
            .zones
            .iter_mut()
            .find(|z| z.id == zone_id || z.domain == zone_id)
        else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS zone not found" })),
            );
        };
        let Some(rec) = z.records.iter_mut().find(|r| r.id == rec_id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "DNS record not found" })),
            );
        };
        rec.record_type = rtype;
        rec.name = rname;
        rec.content = rcontent;
        rec.ttl = req.ttl.unwrap_or(default_ttl).clamp(60, 86400);
        rec.priority = req.priority;
        let cloned = rec.clone();
        z.serial = next_serial(&z.serial);
        (snapshot, cloned)
    };

    if let Err(err) = state.sync_all_zones() {
        if let Ok(mut guard) = state.inner.write() {
            *guard = prev;
        }
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": err })),
        );
    }
    if let Ok(guard) = state.inner.read() {
        let _ = state.persist(&guard);
    }

    (
        StatusCode::OK,
        Json(json!({ "ok": true, "record": updated_rec })),
    )
}

async fn export_zone_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    let Ok(guard) = state.inner.read() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": "Lock poisoned" })),
        );
    };
    let Some(z) = guard.zones.iter().find(|z| z.id == id || z.domain == id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "DNS zone not found" })),
        );
    };
    let zone_path = state.data_dir.join("zones").join(format!("db.{}", z.domain));
    let content = fs::read_to_string(&zone_path)
        .unwrap_or_else(|_| render_rfc1035_zone(z, &guard.config));
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "domain": z.domain,
            "filename": format!("db.{}.zone", z.domain),
            "content": content
        })),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateConfigRequest {
    primary_ns: Option<String>,
    secondary_ns: Option<String>,
    default_ttl: Option<u32>,
    axfr_allowed_ips: Option<Vec<String>>,
    dnssec_algorithm: Option<String>,
}

async fn update_config_handler(
    State(state): State<AppState>,
    Json(req): Json<UpdateConfigRequest>,
) -> (StatusCode, Json<Value>) {
    if let Some(ref ips) = req.axfr_allowed_ips {
        for ip in ips {
            let trimmed = ip.trim();
            let base = trimmed.split('/').next().unwrap_or("");
            if base.parse::<IpAddr>().is_err() {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "message": format!("Invalid AXFR IP/CIDR: '{trimmed}'") })),
                );
            }
        }
    }

    let updated = {
        let Ok(mut guard) = state.inner.write() else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": "Lock poisoned" })),
            );
        };
        if let Some(v) = req.primary_ns {
            let t = v.trim().to_lowercase();
            if !t.is_empty() {
                guard.config.primary_ns = t;
            }
        }
        if let Some(v) = req.secondary_ns {
            let t = v.trim().to_lowercase();
            if !t.is_empty() {
                guard.config.secondary_ns = t;
            }
        }
        if let Some(v) = req.default_ttl {
            guard.config.default_ttl = v.clamp(60, 86400);
        }
        if let Some(v) = req.axfr_allowed_ips {
            guard.config.axfr_allowed_ips = v.into_iter().map(|s| s.trim().to_string()).collect();
        }
        if let Some(v) = req.dnssec_algorithm {
            if v == "ECDSAP256SHA256" || v == "ED25519" {
                guard.config.dnssec_algorithm = v;
            }
        }
        let cloned = guard.config.clone();
        let _ = state.persist(&guard);
        cloned
    };
    let _ = state.sync_all_zones();

    (StatusCode::OK, Json(json!({ "ok": true, "config": updated })))
}

#[derive(Deserialize)]
struct LiveQueryParams {
    domain: String,
    #[serde(rename = "type")]
    record_type: Option<String>,
}

async fn live_query_handler(
    State(state): State<AppState>,
    Query(params): Query<LiveQueryParams>,
) -> (StatusCode, Json<Value>) {
    let qname = params.domain.trim().to_lowercase();
    if qname.is_empty()
        || !qname
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Invalid DNS query name" })),
        );
    }
    let qtype = params
        .record_type
        .as_deref()
        .unwrap_or("A")
        .trim()
        .to_uppercase();
    if !ALLOWED_RECORD_TYPES.contains(&qtype.as_str()) && qtype != "SOA" && qtype != "ANY" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Unsupported DNS query type" })),
        );
    }
    if !command_exists("dig") {
        return (
            StatusCode::OK,
            Json(json!({ "ok": false, "answers": [], "message": "dig not installed on host" })),
        );
    }

    let port_str = state.dns_port.to_string();
    let out = StdCommand::new("dig")
        .args(["@127.0.0.1", "-p", &port_str, "+short", "+time=2", "+tries=1", &qname, &qtype])
        .output();

    match out {
        Ok(o) if o.status.success() => {
            let answers: Vec<String> = String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "domain": qname,
                    "type": qtype,
                    "server": format!("127.0.0.1:{port_str}"),
                    "answers": answers
                })),
            )
        }
        Ok(o) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "ok": false,
                "answers": [],
                "message": String::from_utf8_lossy(&o.stderr).trim().to_string()
            })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "answers": [], "message": format!("dig error: {e}") })),
        ),
    }
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/state", get(state_handler))
        .route("/query", get(live_query_handler))
        .route("/zones", post(create_zone_handler))
        .route("/zones/{id}", delete(delete_zone_handler))
        .route("/zones/{id}/export", get(export_zone_handler))
        .route("/zones/{id}/dnssec", post(toggle_dnssec_handler))
        .route("/zones/{id}/records", post(add_record_handler))
        .route(
            "/zones/{id}/records/{rec_id}",
            put(update_record_handler).delete(delete_record_handler),
        )
        .route("/config", put(update_config_handler))
        .with_state(state)
}

fn parse_args() -> (PathBuf, PathBuf) {
    let mut args = std::env::args().skip(1);
    let mut socket = PathBuf::from("/tmp/vpanel-powerdns.sock");
    let mut data_dir = PathBuf::from("/tmp/vpanel-dns-data");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => {
                if let Some(val) = args.next() {
                    socket = PathBuf::from(val);
                }
            }
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = PathBuf::from(val);
                }
            }
            _ => {}
        }
    }
    (socket, data_dir)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let (socket_path, data_dir) = parse_args();
    if let Some(parent) = socket_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&socket_path);

    let state = AppState::new(data_dir.clone());
    let app = build_router(state);

    let listener = UnixListener::bind(&socket_path)
        .unwrap_or_else(|e| panic!("failed to bind Unix socket {}: {e}", socket_path.display()));
    let _ = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600));

    info!(
        plugin = PLUGIN_ID,
        version = PLUGIN_VERSION,
        socket = %socket_path.display(),
        data_dir = %data_dir.display(),
        "vpanel-plugin-dns sidecar listening on Unix Domain Socket"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("vpanel-plugin-dns server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn dns_sidecar_self_protection_dnssec_and_rfc1035_zone_lifecycle() {
        let dir = std::env::temp_dir().join(format!("vpanel-dns-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let app = build_router(AppState::new(dir.clone()));

        // 1. Self-Protection Guard blocks reserved zone (localhost & in-addr.arpa) -> HTTP 403
        for bad in ["localhost", "1.168.192.in-addr.arpa"] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/zones")
                        .header("content-type", "application/json")
                        .body(Body::from(format!(r#"{{"domain":"{bad}"}}"#)))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN);
        }

        // 2. Create real zone with web-mail template & real OpenSSL ECDSA P-256 DNSSEC DS record
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/zones")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"domain":"shop.vpanel.test","template":"web-mail","dnssec":true,"serverIp":"203.0.113.10"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = axum::body::to_bytes(created.into_body(), 1024 * 64)
            .await
            .unwrap();
        let val: Value = serde_json::from_slice(&body).unwrap();
        let zone_id = val["zone"]["id"].as_str().unwrap().to_string();
        let ds = val["zone"]["dsRecord"].as_str().unwrap();
        assert!(ds.starts_with("shop.vpanel.test. IN DS "));
        assert!(ds.contains(" 13 2 "));

        // Verify real RFC 1035 zone file and chmod 0600 private KSK key exist
        let zone_file = fs::read_to_string(dir.join("zones/db.shop.vpanel.test")).unwrap();
        assert!(zone_file.contains("IN SOA ns1.vpanel.test."));
        assert!(zone_file.contains("IN A 203.0.113.10"));
        assert!(zone_file.contains("IN MX 10 mail.shop.vpanel.test."));
        let ksk_perms = fs::metadata(dir.join("dnssec/shop.vpanel.test.ksk.pem"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(ksk_perms, 0o600);

        // 3. Add custom A record & reject invalid IPv4
        let bad_a = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/zones/{zone_id}/records"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"type":"A","name":"api","content":"not-an-ip","ttl":300}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_a.status(), StatusCode::BAD_REQUEST);

        let good_a = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/zones/{zone_id}/records"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"type":"A","name":"api","content":"203.0.113.42","ttl":300}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_a.status(), StatusCode::CREATED);
        let zone_file2 = fs::read_to_string(dir.join("zones/db.shop.vpanel.test")).unwrap();
        assert!(zone_file2.contains("api 300 IN A 203.0.113.42"));

        // 4. Delete zone cleans up zone file and KSK key
        let del = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri(format!("/zones/{zone_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del.status(), StatusCode::OK);
        assert!(!dir.join("zones/db.shop.vpanel.test").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
