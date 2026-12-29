//! Built-in Webmail engine for `vpanel-plugin-mail`.
//!
//! Reads/writes standard Dovecot Maildir++ folders (`Inbox`, `.Sent`, `.Trash`)
//! directly on disk (100% synced with IMAP flags) and delivers outbound mail
//! through live local Postfix SMTP Submission (`127.0.0.1:587`) so OpenDKIM
//! RSA-2048 signing and Anti-PBL header privacy apply automatically.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::chown;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::Json;
use chrono::{DateTime, Utc};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{lookup_vmail_uid_gid, AppState, MailMailbox};

const MAX_MESSAGE_BYTES: usize = 12 * 1024 * 1024; // 12 MiB cap (supports attachments)
const MAX_ATTACHMENTS_PER_MSG: usize = 5;
const MAX_SINGLE_ATTACHMENT_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebmailAttachmentInfo {
    pub index: usize,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone)]
struct ParsedAttachment {
    info: WebmailAttachmentInfo,
    data: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingAttachment {
    pub filename: String,
    pub content_type: Option<String>,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebmailFolderCounts {
    pub inbox: usize,
    pub inbox_unread: usize,
    pub sent: usize,
    pub trash: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebmailMessageSummary {
    pub id: String,
    pub folder: String,
    pub from: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub date: String,
    pub timestamp: i64,
    pub snippet: String,
    pub unread: bool,
    pub has_dkim: bool,
    pub dkim_domain: Option<String>,
    pub dkim_selector: Option<String>,
    pub attachment_count: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebmailHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebmailMessageDetail {
    pub id: String,
    pub folder: String,
    pub from: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub date: String,
    pub timestamp: i64,
    pub message_id: String,
    pub text_body: String,
    pub html_body: Option<String>,
    pub unread: bool,
    pub has_dkim: bool,
    pub dkim_signature: Option<String>,
    pub dkim_domain: Option<String>,
    pub dkim_selector: Option<String>,
    pub headers: Vec<WebmailHeader>,
    pub raw_headers: String,
    pub attachments: Vec<WebmailAttachmentInfo>,
    pub size_bytes: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMessagesQuery {
    pub mailbox: String,
    pub folder: Option<String>,
    pub q: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageFolderQuery {
    pub mailbox: String,
    pub folder: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkReadRequest {
    pub mailbox: String,
    pub folder: Option<String>,
    pub unread: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendWebmailRequest {
    pub from: String,
    pub to: String,
    pub cc: Option<String>,
    pub subject: String,
    pub body: String,
    pub in_reply_to: Option<String>,
    #[serde(default)]
    pub attachments: Vec<OutgoingAttachment>,
}

fn normalize_folder(raw: Option<&str>) -> Result<&'static str, (StatusCode, String)> {
    match raw.unwrap_or("inbox").trim().to_lowercase().as_str() {
        "inbox" => Ok("inbox"),
        "sent" => Ok("sent"),
        "trash" => Ok("trash"),
        other => Err((
            StatusCode::BAD_REQUEST,
            format!("Unsupported folder '{other}'. Use inbox, sent, or trash."),
        )),
    }
}

fn safe_msg_id(id: &str) -> Result<String, (StatusCode, String)> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 255
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err((StatusCode::BAD_REQUEST, "Invalid message identifier".to_string()));
    }
    Ok(trimmed.to_string())
}

fn resolve_mailbox(state: &AppState, raw_addr: &str) -> Result<MailMailbox, (StatusCode, String)> {
    let addr = raw_addr.trim().to_lowercase();
    let guard = state
        .inner
        .read()
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Lock poisoned".to_string()))?;
    guard
        .mailboxes
        .iter()
        .find(|m| m.address.eq_ignore_ascii_case(&addr))
        .cloned()
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                format!("Mailbox '{addr}' is not provisioned on this server"),
            )
        })
}

fn maildir_root_for(data_dir: &Path, mb: &MailMailbox) -> PathBuf {
    data_dir
        .join("maildirs")
        .join(&mb.domain)
        .join(&mb.local_part)
        .join("Maildir")
}

fn folder_dir_for(maildir_root: &Path, folder: &str) -> PathBuf {
    match folder {
        "sent" => maildir_root.join(".Sent"),
        "trash" => maildir_root.join(".Trash"),
        _ => maildir_root.to_path_buf(),
    }
}

fn ensure_maildir_structure(maildir_root: &Path) {
    let vmail_ids = lookup_vmail_uid_gid();
    for folder in ["inbox", "sent", "trash"] {
        let base = folder_dir_for(maildir_root, folder);
        for sub in ["cur", "new", "tmp"] {
            let p = base.join(sub);
            let _ = fs::create_dir_all(&p);
            if let Some((uid, gid)) = vmail_ids {
                let _ = chown(&base, Some(uid), Some(gid));
                let _ = chown(&p, Some(uid), Some(gid));
            }
        }
    }
    let subs = maildir_root.join("subscriptions");
    if !subs.exists() {
        let _ = fs::write(&subs, "Sent\nTrash\n");
        if let Some((uid, gid)) = vmail_ids {
            let _ = chown(&subs, Some(uid), Some(gid));
        }
    }
}

fn maildir_base_id(filename: &str) -> String {
    filename.split(":2,").next().unwrap_or(filename).to_string()
}

fn is_unread_entry(in_new: bool, filename: &str) -> bool {
    if in_new {
        return true;
    }
    match filename.split_once(":2,") {
        Some((_, flags)) => !flags.contains('S'),
        None => true,
    }
}

fn find_message_file(folder_dir: &Path, id: &str) -> Option<(PathBuf, bool, String)> {
    let target_base = maildir_base_id(id);
    for (sub, in_new) in [("new", true), ("cur", false)] {
        let dir = folder_dir.join(sub);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else {
                continue;
            };
            if name == id || maildir_base_id(&name) == target_base {
                return Some((path, in_new, name));
            }
        }
    }
    None
}

fn count_folder_messages(folder_dir: &Path) -> (usize, usize) {
    let mut total = 0usize;
    let mut unread = 0usize;
    for (sub, in_new) in [("new", true), ("cur", false)] {
        let Ok(entries) = fs::read_dir(folder_dir.join(sub)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            total += 1;
            if is_unread_entry(in_new, &name) {
                unread += 1;
            }
        }
    }
    (total, unread)
}

fn compute_folder_counts(maildir_root: &Path) -> WebmailFolderCounts {
    let (inbox, inbox_unread) = count_folder_messages(&folder_dir_for(maildir_root, "inbox"));
    let (sent, _) = count_folder_messages(&folder_dir_for(maildir_root, "sent"));
    let (trash, _) = count_folder_messages(&folder_dir_for(maildir_root, "trash"));
    WebmailFolderCounts {
        inbox,
        inbox_unread,
        sent,
        trash,
    }
}

fn set_message_seen_state(
    folder_dir: &Path,
    path: &Path,
    in_new: bool,
    filename: &str,
    mark_seen: bool,
) -> PathBuf {
    let base = maildir_base_id(filename);
    let existing_flags = filename
        .split_once(":2,")
        .map(|(_, f)| f.to_string())
        .unwrap_or_default();

    let mut chars: Vec<char> = existing_flags.chars().filter(|c| *c != 'S').collect();
    if mark_seen {
        chars.push('S');
    }
    chars.sort_unstable();
    chars.dedup();
    let new_flags: String = chars.into_iter().collect();

    let dest = if !mark_seen && in_new {
        return path.to_path_buf();
    } else {
        folder_dir.join("cur").join(format!("{base}:2,{new_flags}"))
    };

    if dest == path {
        return path.to_path_buf();
    }
    if fs::rename(path, &dest).is_ok() {
        if let Some((uid, gid)) = lookup_vmail_uid_gid() {
            let _ = chown(&dest, Some(uid), Some(gid));
        }
        dest
    } else {
        path.to_path_buf()
    }
}

// ---------- Lightweight RFC 5322 & MIME Parser (zero extra crate dependencies) ----------

struct ParsedEmail {
    headers: Vec<WebmailHeader>,
    raw_headers: String,
    from: String,
    to: String,
    cc: String,
    subject: String,
    date: String,
    message_id: String,
    text_body: String,
    html_body: Option<String>,
    dkim_signature: Option<String>,
    dkim_domain: Option<String>,
    dkim_selector: Option<String>,
    attachments: Vec<ParsedAttachment>,
}

fn split_headers_and_body(raw: &str) -> (&str, &str) {
    if let Some(idx) = raw.find("\r\n\r\n") {
        (&raw[..idx], &raw[idx + 4..])
    } else if let Some(idx) = raw.find("\n\n") {
        (&raw[..idx], &raw[idx + 2..])
    } else {
        (raw, "")
    }
}

fn parse_headers(raw_headers: &str) -> Vec<WebmailHeader> {
    let mut headers: Vec<WebmailHeader> = Vec::new();
    for line in raw_headers.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if (line.starts_with(' ') || line.starts_with('\t')) && !headers.is_empty() {
            if let Some(last) = headers.last_mut() {
                last.value.push(' ');
                last.value.push_str(line.trim());
            }
            continue;
        }
        if let Some((name, val)) = line.split_once(':') {
            headers.push(WebmailHeader {
                name: name.trim().to_string(),
                value: val.trim().to_string(),
            });
        }
    }
    headers
}

fn get_header(headers: &[WebmailHeader], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case(name))
        .map(|h| h.value.clone())
}

fn parse_dkim_tags(sig: &str) -> (Option<String>, Option<String>) {
    let mut domain = None;
    let mut selector = None;
    for part in sig.split(';') {
        let part = part.trim();
        if let Some((k, v)) = part.split_once('=') {
            match k.trim() {
                "d" => domain = Some(v.trim().to_string()),
                "s" => selector = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }
    (domain, selector)
}

fn decode_quoted_printable(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            if i + 2 < bytes.len() && bytes[i + 1] == b'\r' && bytes[i + 2] == b'\n' {
                i += 3;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
                continue;
            }
            if i + 2 < bytes.len() {
                if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_base64_bytes(input: &str) -> Vec<u8> {
    let mut vals: Vec<u8> = Vec::with_capacity(input.len());
    for b in input.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            _ => continue,
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity((vals.len() * 3) / 4);
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 {
            break;
        }
        let a = chunk[0];
        let b = chunk[1];
        if a == 64 || b == 64 {
            break;
        }
        out.push((a << 2) | (b >> 4));
        if chunk.len() >= 3 && chunk[2] != 64 {
            let c = chunk[2];
            out.push((b << 4) | (c >> 2));
            if chunk.len() == 4 && chunk[3] != 64 {
                let d = chunk[3];
                out.push((c << 6) | d);
            }
        }
    }
    out
}

fn decode_base64_str(input: &str) -> String {
    String::from_utf8_lossy(&decode_base64_bytes(input)).into_owned()
}

fn decode_rfc2047_words(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("=?") {
        result.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("?=") else {
            result.push_str(&rest[start..]);
            return result;
        };
        let encoded_word = &after[..end];
        let mut parts = encoded_word.splitn(3, '?');
        let _charset = parts.next();
        let encoding = parts.next().unwrap_or("");
        let payload = parts.next().unwrap_or("");
        let decoded = if encoding.eq_ignore_ascii_case("B") {
            decode_base64_str(payload)
        } else if encoding.eq_ignore_ascii_case("Q") {
            decode_quoted_printable(&payload.replace('_', " "))
        } else {
            format!("=?{encoded_word}?=")
        };
        result.push_str(&decoded);
        rest = &after[end + 2..];
    }
    result.push_str(rest);
    result
}

fn decode_body_by_cte(body: &str, cte: Option<&str>) -> String {
    match cte.unwrap_or("").trim().to_lowercase().as_str() {
        "quoted-printable" => decode_quoted_printable(body),
        "base64" => decode_base64_str(body),
        _ => body.to_string(),
    }
}

fn extract_boundary(content_type: &str) -> Option<String> {
    for part in content_type.split(';') {
        let part = part.trim();
        if let Some((k, v)) = part.split_once('=') {
            if k.trim().eq_ignore_ascii_case("boundary") {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

fn sanitize_attachment_filename(raw: &str) -> String {
    let decoded = decode_rfc2047_words(raw);
    let clean: String = decoded
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        .take(120)
        .collect();
    let trimmed = clean.trim().trim_matches('.');
    if trimmed.is_empty() {
        "attachment.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn extract_header_param(header_val: &str, key: &str) -> Option<String> {
    for part in header_val.split(';').skip(1) {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

fn extract_mime_parts(
    content_type: &str,
    cte: Option<&str>,
    disposition: Option<&str>,
    body: &str,
    attachments: &mut Vec<ParsedAttachment>,
) -> (Option<String>, Option<String>) {
    let ct_lower = content_type.to_lowercase();
    if ct_lower.starts_with("multipart/") {
        if let Some(boundary) = extract_boundary(content_type) {
            let marker = format!("--{boundary}");
            let mut text_part: Option<String> = None;
            let mut html_part: Option<String> = None;
            for section in body.split(&marker).skip(1) {
                if section.starts_with("--") {
                    break;
                }
                let trimmed = section.trim_start_matches(['\r', '\n']);
                if trimmed.is_empty() {
                    continue;
                }
                let (part_hdr_raw, part_body) = split_headers_and_body(trimmed);
                let part_headers = parse_headers(part_hdr_raw);
                let part_ct = get_header(&part_headers, "Content-Type")
                    .unwrap_or_else(|| "text/plain".to_string());
                let part_cte = get_header(&part_headers, "Content-Transfer-Encoding");
                let part_disp = get_header(&part_headers, "Content-Disposition");
                let (t, h) = extract_mime_parts(
                    &part_ct,
                    part_cte.as_deref(),
                    part_disp.as_deref(),
                    part_body,
                    attachments,
                );
                if text_part.is_none() && t.is_some() {
                    text_part = t;
                }
                if html_part.is_none() && h.is_some() {
                    html_part = h;
                }
            }
            return (text_part, html_part);
        }
    }

    let disp_lower = disposition.unwrap_or("").to_lowercase();
    let att_name = disposition
        .and_then(|d| extract_header_param(d, "filename"))
        .or_else(|| extract_header_param(content_type, "name"));

    if disp_lower.starts_with("attachment") || att_name.is_some() {
        let data = match cte.unwrap_or("").trim().to_lowercase().as_str() {
            "base64" => decode_base64_bytes(body),
            "quoted-printable" => decode_quoted_printable(body).into_bytes(),
            _ => body.as_bytes().to_vec(),
        };
        let filename = sanitize_attachment_filename(att_name.as_deref().unwrap_or("attachment.bin"));
        let mime = content_type
            .split(';')
            .next()
            .unwrap_or("application/octet-stream")
            .trim()
            .to_string();
        let idx = attachments.len();
        attachments.push(ParsedAttachment {
            info: WebmailAttachmentInfo {
                index: idx,
                filename,
                content_type: mime,
                size_bytes: data.len(),
            },
            data,
        });
        return (None, None);
    }

    let decoded = decode_body_by_cte(body, cte);
    if ct_lower.contains("text/html") {
        (None, Some(decoded))
    } else if ct_lower.contains("text/plain") || ct_lower.is_empty() {
        (Some(decoded), None)
    } else {
        (None, None)
    }
}

fn strip_html_tags_basic(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_rfc5322(raw: &str) -> ParsedEmail {
    let (raw_headers, body) = split_headers_and_body(raw);
    let headers = parse_headers(raw_headers);
    let from = decode_rfc2047_words(&get_header(&headers, "From").unwrap_or_default());
    let to = decode_rfc2047_words(&get_header(&headers, "To").unwrap_or_default());
    let cc = decode_rfc2047_words(&get_header(&headers, "Cc").unwrap_or_default());
    let subject = decode_rfc2047_words(
        &get_header(&headers, "Subject").unwrap_or_else(|| "(No Subject)".to_string()),
    );
    let date = get_header(&headers, "Date").unwrap_or_default();
    let message_id = get_header(&headers, "Message-ID").unwrap_or_default();
    let dkim_signature = get_header(&headers, "DKIM-Signature");
    let (dkim_domain, dkim_selector) = dkim_signature
        .as_deref()
        .map(parse_dkim_tags)
        .unwrap_or((None, None));

    let content_type =
        get_header(&headers, "Content-Type").unwrap_or_else(|| "text/plain".to_string());
    let cte = get_header(&headers, "Content-Transfer-Encoding");
    let disposition = get_header(&headers, "Content-Disposition");
    let mut attachments = Vec::new();
    let (text_opt, html_body) = extract_mime_parts(
        &content_type,
        cte.as_deref(),
        disposition.as_deref(),
        body,
        &mut attachments,
    );
    let text_body = text_opt.unwrap_or_else(|| {
        html_body
            .as_deref()
            .map(strip_html_tags_basic)
            .unwrap_or_else(|| body.trim().to_string())
    });

    ParsedEmail {
        headers,
        raw_headers: raw_headers.to_string(),
        from,
        to,
        cc,
        subject,
        date,
        message_id,
        text_body,
        html_body,
        dkim_signature,
        dkim_domain,
        dkim_selector,
        attachments,
    }
}

fn file_timestamp(path: &Path, parsed_date: &str) -> i64 {
    if let Ok(dt) = DateTime::parse_from_rfc2822(parsed_date.trim()) {
        return dt.timestamp();
    }
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or_else(|| Utc::now().timestamp())
}

fn make_snippet(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = collapsed.chars().take(140).collect();
    if collapsed.chars().count() > 140 {
        out.push('…');
    }
    out
}

fn format_display_date(ts: i64, header_date: &str) -> String {
    if let Some(dt) = DateTime::<Utc>::from_timestamp(ts, 0) {
        return dt.format("%Y-%m-%d %H:%M UTC").to_string();
    }
    header_date.to_string()
}

// ---------- Live Postfix SMTP Submission (`127.0.0.1:587`) + Sent Folder Writer ----------

fn has_header_injection(s: &str) -> bool {
    s.contains('\r') || s.contains('\n') || s.contains('\0')
}

fn is_valid_email_addr(addr: &str) -> bool {
    if addr.len() < 4 || addr.len() > 254 || has_header_injection(addr) {
        return false;
    }
    if addr.chars().any(|c| c.is_whitespace() || c == '<' || c == '>') {
        return false;
    }
    let Some((local, domain)) = addr.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local.len() <= 64
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

fn parse_recipients(raw: &str) -> Result<Vec<String>, (StatusCode, String)> {
    let mut out = Vec::new();
    for piece in raw.split([',', ';']) {
        let trimmed = piece.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Allow "Display Name <user@domain.tld>" or plain "user@domain.tld"
        let addr = if let (Some(l), Some(r)) = (trimmed.find('<'), trimmed.rfind('>')) {
            if r > l + 1 {
                trimmed[l + 1..r].trim()
            } else {
                trimmed
            }
        } else {
            trimmed
        }
        .to_lowercase();

        if !is_valid_email_addr(&addr) {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("Invalid recipient email address: '{trimmed}'"),
            ));
        }
        if !out.contains(&addr) {
            out.push(addr);
        }
    }
    if out.len() > 25 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Too many recipients (maximum 25 per message)".to_string(),
        ));
    }
    Ok(out)
}

fn read_smtp_response(reader: &mut BufReader<TcpStream>) -> Result<(u16, String), String> {
    let mut full = String::new();
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("SMTP read error: {e}"))?;
        if n == 0 {
            return Err("SMTP server closed connection unexpectedly".to_string());
        }
        full.push_str(&line);
        if line.len() >= 4 && &line.as_bytes()[3..4] == b" " {
            let code = line[0..3]
                .parse::<u16>()
                .map_err(|_| format!("Malformed SMTP code: {line}"))?;
            return Ok((code, full));
        }
    }
}

fn send_via_local_postfix(
    from: &str,
    recipients: &[String],
    raw_rfc5322: &str,
) -> Result<(), String> {
    if cfg!(test) {
        return Err("SMTP disabled in unit tests".to_string());
    }
    let addr: SocketAddr = "127.0.0.1:587"
        .parse()
        .map_err(|e| format!("Invalid SMTP addr: {e}"))?;
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("Postfix SMTP :587 unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(8)));

    let mut writer = stream
        .try_clone()
        .map_err(|e| format!("SMTP clone failed: {e}"))?;
    let mut reader = BufReader::new(stream);

    let (code, msg) = read_smtp_response(&mut reader)?;
    if code != 220 {
        return Err(format!("Unexpected SMTP banner ({code}): {}", msg.trim()));
    }

    write!(writer, "EHLO mail.vpanel.test\r\n").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    let (code, msg) = read_smtp_response(&mut reader)?;
    if code != 250 {
        return Err(format!("EHLO rejected ({code}): {}", msg.trim()));
    }

    write!(writer, "MAIL FROM:<{from}>\r\n").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    let (code, msg) = read_smtp_response(&mut reader)?;
    if code != 250 {
        return Err(format!("MAIL FROM rejected ({code}): {}", msg.trim()));
    }

    for rcpt in recipients {
        write!(writer, "RCPT TO:<{rcpt}>\r\n").map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
        let (code, msg) = read_smtp_response(&mut reader)?;
        if code != 250 && code != 251 {
            return Err(format!("RCPT TO <{rcpt}> rejected ({code}): {}", msg.trim()));
        }
    }

    write!(writer, "DATA\r\n").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    let (code, msg) = read_smtp_response(&mut reader)?;
    if code != 354 {
        return Err(format!("DATA rejected ({code}): {}", msg.trim()));
    }

    // RFC 5321 dot-stuffing + CRLF normalization
    for line in raw_rfc5322.split('\n') {
        let clean = line.trim_end_matches('\r');
        if clean.starts_with('.') {
            write!(writer, ".{clean}\r\n").map_err(|e| e.to_string())?;
        } else {
            write!(writer, "{clean}\r\n").map_err(|e| e.to_string())?;
        }
    }
    write!(writer, ".\r\n").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    let (code, msg) = read_smtp_response(&mut reader)?;
    if code != 250 {
        return Err(format!("Postfix refused message ({code}): {}", msg.trim()));
    }

    let _ = write!(writer, "QUIT\r\n");
    let _ = writer.flush();
    Ok(())
}

fn write_maildir_file(dir: &Path, suffix: &str, raw: &str) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| format!("mkdir {} failed: {e}", dir.display()))?;
    let now_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let rnd: u32 = OsRng.next_u32();
    let filename = format!(
        "{}.M{:06}P{}R{:08x}.vpanel{suffix}",
        now_ns.as_secs(),
        now_ns.subsec_micros(),
        std::process::id(),
        rnd
    );
    let path = dir.join(&filename);
    fs::write(&path, raw.as_bytes()).map_err(|e| format!("write maildir file failed: {e}"))?;
    if let Some((uid, gid)) = lookup_vmail_uid_gid() {
        let _ = chown(&path, Some(uid), Some(gid));
    }
    Ok(filename)
}

// ---------- Axum Handlers ----------

pub async fn list_messages_handler(
    State(state): State<AppState>,
    Query(q): Query<ListMessagesQuery>,
) -> (StatusCode, Json<Value>) {
    let mb = match resolve_mailbox(&state, &q.mailbox) {
        Ok(m) => m,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let folder = match normalize_folder(q.folder.as_deref()) {
        Ok(f) => f,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let maildir_root = maildir_root_for(&state.data_dir, &mb);
    ensure_maildir_structure(&maildir_root);
    let counts = compute_folder_counts(&maildir_root);
    let folder_dir = folder_dir_for(&maildir_root, folder);
    let filter_q = q.q.as_deref().map(|s| s.trim().to_lowercase()).unwrap_or_default();

    let mut messages: Vec<WebmailMessageSummary> = Vec::new();
    for (sub, in_new) in [("new", true), ("cur", false)] {
        let Ok(entries) = fs::read_dir(folder_dir.join(sub)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let raw_bytes = match fs::read(&path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let capped = if raw_bytes.len() > MAX_MESSAGE_BYTES {
                &raw_bytes[..MAX_MESSAGE_BYTES]
            } else {
                &raw_bytes[..]
            };
            let raw_str = String::from_utf8_lossy(capped);
            let parsed = parse_rfc5322(&raw_str);
            let ts = file_timestamp(&path, &parsed.date);
            let snippet = make_snippet(&parsed.text_body);

            if !filter_q.is_empty() {
                let hay = format!(
                    "{} {} {} {}",
                    parsed.from, parsed.to, parsed.subject, snippet
                )
                .to_lowercase();
                if !hay.contains(&filter_q) {
                    continue;
                }
            }

            messages.push(WebmailMessageSummary {
                id: maildir_base_id(&name),
                folder: folder.to_string(),
                from: parsed.from,
                to: parsed.to,
                cc: parsed.cc,
                subject: parsed.subject,
                date: format_display_date(ts, &parsed.date),
                timestamp: ts,
                snippet,
                unread: is_unread_entry(in_new, &name),
                has_dkim: parsed.dkim_signature.is_some(),
                dkim_domain: parsed.dkim_domain,
                dkim_selector: parsed.dkim_selector,
                attachment_count: parsed.attachments.len(),
                size_bytes,
            });
        }
    }

    messages.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| b.id.cmp(&a.id)));

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "mailbox": mb.address,
            "folder": folder,
            "counts": counts,
            "messages": messages,
        })),
    )
}

pub async fn get_message_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(q): Query<MessageFolderQuery>,
) -> (StatusCode, Json<Value>) {
    let msg_id = match safe_msg_id(&id) {
        Ok(v) => v,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let mb = match resolve_mailbox(&state, &q.mailbox) {
        Ok(m) => m,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let folder = match normalize_folder(q.folder.as_deref()) {
        Ok(f) => f,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let maildir_root = maildir_root_for(&state.data_dir, &mb);
    ensure_maildir_structure(&maildir_root);
    let folder_dir = folder_dir_for(&maildir_root, folder);

    let Some((path, in_new, filename)) = find_message_file(&folder_dir, &msg_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Message not found in this folder" })),
        );
    };

    // Opening a message marks it as Read (`:2,S`) so Dovecot IMAP & Webmail stay in sync
    let final_path = if is_unread_entry(in_new, &filename) {
        set_message_seen_state(&folder_dir, &path, in_new, &filename, true)
    } else {
        path
    };

    let size_bytes = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
    let raw_bytes = match fs::read(&final_path) {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Failed to read message: {e}") })),
            )
        }
    };
    let capped = if raw_bytes.len() > MAX_MESSAGE_BYTES {
        &raw_bytes[..MAX_MESSAGE_BYTES]
    } else {
        &raw_bytes[..]
    };
    let raw_str = String::from_utf8_lossy(capped);
    let parsed = parse_rfc5322(&raw_str);
    let ts = file_timestamp(&final_path, &parsed.date);

    let detail = WebmailMessageDetail {
        id: maildir_base_id(&filename),
        folder: folder.to_string(),
        from: parsed.from,
        to: parsed.to,
        cc: parsed.cc,
        subject: parsed.subject,
        date: format_display_date(ts, &parsed.date),
        timestamp: ts,
        message_id: parsed.message_id,
        text_body: parsed.text_body,
        html_body: parsed.html_body,
        unread: false,
        has_dkim: parsed.dkim_signature.is_some(),
        dkim_signature: parsed.dkim_signature,
        dkim_domain: parsed.dkim_domain,
        dkim_selector: parsed.dkim_selector,
        headers: parsed.headers,
        raw_headers: parsed.raw_headers,
        attachments: parsed.attachments.into_iter().map(|a| a.info).collect(),
        size_bytes,
    };

    let counts = compute_folder_counts(&maildir_root);
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "counts": counts,
            "message": detail,
        })),
    )
}

pub async fn download_attachment_handler(
    State(state): State<AppState>,
    AxumPath((id, index)): AxumPath<(String, usize)>,
    Query(q): Query<MessageFolderQuery>,
) -> Response {
    let msg_id = match safe_msg_id(&id) {
        Ok(v) => v,
        Err((code, msg)) => {
            return Response::builder()
                .status(code)
                .body(Body::from(msg))
                .unwrap()
        }
    };
    let mb = match resolve_mailbox(&state, &q.mailbox) {
        Ok(m) => m,
        Err((code, msg)) => {
            return Response::builder()
                .status(code)
                .body(Body::from(msg))
                .unwrap()
        }
    };
    let folder = match normalize_folder(q.folder.as_deref()) {
        Ok(f) => f,
        Err((code, msg)) => {
            return Response::builder()
                .status(code)
                .body(Body::from(msg))
                .unwrap()
        }
    };

    let maildir_root = maildir_root_for(&state.data_dir, &mb);
    let folder_dir = folder_dir_for(&maildir_root, folder);
    let Some((path, _, _)) = find_message_file(&folder_dir, &msg_id) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("Message not found"))
            .unwrap();
    };
    let Ok(raw_bytes) = fs::read(&path) else {
        return Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Body::from("Failed reading message"))
            .unwrap();
    };
    let parsed = parse_rfc5322(&String::from_utf8_lossy(&raw_bytes));
    let Some(att) = parsed.attachments.into_iter().nth(index) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("Attachment not found"))
            .unwrap();
    };

    let safe_name = sanitize_attachment_filename(&att.info.filename);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{safe_name}\""),
        )
        .body(Body::from(att.data))
        .unwrap()
}

pub async fn mark_message_read_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<MarkReadRequest>,
) -> (StatusCode, Json<Value>) {
    let msg_id = match safe_msg_id(&id) {
        Ok(v) => v,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let mb = match resolve_mailbox(&state, &req.mailbox) {
        Ok(m) => m,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let folder = match normalize_folder(req.folder.as_deref()) {
        Ok(f) => f,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let maildir_root = maildir_root_for(&state.data_dir, &mb);
    let folder_dir = folder_dir_for(&maildir_root, folder);
    let Some((path, in_new, filename)) = find_message_file(&folder_dir, &msg_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Message not found" })),
        );
    };

    let _ = set_message_seen_state(&folder_dir, &path, in_new, &filename, !req.unread);
    let counts = compute_folder_counts(&maildir_root);
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "unread": req.unread,
            "counts": counts,
        })),
    )
}

pub async fn delete_message_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(q): Query<MessageFolderQuery>,
) -> (StatusCode, Json<Value>) {
    let msg_id = match safe_msg_id(&id) {
        Ok(v) => v,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let mb = match resolve_mailbox(&state, &q.mailbox) {
        Ok(m) => m,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let folder = match normalize_folder(q.folder.as_deref()) {
        Ok(f) => f,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };

    let maildir_root = maildir_root_for(&state.data_dir, &mb);
    ensure_maildir_structure(&maildir_root);
    let folder_dir = folder_dir_for(&maildir_root, folder);
    let Some((path, _, filename)) = find_message_file(&folder_dir, &msg_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Message not found" })),
        );
    };

    let action = if folder == "trash" {
        if let Err(e) = fs::remove_file(&path) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Failed to delete message: {e}") })),
            );
        }
        "permanently deleted"
    } else {
        let base = maildir_base_id(&filename);
        let dest = folder_dir_for(&maildir_root, "trash")
            .join("cur")
            .join(format!("{base}:2,S"));
        if let Err(e) = fs::rename(&path, &dest) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": format!("Failed to move message to Trash: {e}") })),
            );
        }
        if let Some((uid, gid)) = lookup_vmail_uid_gid() {
            let _ = chown(&dest, Some(uid), Some(gid));
        }
        "moved to Trash"
    };

    let counts = compute_folder_counts(&maildir_root);
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "counts": counts,
            "message": format!("Message {action}"),
        })),
    )
}

pub async fn send_message_handler(
    State(state): State<AppState>,
    Json(req): Json<SendWebmailRequest>,
) -> (StatusCode, Json<Value>) {
    let sender = match resolve_mailbox(&state, &req.from) {
        Ok(m) => m,
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    if sender.status != "active" {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "message": format!("Mailbox '{}' is suspended", sender.address) })),
        );
    }

    let to_list = match parse_recipients(&req.to) {
        Ok(v) if !v.is_empty() => v,
        Ok(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "At least one recipient (To) is required" })),
            )
        }
        Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
    };
    let cc_list = match req.cc.as_deref() {
        Some(raw) if !raw.trim().is_empty() => match parse_recipients(raw) {
            Ok(v) => v,
            Err((code, msg)) => return (code, Json(json!({ "ok": false, "message": msg }))),
        },
        _ => Vec::new(),
    };

    let subject = req.subject.trim();
    if subject.is_empty() || subject.len() > 500 || has_header_injection(subject) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Subject is required and must be a single line" })),
        );
    }
    if req.body.len() > MAX_MESSAGE_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "ok": false, "message": "Message body exceeds 2 MB limit" })),
        );
    }
    let in_reply_to = req
        .in_reply_to
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !has_header_injection(s));

    let mut all_rcpts = to_list.clone();
    for c in &cc_list {
        if !all_rcpts.contains(c) {
            all_rcpts.push(c.clone());
        }
    }

    let rnd: u64 = OsRng.next_u64();
    let msg_id = format!("<{}.{rnd:016x}@{}>", Utc::now().timestamp_millis(), sender.domain);
    let rfc_date = Utc::now().to_rfc2822();

    let mut raw = String::new();
    raw.push_str(&format!("Date: {rfc_date}\r\n"));
    raw.push_str(&format!("Message-ID: {msg_id}\r\n"));
    raw.push_str(&format!("From: {}\r\n", sender.address));
    raw.push_str(&format!("To: {}\r\n", to_list.join(", ")));
    if !cc_list.is_empty() {
        raw.push_str(&format!("Cc: {}\r\n", cc_list.join(", ")));
    }
    raw.push_str(&format!("Subject: {subject}\r\n"));
    if let Some(reply) = in_reply_to {
        raw.push_str(&format!("In-Reply-To: {reply}\r\n"));
        raw.push_str(&format!("References: {reply}\r\n"));
    }
    if req.attachments.len() > MAX_ATTACHMENTS_PER_MSG {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": format!("Maximum {MAX_ATTACHMENTS_PER_MSG} attachments per message") })),
        );
    }

    let mut total_att_bytes = 0usize;
    let mut prepared_atts: Vec<(String, String, String)> = Vec::new();
    for att in &req.attachments {
        let safe_name = sanitize_attachment_filename(&att.filename);
        let b64_clean: String = att
            .data_base64
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
            .collect();
        let approx_bytes = (b64_clean.len() * 3) / 4;
        if approx_bytes > MAX_SINGLE_ATTACHMENT_BYTES {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({ "ok": false, "message": format!("Attachment '{safe_name}' exceeds 5 MB limit") })),
            );
        }
        total_att_bytes += approx_bytes;
        if total_att_bytes > 10 * 1024 * 1024 {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({ "ok": false, "message": "Total attachment size exceeds 10 MB limit" })),
            );
        }
        let ct = att
            .content_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !has_header_injection(s) && s.contains('/'))
            .unwrap_or("application/octet-stream")
            .to_string();
        prepared_atts.push((safe_name, ct, b64_clean));
    }

    raw.push_str("MIME-Version: 1.0\r\n");
    if prepared_atts.is_empty() {
        raw.push_str("Content-Type: text/plain; charset=UTF-8\r\n");
        raw.push_str("Content-Transfer-Encoding: 8bit\r\n");
        raw.push_str("\r\n");
        for line in req.body.split('\n') {
            raw.push_str(line.trim_end_matches('\r'));
            raw.push_str("\r\n");
        }
    } else {
        let boundary = format!("vpanel-mime-{rnd:016x}");
        raw.push_str(&format!(
            "Content-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n"
        ));
        raw.push_str(&format!("--{boundary}\r\n"));
        raw.push_str("Content-Type: text/plain; charset=UTF-8\r\n");
        raw.push_str("Content-Transfer-Encoding: 8bit\r\n\r\n");
        for line in req.body.split('\n') {
            raw.push_str(line.trim_end_matches('\r'));
            raw.push_str("\r\n");
        }
        for (fname, ct, b64) in &prepared_atts {
            raw.push_str(&format!("--{boundary}\r\n"));
            raw.push_str(&format!("Content-Type: {ct}; name=\"{fname}\"\r\n"));
            raw.push_str("Content-Transfer-Encoding: base64\r\n");
            raw.push_str(&format!(
                "Content-Disposition: attachment; filename=\"{fname}\"\r\n\r\n"
            ));
            for chunk in b64.as_bytes().chunks(76) {
                raw.push_str(&String::from_utf8_lossy(chunk));
                raw.push_str("\r\n");
            }
        }
        raw.push_str(&format!("--{boundary}--\r\n"));
    }

    // Attempt live delivery via local Postfix SMTP Submission (:587 -> OpenDKIM + LMTP/SMTP)
    let delivery_mode = match send_via_local_postfix(&sender.address, &all_rcpts, &raw) {
        Ok(()) => "postfix-smtp",
        Err(smtp_err) => {
            // Fallback for offline/unit-test environments without Postfix daemon:
            // deliver directly to local recipients' Maildir/new if all recipients are local.
            let local_targets: Vec<MailMailbox> = {
                let Ok(guard) = state.inner.read() else {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({ "ok": false, "message": "Lock poisoned" })),
                    );
                };
                all_rcpts
                    .iter()
                    .filter_map(|r| {
                        guard
                            .mailboxes
                            .iter()
                            .find(|m| m.status == "active" && m.address.eq_ignore_ascii_case(r))
                            .cloned()
                    })
                    .collect()
            };
            if local_targets.len() != all_rcpts.len() {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({
                        "ok": false,
                        "message": format!("SMTP delivery failed: {smtp_err}")
                    })),
                );
            }
            for target in &local_targets {
                let target_root = maildir_root_for(&state.data_dir, target);
                ensure_maildir_structure(&target_root);
                if let Err(e) = write_maildir_file(&target_root.join("new"), "", &raw) {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({ "ok": false, "message": e })),
                    );
                }
            }
            "local-maildir"
        }
    };

    // Save copy into sender's `.Sent/cur` (marked Seen)
    let sender_root = maildir_root_for(&state.data_dir, &sender);
    ensure_maildir_structure(&sender_root);
    let _ = write_maildir_file(
        &folder_dir_for(&sender_root, "sent").join("cur"),
        ":2,S",
        &raw,
    );

    if let Ok(mut guard) = state.inner.write() {
        guard.sent24h = guard.sent24h.saturating_add(1);
        AppState::push_log(
            &mut guard,
            "postfix",
            "info",
            format!(
                "Webmail sent {} -> {} (subject='{}', mode={delivery_mode})",
                sender.address,
                all_rcpts.join(", "),
                subject
            ),
        );
        let _ = state.persist_state(&guard);
    }

    let counts = compute_folder_counts(&sender_root);
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "messageId": msg_id,
            "deliveryMode": delivery_mode,
            "counts": counts,
            "message": if delivery_mode == "postfix-smtp" {
                format!("Sent via Postfix SMTP + OpenDKIM to {}", all_rcpts.join(", "))
            } else {
                format!("Delivered locally to {}", all_rcpts.join(", "))
            }
        })),
    )
}
