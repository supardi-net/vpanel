# vPanel

[![CI](https://github.com/supardi-net/vpanel/actions/workflows/ci.yml/badge.svg)](https://github.com/supardi-net/vpanel/actions/workflows/ci.yml)
[![Security Scan](https://github.com/supardi-net/vpanel/actions/workflows/security.yml/badge.svg)](https://github.com/supardi-net/vpanel/actions/workflows/security.yml)
[![Release](https://github.com/supardi-net/vpanel/actions/workflows/release.yml/badge.svg)](https://github.com/supardi-net/vpanel/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

> **English** | [Bahasa Indonesia](README.id.md)

**vPanel** is a modern, ultra-lightweight VPS Control Panel built with **Rust** + **SvelteKit SPA** following a **Micro-Core + Downloadable Signed Plugins** architecture.

- **Tiny Micro-Core (`vpaneld` & `vpanel-agent`)**: The core binary ships only essential OS management (Real-Time Metrics, Plugin Engine, Linux PTY Terminal, Systemd Services, Safe File Manager, Firewall + Anti-Lockout Guard, Cron, Users/SSH, Live Linux Security Center, SQLite Audit Logs, Alerts/SMTP Mailer, and HMAC-SHA256 CI/CD Deploy Webhooks).
- **Downloadable Isolated Plugins (`.vpkg`)**: Heavy domain stacks — Web Server (Nginx + Auto-SSL/TLS 1.3), Docker & Compose (+ CIS Image Audit), Mail Server (Postfix/Dovecot/Rspamd), Databases (PostgreSQL/MariaDB/Redis), PowerDNS, S3/R2 Backup, PHP/WordPress Toolkit, Multi-Tenant WHM Hosting, and Fail2Ban — are **never bloated into the core**. Each plugin is cryptographically signed (**Ed25519 + SHA-256**), installed on-demand, updated atomically with **Permission Diff Guard** & **1-click rollback**, and runs as an isolated **Unix Domain Socket sidecar**.
- **Dual-Port Isolation & 0 KB Headless Agents**: Admin Control Plane (`:8443`) is strictly isolated from the Customer Hosting Portal (`:2083`), while remote target VPS nodes run `vpanel-agent` (`:9443`) with **0 KB embedded WebUI** for minimal RAM & disk footprint.

---

## Tech Stack & Current Status

| Layer | Technology | Status |
| --- | --- | --- |
| **WebUI (SPA)** | SvelteKit + Svelte 5 (Runes) + Tailwind CSS v4 + `@sveltejs/adapter-static` + `@lucide/svelte` + EN/ID i18n | Complete (Phase 1 & 1.5) |
| **Core Daemon & Agent** | Rust Workspace (`vpanel-core`, `vpaneld` + SQLite + optional `rust-embed`, headless `vpanel-agent` 0 KB UI) | Complete (`v0.2.0`) |
| **Real Linux & Ops APIs** | Argon2id + TOTP 2FA + signed `HttpOnly` cookie, `portable-pty` WS terminal, `systemctl`/`journalctl`, `SafeFs`, `ufw`/`nftables`, `crontab`, Live Linux Security Audit, SQLite Alerts/SMTP Mailer, Signed HMAC-SHA256 Deploy Webhooks | Active |
| **Signed `.vpkg` Plugin Engine** | Ed25519 + SHA-256 verification, Permission Diff Guard (`HTTP 409`), Atomic Symlink Releases, 1-Click Rollback, Immutable UI Asset Server, Unix Domain Socket Sidecar Supervisor | Complete (`v0.3.0`) |
| **Official Sidecar Plugins** | `vpanel-plugin-nginx` (real vhosts, TLS 1.3/HSTS, WAF), `vpanel-plugin-docker` (direct `/var/run/docker.sock`, CIS Image Audit), & `vpanel-plugin-postgres` (real PostgreSQL DB/Roles/SCRAM-SHA-256/`pg_dump`/tuning) | In Progress (`v0.4.0` — 3/6 Live) |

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
    ├── vpanel-plugin-nginx/      # Official Sidecar #1: Real Nginx vhosts, TLS 1.3/HSTS, WAF & reload
    ├── vpanel-plugin-docker/     # Official Sidecar #2: Direct /var/run/docker.sock + CIS Image Audit
    └── vpanel-plugin-postgres/   # Official Sidecar #3: Real PostgreSQL Studio (DBs, SCRAM Roles, pg_dump, tuning)
```

---

## One-Line Production Linux Installer (`systemd`, `amd64` / `arm64`)

Install pre-built, SHA-256 verified release binaries from GitHub Releases on Ubuntu/Debian/RHEL Linux servers:

```bash
# 1. Control Plane (vpaneld + embedded WebUI + Nginx & Docker sidecars)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh

# 2. Headless Target VPS Agent (0 KB WebUI, Bearer Auth on :9443)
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
| **Multi-VPS Docker Sandbox** | [docs/DOCKER_SANDBOX.md](docs/DOCKER_SANDBOX.md) | [docs/id/DOCKER_SANDBOX.md](docs/id/DOCKER_SANDBOX.md) |
| **Changelog** | [CHANGELOG.md](CHANGELOG.md) | — |
| **AI Coding Agent Guide** | [AGENTS.md](AGENTS.md) | — |
