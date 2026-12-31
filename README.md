<div align="center">
  <img src="web/static/favicon.svg" alt="vPanel Logo" width="92" height="92" />
  <h1>vPanel</h1>
  <p><strong>Ultra-Lightweight Modular Rust VPS Control Panel &amp; Multi-Tenant Hosting Suite</strong></p>

  <p>
    <a href="https://github.com/supardi-net/vpanel/actions/workflows/ci.yml"><img src="https://github.com/supardi-net/vpanel/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
    <a href="https://github.com/supardi-net/vpanel/actions/workflows/security.yml"><img src="https://github.com/supardi-net/vpanel/actions/workflows/security.yml/badge.svg" alt="Security Scan" /></a>
    <a href="https://github.com/supardi-net/vpanel/actions/workflows/release.yml"><img src="https://github.com/supardi-net/vpanel/actions/workflows/release.yml/badge.svg" alt="Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT" /></a>
  </p>

  <p><strong>English</strong> | <a href="README.id.md">Bahasa Indonesia</a></p>
</div>

**vPanel** is a modern, ultra-lightweight VPS Control Panel built with **Rust** + **SvelteKit SPA** following a **Micro-Core + Downloadable Signed Plugins** architecture.

- **Tiny Micro-Core (`vpaneld` & `vpanel-agent`)**: The core binary ships only essential OS management (Real-Time + 30-day SQLite Time-Series Metrics, Plugin Engine, Linux PTY Terminal, Systemd Services, Full Binary/Archive File Manager, Live Log Viewer & Top Processes, Firewall + Anti-Lockout Guard, Cron, Users/SSH, Live Linux Security Center, SQLite Audit Logs, Real-Time Alert Watchdog + SMTP Mailer, HMAC-SHA256 CI/CD Deploy Webhooks, Internal Fleet mTLS CA Auto-Join, and Verified SHA-256 Self-Update Engine).
- **Downloadable Isolated Plugins (`.vpkg`)**: Heavy domain stacks — Web Server (Nginx + Production ACME v2 Auto-SSL/TLS 1.3), Docker & Compose (+ CIS Image Audit), Mail Server (Postfix/Dovecot `mail_crypt`/Rspamd/Zero-Trust Webmail), Databases (PostgreSQL/MariaDB with built-in Adminer-lite Table Browser & SQL Runner, Redis), PowerDNS, S3/R2 Backup, PHP/WordPress Toolkit, Uptime & Endpoint Monitor, Git Deploy & App Manager (Node.js/Next.js/SvelteKit/Python/Go/Static), Multi-Tenant WHM Hosting (`:2083` Full Parity), and Fail2Ban — are **never bloated into the core**. Each plugin is cryptographically signed (**Ed25519 + SHA-256**), installed on-demand, updated atomically with **Permission Diff Guard** & **1-click rollback**, and runs as an isolated **Unix Domain Socket sidecar**.
- **Dual-Port Isolation & 0 KB Headless Agents**: Admin Control Plane (`:8443`) is strictly isolated from the Customer Hosting Portal (`:2083`), while remote target VPS nodes run `vpanel-agent` (`:9443`) with **0 KB embedded WebUI** and **1-click ECDSA P-256 mTLS auto-enrollment** for minimal RAM & disk footprint.

---

## Tech Stack & Current Status

| Layer | Technology | Status |
| --- | --- | --- |
| **WebUI (SPA)** | SvelteKit + Svelte 5 (Runes) + Tailwind CSS v4 + `@sveltejs/adapter-static` + `@lucide/svelte` + EN/ID i18n | Complete (Phase 1 & 1.5) |
| **Core Daemon & Agent** | Rust Workspace (`vpanel-core`, `vpaneld` + SQLite + optional `rust-embed`, headless `vpanel-agent` 0 KB UI) | Complete (`v0.2.0`) |
| **Real Linux & Ops APIs** | Argon2id + TOTP 2FA + signed `HttpOnly` cookie, `portable-pty` WS terminal, `systemctl`/`journalctl`, `SafeFs`, `ufw`/`nftables`, `crontab`, Live Linux Security Audit, SQLite Alerts/SMTP Mailer, Signed HMAC-SHA256 Deploy Webhooks | Active |
| **Signed `.vpkg` Plugin Engine** | Ed25519 + SHA-256 verification, Permission Diff Guard (`HTTP 409`), Atomic Symlink Releases, 1-Click Rollback, Immutable UI Asset Server, Unix Domain Socket Sidecar Supervisor | Complete (`v0.3.0`) |
| **Official Sidecar Plugins** | 12 real Rust UDS sidecars (`nginx` + ACME v2, `docker`, `postgres` + Adminer-lite, `backup`, `mail` + Zero-Access `mail_crypt`/Webmail, `dns`, `fail2ban`, `redis`, `mariadb` + Adminer-lite, `php`, `uptime`, `git-apps`) + built-in SQLite Multi-Tenant WHM Hosting (`:2083` Full Parity) | Complete (`v0.5.0` — 12/12 Sidecars + 13/13 Marketplace Live) |
| **Phase 5 Production Ops** | Internal Fleet ECDSA P-256 mTLS CA + 1-Click `--join` Auto-Enroll, Verified SHA-256 Self-Update + 15s Auto-Rollback Watchdog, 30-day SQLite Time-Series Metrics, Real-Time Alert Watchdog | Complete (`v0.5.0`) |

---

## Resource Footprint & Hardware Requirements

All binary sizes and idle RAM figures below are **measured live** on `linux-amd64` release builds (`opt-level = "z"`, LTO, stripped). Because vPanel follows **Micro-Core + Downloadable Plugins**, you only pay RAM/disk for the exact components you install.

### Core Components

| Component | Binary / Bundle Size | Idle RAM (RSS) | Min CPU | Recommended VPS | Notes |
| --- | ---: | ---: | :---: | --- | --- |
| **WebUI Static SPA** (`web/build/`) | **1.8 MB** (~450 KB gzip) | **0 MB** (client-side) | — | Any browser | SvelteKit 5 static assets; embedded in `vpaneld` via `rust-embed` |
| **Control Plane (`vpaneld`)** | **7.4 MB** | **~18 MB** | 1 vCPU | 1–2 vCPU · 512 MB+ RAM | Admin `:8443` + Customer Portal `:2083` + SQLite + Embedded WebUI |
| **Control Plane Headless** (`--no-default-features`) | **~5.6 MB** | **~14 MB** | 1 vCPU | 1 vCPU · 256 MB+ RAM | API-only Control Plane without embedded WebUI |
| **Target VPS Agent (`vpanel-agent`)** | **4.5 MB** | **~8 MB** | 1 vCPU | 1 vCPU · 256 MB+ RAM | **0 KB WebUI**; ultra-lightweight remote node daemon (`:9443`) |

### Official Sidecar Plugins (`.vpkg`, On-Demand)

Each plugin sidecar is a tiny **~1.4–2.0 MB** Rust binary consuming only **~4–7 MB RAM** over a Unix Domain Socket — separate from the underlying Linux daemon it manages:

| Plugin (`id`) | Sidecar Binary | Sidecar RAM (RSS) | Underlying Service RAM | Min / Rec. CPU | Managed Stack |
| --- | ---: | ---: | ---: | :---: | --- |
| **Nginx & Auto-SSL** (`nginx-proxy`) | **1.6 MB** | **~4.1 MB** | ~15–40 MB | 1 / 1 vCPU | `nginx`, TLS 1.3/HSTS, X.509 Inspector, WAF, ACME DNS-01 |
| **Docker & Compose** (`docker-engine`) | **1.5 MB** | **~7.3 MB** | ~80 MB + containers | 1 / 2+ vCPU | `/var/run/docker.sock`, Compose YAML stacks, CIS Audit |
| **PostgreSQL Studio** (`postgres-db`) | **1.5 MB** | **~4.0 MB** | ~128–512 MB | 1 / 2 vCPU | `postgresql`, SCRAM-SHA-256 roles, `pg_dump`/`pg_restore`, Adminer-lite SQL & Table Browser |
| **S3 / R2 Encrypted Backup** (`s3-backup`) | **1.5 MB** | **~4.0 MB** | ~30–120 MB (burst) | 1 / 1 vCPU | `restic` AES-256 encrypted snapshots (S3/R2/SFTP/Local) |
| **Mail Server & Webmail** (`mail-suite`) | **2.0 MB** | **~4.7 MB** | ~200–450 MB | 1 / 2 vCPU | Postfix + Dovecot `mail_crypt` + OpenDKIM + Rspamd + `/webmail` |
| **Authoritative DNS** (`powerdns`) | **1.5 MB** | **~3.9 MB** | ~30–60 MB | 1 / 1 vCPU | BIND9 (`named`), DNSSEC ECDSA P-256, `named-checkzone`, `dig` |
| **Fail2Ban Shield** (`fail2ban-shield`) | **1.4 MB** | **~3.9 MB** | ~20–35 MB | 1 / 1 vCPU | `fail2ban-client`, jails, allowlist & loopback guard |
| **Redis Cache & Queue** (`redis-cache`) | **1.4 MB** | **~4.0 MB** | Configured `maxmemory` | 1 / 1 vCPU | Native RESP2 client to `redis-server`, Redis 7 ACLs, `BGSAVE` |
| **MariaDB / MySQL Studio** (`mariadb-db`) | **1.5 MB** | **~4.0 MB** | ~160–1024 MB | 1 / 2 vCPU | `mariadb`, `mariadb-dump`, least-privilege grants, InnoDB tuning, Adminer-lite SQL & Table Browser |
| **PHP & WordPress Toolkit** (`php-wordpress`) | **1.4 MB** | **~4.0 MB** | ~35–256 MB | 1 / 2 vCPU | Multi-version `php-fpm`, Nginx FastCGI, WP hardening & staging |
| **Uptime & Endpoint Monitor** (`uptime-monitor`) | **1.5 MB** | **~4.2 MB** | — | 1 / 1 vCPU | Standalone HTTP/HTTPS & TCP monitor, 24h/7d/30d uptime, latency charts & alerts |
| **Git Deploy & App Manager** (`git-apps`) | **1.6 MB** | **~4.4 MB** | App runtime | 1 / 2 vCPU | Zero-Dockerfile Node.js/Next.js/SvelteKit/Python/Go/Static deploy, Ed25519 SSH key, `.env` `0600` & HMAC webhook |
| **Hosting Accounts (WHM)** (`hosting-tenants`) | **0 MB** *(in `vpaneld`)* | **0 MB** *(in `vpaneld`)* | — | 1 / 1 vCPU | Built-in SQLite multi-tenant packages, quotas & full-parity `:2083` Portal (scoped Files, DB SQL Browser & Auto-SSL) |

> **VPS Sizing Quick Guide**:
> - **Micro Edge / Agent Node** (`vpanel-agent` + Nginx): **1 vCPU · 512 MB RAM · 10 GB SSD**
> - **Standard Single-VPS Panel** (`vpaneld` + Nginx + MariaDB/PostgreSQL + PHP + Redis + Backup): **2 vCPU · 2 GB RAM · 25 GB SSD**
> - **Full All-in-One Hosting + Mail + Docker**: **2–4 vCPU · 4 GB+ RAM · 50 GB+ SSD**

---

## Repository Structure

```text
vpanel/
├── README.md                     # Project overview (English - Default)
├── README.id.md                  # Ringkasan proyek (Bahasa Indonesia)
├── AGENTS.md                     # Context & coding guidelines for AI coding agents
├── CHANGELOG.md                  # Release & change history (Keep a Changelog)
├── .env.example                  # Sample daemon & agent environment variables
├── docker-compose.sandbox.yml    # Local 3-node multi-VPS Docker sandbox lab
├── docs/
│   ├── PLAN.md                   # Development roadmap & milestones (EN)
│   ├── ARCHITECTURE.md           # System architecture, dual-port & API contracts (EN)
│   ├── PLUGIN_SPEC.md            # .vpkg format, Ed25519 signing, permissions & UI slots (EN)
│   ├── DOCKER_SANDBOX.md         # Local 3-node Docker sandbox + wildcard *.test TLS guide (EN)
│   ├── plugins/                  # Feature docs for all 12 official vPanel plugins
│   └── id/                       # Full Bahasa Indonesia documentation mirrors
├── scripts/
│   ├── demo-docker.sh            # Start/stop/status/test helper for 3-node Docker sandbox
│   ├── test-sandbox.sh           # Automated 10-step E2E integration test suite
│   └── setup-local-tld.sh        # Local wildcard *.test split-DNS & mkcert TLS 1.3 helper
├── web/                          # SvelteKit 5 Static SPA (embedded into vpaneld via rust-embed)
└── crates/                       # Rust Cargo Workspace
    ├── vpanel-core/              # Shared engine: sysinfo, auth, PTY, systemd, SafeFs, firewall, cron, security audit, .vpkg plugin engine
    ├── vpaneld/                  # Control Plane: dual-port :8443/:2083, SQLite, Fleet Proxy, Alerts/Mailer/HMAC Webhooks
    ├── vpanel-agent/             # Headless Target VPS Agent (0 KB WebUI, Bearer auth on :9443)
    ├── vpanel-plugin-nginx/      # Official Sidecar #1: Real Nginx vhosts, TLS 1.3/HSTS, X.509 Inspector, WAF & ACME DNS-01
    ├── vpanel-plugin-docker/     # Official Sidecar #2: Direct /var/run/docker.sock, Compose YAML & CIS Image Audit
    ├── vpanel-plugin-postgres/   # Official Sidecar #3: Real PostgreSQL Studio (DBs, SCRAM Roles, pg_dump/pg_restore, tuning)
    ├── vpanel-plugin-backup/     # Official Sidecar #4: Restic AES-256 encrypted backups (S3/R2/SFTP/Local)
    ├── vpanel-plugin-mail/       # Official Sidecar #5: Postfix + Dovecot mail_crypt + OpenDKIM + Rspamd + Zero-Trust Webmail
    ├── vpanel-plugin-dns/        # Official Sidecar #6: Authoritative BIND9 zones, DNSSEC & live dig tester
    ├── vpanel-plugin-fail2ban/   # Official Sidecar #7: Fail2Ban jails, ban/unban, allowlist & loopback guard
    ├── vpanel-plugin-redis/      # Official Sidecar #8: Native RESP2 client, Redis 7 ACLs, CONFIG SET & BGSAVE
    ├── vpanel-plugin-mariadb/    # Official Sidecar #9: Real MariaDB/MySQL Studio, Adminer-lite SQL Browser & InnoDB tuning
    ├── vpanel-plugin-php/        # Official Sidecar #10: Multi-version PHP-FPM, Nginx FastCGI, WP hardening & staging
    ├── vpanel-plugin-uptime/     # Official Sidecar #11: External/Internal HTTP/HTTPS & TCP Uptime Monitor + Alerts
    └── vpanel-plugin-git-apps/   # Official Sidecar #12: Zero-Dockerfile Git Deploy (Node/Next/Svelte/Python/Go/Static) + HMAC Webhook
```

---

## One-Line Production Linux Installer (`systemd`, `amd64` / `arm64`)

Install pre-built, SHA-256 verified release binaries from GitHub Releases on Ubuntu/Debian/RHEL Linux servers:

```bash
# 1. Control Plane (vpaneld + embedded WebUI + all 12 official sidecars)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh

# 2. Headless Target VPS Agent with 1-Click mTLS Auto-Join (generate 15m token in /servers)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --agent --join "https://panel.yourdomain.com:8443" --join-token "vpj_..."

# 3. Standalone Headless Target VPS Agent (0 KB WebUI, Bearer Auth on :9443)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --agent

# Uninstall cleanly (keeps /var/lib/vpanel unless --purge is passed)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --uninstall
```

> Release binaries are built automatically for `linux-amd64` and `linux-arm64` on every `v*.*.*` tag via [release.yml](.github/workflows/release.yml).

---

## Quick Start: 3-Node Local Docker Sandbox (Zero Cloud VPS Needed)

Test the full Control Plane (`vpaneld`) + 2 Headless Target VPS Agents (`vpanel-agent`, 0 KB WebUI) + Nginx & Docker sidecars locally without touching your host OS:

```bash
# 1. Boot the 3-node sandbox fleet (vpanel-control + vpanel-edge-sg + vpanel-edge-eu)
./scripts/demo-docker.sh up

# 2. Check container health, RAM usage, logs, or run the 10-step E2E verification suite
./scripts/demo-docker.sh status
./scripts/demo-docker.sh test
./scripts/demo-docker.sh down
```

### Optional: Local Wildcard `*.test` + Trusted HTTPS TLS 1.3

```bash
# Enable persistent *.test -> 127.0.0.1 split-DNS (without disturbing your internet DNS)
sudo ./scripts/setup-local-tld.sh install

# Generate locally trusted mkcert wildcard TLS 1.3 certificates (*.test, *.vpanel.test)
./scripts/setup-local-tld.sh tls

# Reload the Docker sandbox to enable HTTPS on port 443
./scripts/demo-docker.sh up
```

Sandbox endpoints:
- **Admin Control Plane**: `https://panel.vpanel.test` or `http://127.0.0.1:8443` (`supardi` / `vpanel-sandbox`)
- **Customer Hosting Portal**: `https://portal.vpanel.test` or `http://127.0.0.1:2083` (strictly isolated from Admin APIs)
- **Headless Target Agents (private `vpanel-fleet` network, 0 KB WebUI)**: `http://vpanel-edge-sg:9443` & `http://vpanel-edge-eu:9443`

See the complete guide in [docs/DOCKER_SANDBOX.md](docs/DOCKER_SANDBOX.md).

---

## Running from Source (`vpaneld` & `vpanel-agent`)

Prerequisites: **Rust 1.80+**, **Node.js 22+**, and **pnpm**.

```bash
# 1. Build the static SvelteKit SPA (embedded into vpaneld)
cd web && pnpm install && pnpm build && cd ..

# 2. Run the Control Plane (Admin :8443 + Customer Portal :2083 with embedded WebUI)
cargo run -p vpaneld

# Or run Control Plane in headless API-only mode:
cargo run -p vpaneld -- --headless

# 3. Run the Headless Target VPS Agent (0 KB WebUI, port :9443)
VPANEL_AGENT_TOKEN="replace-with-strong-token" cargo run -p vpanel-agent

# 4. Build optimized release binaries (opt-level="z", LTO, stripped)
cargo build --release
```

---

## WebUI Development & Testing

```bash
cd web
pnpm install
pnpm dev          # Standalone Mock Mode at http://localhost:5173 (no backend required)

# Validation suite
pnpm check        # Svelte & TypeScript diagnostics (0 errors, 0 warnings)
pnpm test         # Unit & component tests (Vitest + happy-dom)
pnpm test:e2e     # Headless Chromium E2E tests (Playwright)
pnpm build        # Static SPA build -> web/build/
```

Rust workspace tests:

```bash
cargo test
cargo check --no-default-features -p vpaneld
```

---

## Documentation

| Document | English (Default) | Bahasa Indonesia |
| --- | --- | --- |
| **Overview** | [README.md](README.md) | [README.id.md](README.id.md) |
| **Roadmap & Plan** | [docs/PLAN.md](docs/PLAN.md) | [docs/id/PLAN.md](docs/id/PLAN.md) |
| **System Architecture** | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | [docs/id/ARCHITECTURE.md](docs/id/ARCHITECTURE.md) |
| **Plugin Specification (`.vpkg`)** | [docs/PLUGIN_SPEC.md](docs/PLUGIN_SPEC.md) | [docs/id/PLUGIN_SPEC.md](docs/id/PLUGIN_SPEC.md) |
| **Official Plugins Catalog (12)** | [docs/plugins/README.md](docs/plugins/README.md) | [docs/plugins/README.md](docs/plugins/README.md) |
| **Multi-VPS Docker Sandbox** | [docs/DOCKER_SANDBOX.md](docs/DOCKER_SANDBOX.md) | [docs/id/DOCKER_SANDBOX.md](docs/id/DOCKER_SANDBOX.md) |
| **Changelog** | [CHANGELOG.md](CHANGELOG.md) | — |
| **AI Coding Agent Guide** | [AGENTS.md](AGENTS.md) | — |
