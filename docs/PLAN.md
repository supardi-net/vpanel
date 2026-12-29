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
| **Phase 4** | Official Live Sidecar Plugins (`vpanel-plugin-nginx`, `vpanel-plugin-docker`, `vpanel-plugin-postgres`, `vpanel-plugin-backup`, `vpanel-plugin-mail`, `vpanel-plugin-dns`) + Enterprise Ops (Live Linux Security Audit, SQLite Alerts/SMTP Mailer, Signed HMAC Deploy Webhooks) | `v0.4.0`–`v0.5.0` | Completed (6/6 Official Sidecars Live) |
| **Phase 5** | Remaining Official Sidecars, Security Hardening, mTLS Auto-Enroll, Auto-Update & Production Release | `v1.0.0` | Planned |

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

### Official Plugin Sidecars (6/6 Live — Phase 4 Complete!)
1. [x] **`vpanel-plugin-nginx`** (`crates/vpanel-plugin-nginx`) — Real Nginx vhosts (`static`, `reverse-proxy`, `load-balancer`), TLS 1.3 + HTTP/2 + HSTS + 301 Force HTTPS, WAF bad-bot blocking, `nginx -t` + auto-revert, and zero-downtime `nginx -s reload`.
2. [x] **`vpanel-plugin-docker`** (`crates/vpanel-plugin-docker`) — Direct `/var/run/docker.sock` HTTP/1.1 Unix socket client (containers, stacks, images, volumes, hardened deploy, Self-Protection Guard `403`, multiplexed logs decoder, prune, and CIS Image Security Audit).
3. [x] **`vpanel-plugin-postgres`** (`crates/vpanel-plugin-postgres`) — Real PostgreSQL management via Unix Domain Socket (databases, extensions `uuid-ossp`/`pg_trgm`, SCRAM-SHA-256 roles, Self-Protection Guard `403`, real `pg_dump` backups, `pg_hba.conf`, & `99-vpanel-tuning.conf` + `pg_reload_conf()`).
4. [x] **`vpanel-plugin-backup`** (`crates/vpanel-plugin-backup`) — Real client-side encrypted incremental backups via `restic` (Local Vault, Cloudflare R2, Amazon S3, Backblaze B2, SFTP), `0600` vault key & credentials, Self-Protection Guard `403`, safe sandbox restore, `restic check`, and `restic forget --prune`.
5. [x] **`vpanel-plugin-mail`** (`crates/vpanel-plugin-mail`) — Real Mail Server Suite over Unix Domain Socket (OpenSSL RSA-2048/4096 DKIM keypair generator + active OpenDKIM signing milter `:8891`, Anti-PBL Submission Header Privacy, Mail-Tester 10/10 Deliverability Readiness Audit, Postfix virtual maps, Dovecot Argon2id virtual users + Maildir + LMTP/IMAP, Rspamd policies, and live `postqueue -j`).
6. [x] **`vpanel-plugin-dns`** (`crates/vpanel-plugin-dns`) — Real Authoritative DNS Server over Unix Domain Socket (RFC 1035 zone files, `named-checkzone` validation + auto-revert, live BIND9 `named`/`rndc` reload on `:5353`, genuine OpenSSL ECDSA P-256 & Ed25519 DNSSEC KSK `0600` + RFC 4034 Key Tag & SHA-256 DS record generator, AXFR allowlists, Self-Protection Guard `403`, and live `dig` query verification).
