# Development Roadmap & Plan — vPanel

> **English** | [Bahasa Indonesia](id/PLAN.md)

This document outlines the phased development of **vPanel** from a standalone SvelteKit WebUI to a production-ready Micro-Core Rust + Signed Plugin VPS Control Panel.

---

## Phase Overview

| Phase | Primary Focus | Target Version | Status |
| --- | --- | --- | --- |
| **Phase 1 & 1.5** | Complete Enterprise WebUI (Core + 11 Plugin Workspaces + Security Center + Customer Portal) | `v0.1.x` | Completed |
| **Phase 2A** | Cargo Workspace (`vpanel-core`, Dual-Port `vpaneld` + `rust-embed`, Headless 0 KB UI `vpanel-agent`) + Live `sysinfo` Metrics REST/WS | `v0.2.0-alpha.1` | Completed |
| **Phase 2B** | Real Linux Core APIs (Argon2id/TOTP + `HttpOnly` Cookie, PTY Terminal, Systemd, SafeFs, Firewall, Cron, Multi-Node Fleet Proxy, SQLite Persistence) | `v0.2.0` | Completed |
| **Phase 3** | Signed `.vpkg` Plugin Engine (Ed25519 + SHA-256), Permission Diff Guard, Atomic Symlink Update & 1-Click Rollback, Immutable UI Asset Server | `v0.3.0` | Completed |
| **Phase 4** | 12 Official Live Sidecar Plugins (`nginx`, `docker`, `postgres`, `backup`, `mail`, `dns`, `fail2ban`, `redis`, `mariadb`, `php`, `uptime`, `git-apps`) + Enterprise Ops (Live Linux Security Audit, Alert Watchdog, 30d Time-Series, ACME v2, Adminer-lite SQL Browser) | `v0.4.0`–`v0.5.0` | Completed (12/12 Official Sidecars Live) |
| **Phase 5** | 5-Layer Security Hardening, Customer Portal `:2083` Full Parity, Multi-Node 1-Click mTLS Auto-Enroll CA, Verified SHA-256 Self-Update + Atomic Rollback | `v0.5.0` | Completed |
| **Phase 6** | Remote Signed Plugin Registry, Production Mail+CalDAV/CardDAV Auto-Discovery, Real WebAuthn Passkeys, `/account` Security Page, Real OpenSSH Hardening & Per-Plugin Docs | `v0.6.0`–`v0.7.1` | Completed |
| **Phase 7** | Non-Root Plugin Sidecar Isolation (`User=vpanel-*`), Systemd Sandboxing, CI `cargo audit` & Full i18n Coverage | `v0.8.0` | Planned |

---

## Phase 1 & 1.5: Enterprise WebUI & Plugin UX (`v0.1.x` — Completed)

Goal: Deliver a modern, accessible, and complete enterprise UX before backend integration so every API contract and plugin workflow is solid from day one.

- [x] Monorepo setup & documentation (`README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/*`)
- [x] SvelteKit (Svelte 5 Runes), Tailwind CSS v4 (`light-dark()` semantic tokens), `@sveltejs/adapter-static`
- [x] Typed API contracts & reactive multi-server store (`web/src/lib/api/`, `web/src/lib/stores/`)
- [x] App Shell: Collapsible mini icon-rail Sidebar + Server Switcher, Topbar + Account Menu + Logout Confirmation, Command Palette (`Ctrl+K`), Loading Skeletons, accessible `<dialog>` Modals & Toast Region
- [x] Core pages: Dashboard + Plugin Widgets, Plugin Marketplace, Web Terminal, Services + OS CVE Updates, File Manager (`chmod`/Upload/Download + SFTP/FTPS Chroot), Cron Jobs + Logs, Users/SSH + Sessions/API Tokens, Firewall + Anti-Lockout Guard, Security Center (`/security`), Immutable Audit Logs (`/audit`), Multi-Server Fleet (`/servers`), Categorized Settings (`/settings/*`)
- [x] Dual-port Admin Login (`/login`) & Isolated Customer Hosting Portal (`/portal/login`, `/portal`)
- [x] Dedicated enterprise workspaces for all **11 plugins** (Nginx Proxy, Docker & Compose + Trivy CVE, Mail Server + Webmail SSO, PostgreSQL Studio, MariaDB Studio, PHP & WordPress Toolkit, Multi-Tenant WHM Hosting, PowerDNS, S3/R2 Backup, Redis Cache, Fail2Ban Shield)
- [x] Type-safe bilingual i18n (**English default** + Bahasa Indonesia)
- [x] Automated UI test suite: `pnpm check`, Vitest (`pnpm test`), Playwright E2E (`pnpm test:e2e`), and static build (`pnpm build`)

---

## Phase 2: Rust Core Daemon & Headless Node Agent (`v0.2.0` — Completed)

Goal: Build two ultra-lightweight Rust binaries:
- **`vpaneld`** (Control Plane with optional `rust-embed` UI, `--headless` flag, dual-port `:8443`/`:2083` isolation, and bundled SQLite state).
- **`vpanel-agent`** (Headless Target VPS Agent with **0 KB WebUI** and Bearer token authentication on `:9443`).

- [x] Cargo Workspace (`Cargo.toml`, `crates/vpanel-core`, `crates/vpaneld`, `crates/vpanel-agent`) with `profile.release` (`opt-level = "z"`, LTO, `strip = true`)
- [x] Live `sysinfo` telemetry (`GET /api/v1/health`, `/system/summary`, `/system/metrics`, `WS /ws/v1/system/metrics`)
- [x] Argon2id password auth + RFC 6238 6-digit 2FA TOTP + HMAC-signed `HttpOnly` session cookie
- [x] Real Linux PTY WebSocket Terminal (`portable-pty` on `/ws/v1/terminal`)
- [x] Systemd (`systemctl`/`journalctl`), Sandboxed `SafeFs`, `ufw`/`nftables` (+ Anti-Lockout Guard), and validated `crontab` APIs
- [x] Multi-Node Fleet Proxy (`/api/v1/fleet/nodes/{id}/proxy/*`) & SQLite persistence (`fleet_nodes`, `audit_logs`)
- [x] 3-Node Local Docker Sandbox Lab (`docker-compose.sandbox.yml`, `scripts/demo-docker.sh`, `scripts/test-sandbox.sh`) + Local Wildcard `*.test` & `mkcert` TLS 1.3 helper (`scripts/setup-local-tld.sh`)

---

## Phase 3: Signed `.vpkg` Plugin Engine (`v0.3.0` — Completed)

- [x] `plugin.toml` manifest (`sdk_api = 1`) + **SHA-256** & **Ed25519** cryptographic verification (`ed25519-dalek`) with anti-zip-slip protection
- [x] **Permission Diff Guard** (`HTTP 409 Conflict` when updates request new paths/ports/systemd units without explicit approval) + Semver anti-downgrade
- [x] **Atomic Symlink Releases & 1-Click Rollback** (`installed/<id>/releases/<ver>/`, atomic `current` symlink)
- [x] **Versioned Immutable UI Asset Server** (`/api/v1/plugins/{id}/assets/{ver}/{*path}`)
- [x] **Unix Domain Socket Sidecar Supervisor & HTTP/1.1 IPC Proxy** (`ANY /api/v1/plugins/{id}/proxy/{*rest}` — local & proxied across remote agents)

---

## Phase 4: Official Sidecar Plugins & Live Enterprise Ops (`v0.4.0`–`v0.5.0` — Completed)

### Enterprise Ops (Completed)
- [x] **Real Linux Security Center Audit (`/api/v1/security/*`)**: Probes `/etc/ssh/sshd_config`, `/proc/sys/net/ipv4/*`, `unattended-upgrades`, and TOTP status across Control Plane & headless agents, with persisted policy + 1-click CIS baseline.
- [x] **SQLite Alert Channels & System Outbound SMTP Mailer (`/api/v1/alerts/*`, `/api/v1/mailer*`)**: Persisted channels (Telegram, WhatsApp WAHA/Meta/Fonnte, Discord, Slack, Email, SIEM) with real HTTP test dispatch + real TCP/SMTP `EHLO` handshake probe.
- [x] **Signed Inbound CI/CD Deploy Webhooks (`/api/v1/webhooks/deploy/*`)**: Constant-time **HMAC-SHA256 `X-Hub-Signature-256`** verification, SQLite delivery logs, cryptographic secret rotation, and live sidecar execution (Nginx reload / Docker restart).

### Official Plugin Sidecars (12/12 Live — Phase 4 Complete!)
1. [x] **`vpanel-plugin-nginx`** (`crates/vpanel-plugin-nginx`) — Real Nginx vhosts (`static`, `reverse-proxy`, `load-balancer`), TLS 1.3 + HTTP/2 + HSTS + 301 Force HTTPS, WAF bad-bot blocking, Basic Auth, Redirects, **Production ACME v2 Auto-SSL** (HTTP-01 webroot, Cloudflare DNS-01 wildcard, 12h auto-renew), `nginx -t` + auto-revert, and zero-downtime `nginx -s reload`.
2. [x] **`vpanel-plugin-docker`** (`crates/vpanel-plugin-docker`) — Direct `/var/run/docker.sock` HTTP/1.1 Unix socket client (containers, Compose Stack YAML, images, volumes, hardened deploy, Self-Protection Guard `403`, multiplexed logs decoder, prune, and CIS Image Security Audit).
3. [x] **`vpanel-plugin-postgres`** (`crates/vpanel-plugin-postgres`) — Real PostgreSQL management via Unix Domain Socket (databases, extensions `uuid-ossp`/`pg_trgm`, SCRAM-SHA-256 roles, Self-Protection Guard `403`, real `pg_dump`/`pg_restore`, `pg_hba.conf`, `99-vpanel-tuning.conf`, and **Adminer-lite Table Browser, Schema Inspector, SQL Runner & `.sql` Import**).
4. [x] **`vpanel-plugin-backup`** (`crates/vpanel-plugin-backup`) — Real client-side encrypted incremental backups via `restic` (Local Vault, Cloudflare R2, Amazon S3, Backblaze B2, SFTP), `0600` vault key & credentials, Self-Protection Guard `403`, safe sandbox restore, `restic check`, and `restic forget --prune`.
5. [x] **`vpanel-plugin-mail`** (`crates/vpanel-plugin-mail`) — Real Mail Server Suite over Unix Domain Socket (OpenSSL RSA-2048/4096 DKIM + OpenDKIM milter `:8891`, Mail-Tester 10/10 Readiness Audit, Postfix virtual maps, Dovecot Argon2id + **Zero-Access `mail_crypt` EC P-256**, Sieve/OOO, Rspamd, live `postqueue -j`, and standalone Zero-Trust `/webmail`).
6. [x] **`vpanel-plugin-dns`** (`crates/vpanel-plugin-dns`) — Real Authoritative DNS Server over Unix Domain Socket (RFC 1035 zone files, `named-checkzone` + auto-revert, live BIND9 `named`/`rndc` reload, OpenSSL ECDSA P-256 DNSSEC KSK `0600` + DS records, AXFR allowlists, Self-Protection Guard `403`, and live `dig` query tester).
7. [x] **`vpanel-plugin-fail2ban`** (`crates/vpanel-plugin-fail2ban`) — Real `fail2ban-client` jails, IP ban/unban, allowlist & loopback guard.
8. [x] **`vpanel-plugin-redis`** (`crates/vpanel-plugin-redis`) — Native RESP2 client to `redis-server`, `INFO`/`SLOWLOG`, `CONFIG SET`, Redis 7 ACLs & `default` guard.
9. [x] **`vpanel-plugin-mariadb`** (`crates/vpanel-plugin-mariadb`) — Real MariaDB/MySQL Studio (`mariadb`/`mariadb-dump`, least-privilege grants, InnoDB tuning, system schema/root guard, and **Adminer-lite Table Browser, Schema Inspector, SQL Runner & `.sql` Import**).
10. [x] **`vpanel-plugin-php`** (`crates/vpanel-plugin-php`) — Multi-version PHP-FPM, Nginx FastCGI vhosts, WordPress/Laravel 1-click provisioning, staging clone/push & OPcache flush.
11. [x] **`vpanel-plugin-uptime`** (`crates/vpanel-plugin-uptime`) — Standalone Uptime Kuma-lite HTTP/HTTPS & TCP monitor for any external/internal endpoint, heartbeat timeline, 24h/7d/30d uptime %, latency graphs & Telegram/Discord/Slack/Webhook alerts.
12. [x] **`vpanel-plugin-git-apps`** (`crates/vpanel-plugin-git-apps`) — Zero-Dockerfile Git Deploy & App Manager (Node.js/Next.js/SvelteKit/Python/Go/Static) with Ed25519 SSH deploy keys (`0600`), `.env` editor (`0600`), live build logs, systemd + Nginx TLS 1.3 vhost, and HMAC-SHA256 auto-redeploy webhook.

---

## Phase 5: Production Security, Multi-Tenant Parity, Fleet mTLS & Self-Update (`v0.5.0` — Completed)

- [x] **5-Layer Security Hardening**: Per-IP Argon2id DoS rate limiter (`HTTP 429`), strict Same-Origin CORS + Anti-CSRF/CSWSH Origin Guard, defense-in-depth headers, native `rustls` TLS/mTLS, and tightened per-tenant PHP-FPM/systemd sandboxing.
- [x] **Daily Admin Operations**: Real-time Alert Watchdog (CPU/RAM/Disk/SSL), 24h/7d/30d SQLite Time-Series metrics & per-tenant quota graphs, full Binary/Archive/Rename/Move/Copy/Bulk File Manager, and Live Log Viewer & Top Processes Manager.
- [x] **Customer Portal (`:2083`) Live Feature Parity**: Tenant-scoped MariaDB Table Browser & SQL Runner (with SQL Isolation Guard `403`), full sandboxed File Manager (`mkdir`, `rename`, binary `upload`, `download`, anti-zip-slip `extract`), and per-domain live X.509 SSL status & Auto-SSL trigger.
- [x] **Multi-Node Fleet 1-Click Join & Internal mTLS CA**: ECDSA P-256 Control Plane CA, 15-minute single-use join tokens, public rate-limited `POST /api/v1/fleet/enroll`, and `--join` / `--join-token` auto-provisioning in `scripts/install.sh`.
- [x] **Panel Self-Update Engine**: Verified SHA-256 (`SHA256SUMS.txt`) release checks, dry-run verification, POSIX atomic binary swap, 15-second healthcheck auto-rollback watchdog, and `/settings/updates` UI.

---

## Phase 6: Production Polish, Passkeys, CalDAV/CardDAV & Real OpenSSH Hardening (`v0.6.0`–`v0.7.1` — Completed)

- [x] **Remote Signed Plugin Registry (`v0.6.0`)**: Ed25519-signed remote catalog (`registry/index.json`), live sync API (`/api/v1/plugins/registry/sync`), and Marketplace Sync UI.
- [x] **Mail <-> DNS Auto-Sync & Multi-Domain Auto-Discovery (`v0.6.1`–`v0.6.3`)**: 1-click Auto-Sync from Mail Server Suite to BIND9 DNS, Cloudflare/BIND `.txt` export, RFC 1035 BIND Zone Importer, Primary/Shared Mail Hostname detection, RFC 6186 SRV (`_imaps`, `_submissions`, `_submission`), wildcard Mozilla/Hyperbox Autoconfig XML, and Universal OS Daemon Prerequisite Detector across all 10 OS-backed plugins.
- [x] **Enterprise CalDAV & CardDAV (`v0.7.0`)**: 1-line Radicale provisioner (`setup-stack.sh --caldav`) with zero-duplication Dovecot IMAP auth bridge, Nginx HTTPS `/dav/` proxy, RFC 6764 SRV/TXT discovery (`_caldavs._tcp`, `_carddavs._tcp`), and Dovecot RFC 6154 `Archive` auto-subscribe (`v0.7.1`).
- [x] **Real WebAuthn Passkeys & `/account` Security Page (`v0.7.0`–`v0.7.1`)**: `webauthn-rs` (statically vendored OpenSSL) + SQLite `admin_passkeys`, dynamic `Origin`/`Host` RP resolution, dedicated `/account` page (Profile, Passkeys, 2FA QR, Active Sessions), and clean zero-clutter `/login` & `/portal/login` screens.
- [x] **Real OpenSSH Hardening & Mail Header Privacy (`v0.7.0`–`v0.7.1`)**: `00-vpanel-hardening.conf` (`PasswordAuthentication no`, `PermitRootLogin prohibit-password`) with Anti-Lockout Guard & live `sshd -T` audit, Postfix `subcleanup` Anti-`RCVD_IN_PBL`, Fail2Ban mail jails, and complete 12-plugin docs (`docs/plugins/`).

---

## Phase 7: Least-Privilege Sidecar Isolation, Supply-Chain Audits & Full i18n (`v0.8.0` — Planned)

- [ ] **Non-Root Plugin Sidecar Isolation (`User=vpanel-*`)**:
  - Run plugin sidecars that do not require `root` (e.g. `uptime-monitor`, `redis-cache`, `git-apps`, `postgres-db`, `mariadb-db`, `s3-backup`, and worker parts of `mail-suite`) under dedicated unprivileged Linux users (`vpanel-<plugin>`) with least-privilege Unix socket & directory ACLs, so a vulnerability in a single plugin cannot escalate directly to `root`.
- [ ] **Systemd Unit Sandboxing for `vpaneld.service`**:
  - Apply `PrivateTmp=yes`, `ProtectKernelModules=yes`, `ProtectKernelTunables=yes`, and scoped filesystem write paths while preserving host management capabilities.
- [ ] **Automated Supply-Chain Security Audits in CI**:
  - Add `cargo audit` and `pnpm audit` checks to `.github/workflows/ci.yml` to catch vulnerable Rust/JS dependencies before release.
- [ ] **Full Bilingual i18n Coverage (`en` / `id`)**:
  - Complete translation keys for `/login`, `/portal/login`, `/account`, `/webmail`, and all 12 plugin workspaces plus a quick language switcher.
