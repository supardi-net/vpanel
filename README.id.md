<div align="center">
  <img src="web/static/favicon.svg" alt="Logo vPanel" width="92" height="92" />
  <h1>vPanel</h1>
  <p><strong>VPS Control Panel Modular Ultra-Ringan Berbasis Rust &amp; Multi-Tenant Hosting Suite</strong></p>

  <p>
    <a href="https://github.com/supardi-net/vpanel/actions/workflows/ci.yml"><img src="https://github.com/supardi-net/vpanel/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
    <a href="https://github.com/supardi-net/vpanel/actions/workflows/security.yml"><img src="https://github.com/supardi-net/vpanel/actions/workflows/security.yml/badge.svg" alt="Security Scan" /></a>
    <a href="https://github.com/supardi-net/vpanel/actions/workflows/release.yml"><img src="https://github.com/supardi-net/vpanel/actions/workflows/release.yml/badge.svg" alt="Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT" /></a>
  </p>

  <p><a href="README.md">English</a> | <strong>Bahasa Indonesia</strong></p>
</div>

**vPanel** adalah panel manajemen VPS modern dan ultra-ringan berbasis **Rust** + **SvelteKit SPA** dengan filosofi arsitektur **Micro-Core + Downloadable Signed Plugins**.

- **Micro-Core Ringan (`vpaneld` & `vpanel-agent`)**: Binary utama hanya memuat fondasi OS esensial (Monitoring Real-Time + Time-Series SQLite 30 hari, Plugin Engine, Terminal PTY Linux, Systemd Services, File Manager biner/arsip lengkap, Live Log Viewer & Top Processes, Firewall + Anti-Lockout Guard, Cron, Users/SSH, Live Linux Security Center, SQLite Audit Logs, Alert Watchdog Real-Time + SMTP Mailer, HMAC-SHA256 CI/CD Deploy Webhooks, Internal Fleet mTLS CA Auto-Join, dan Verified SHA-256 Self-Update Engine).
- **Plugin Terisolasi yang Dapat Diunduh (`.vpkg`)**: Stack layanan berat — Web Server (Nginx + ACME v2 Auto-SSL/TLS 1.3), Docker & Compose (+ CIS Image Audit), Mail Server (Postfix/Dovecot `mail_crypt`/Rspamd/Webmail Zero-Trust), Database (PostgreSQL/MariaDB lengkap dengan Adminer-lite Table Browser & SQL Runner, Redis), PowerDNS, S3/R2 Backup, PHP/WordPress Toolkit, Uptime & Endpoint Monitor, Git Deploy & App Manager (Node.js/Next.js/SvelteKit/Python/Go/Static), Multi-Tenant WHM Hosting (`:2083` Full Parity), dan Fail2Ban — **tidak pernah membebani core**. Setiap plugin ditandatangani kriptografis (**Ed25519 + SHA-256**), dipasang on-demand, diperbarui secara atomic dengan **Permission Diff Guard** & **rollback 1-klik**, serta berjalan sebagai **sidecar Unix Domain Socket** terisolasi.
- **Isolasi Dual-Port & Headless Agent 0 KB**: Admin Control Plane (`:8443`) terpisah tegas dari Customer Hosting Portal (`:2083`), sedangkan VPS target menjalankan `vpanel-agent` (`:9443`) dengan **0 KB WebUI** dan **1-Click ECDSA P-256 mTLS Auto-Enroll** untuk konsumsi RAM dan disk seminimal mungkin.

---

## Stack Teknologi & Status Terkini

| Layer | Teknologi | Status |
| --- | --- | --- |
| **WebUI (SPA)** | SvelteKit + Svelte 5 (Runes) + Tailwind CSS v4 + `@sveltejs/adapter-static` + `@lucide/svelte` + i18n EN/ID | Selesai (Phase 1 & 1.5) |
| **Core Daemon & Agent** | Rust Workspace (`vpanel-core`, `vpaneld` + SQLite + `rust-embed` opsional, headless `vpanel-agent` 0 KB UI) | Selesai (`v0.2.0`) |
| **Real Linux & Ops APIs** | Auth Argon2id + 2FA TOTP + cookie `HttpOnly` bertanda tangan, `portable-pty` WS terminal, `systemctl`/`journalctl`, `SafeFs`, `ufw`/`nftables`, `crontab`, Live Linux Security Audit, SQLite Alerts/SMTP Mailer, Signed HMAC-SHA256 Deploy Webhooks | Aktif |
| **Signed `.vpkg` Plugin Engine** | Verifikasi Ed25519 + SHA-256, Permission Diff Guard (`HTTP 409`), Atomic Symlink Releases, Rollback 1-Klik, Immutable UI Asset Server, Unix Domain Socket Sidecar Supervisor | Selesai (`v0.3.0`) |
| **Plugin Sidecar Resmi** | 12 sidecar Rust UDS nyata (`nginx` + ACME v2, `docker`, `postgres` + Adminer-lite, `backup`, `mail` + Zero-Access `mail_crypt`/Webmail, `dns`, `fail2ban`, `redis`, `mariadb` + Adminer-lite, `php`, `uptime`, `git-apps`) + Multi-Tenant WHM SQLite bawaan (`:2083` Full Parity) | Lengkap (`v0.5.0` — 12/12 Sidecar + 13/13 Marketplace Aktif) |
| **Phase 5 Production Ops** | Internal Fleet ECDSA P-256 mTLS CA + 1-Click `--join` Auto-Enroll, Verified SHA-256 Self-Update + Watchdog Auto-Rollback 15d, Metrik Time-Series SQLite 30 hari, Alert Watchdog Real-Time | Selesai (`v0.5.0`) |

---

## Ukuran Binary, Konsumsi RAM & Spesifikasi CPU

Seluruh angka ukuran binary dan konsumsi RAM idle di bawah ini **diukur langsung** pada build rilis `linux-amd64` (`opt-level = "z"`, LTO, stripped). Karena vPanel memakai arsitektur **Micro-Core + Downloadable Plugins**, Anda hanya menanggung RAM & disk untuk komponen yang benar-benar dipasang.

### Komponen Inti (Core)

| Komponen | Ukuran Binary / Bundle | RAM Idle (RSS) | Min CPU | Rekomendasi VPS | Keterangan |
| --- | ---: | ---: | :---: | --- | --- |
| **WebUI Static SPA** (`web/build/`) | **1,8 MB** (~450 KB gzip) | **0 MB** (di browser) | — | Browser modern | Aset statis SvelteKit 5; di-embed ke `vpaneld` via `rust-embed` |
| **Control Plane (`vpaneld`)** | **7,4 MB** | **~18 MB** | 1 vCPU | 1–2 vCPU · 512 MB+ RAM | Admin `:8443` + Customer Portal `:2083` + SQLite + Embedded WebUI |
| **Control Plane Headless** (`--no-default-features`) | **~5,6 MB** | **~14 MB** | 1 vCPU | 1 vCPU · 256 MB+ RAM | Control Plane API-only tanpa WebUI tertanam |
| **Target VPS Agent (`vpanel-agent`)** | **4,5 MB** | **~8 MB** | 1 vCPU | 1 vCPU · 256 MB+ RAM | **0 KB WebUI**; daemon super ringan khusus VPS target (`:9443`) |

### Plugin Sidecar Resmi (`.vpkg`, Pasang Sesuai Kebutuhan)

Setiap plugin sidecar hanyalah binary Rust kecil (**~1,4–2,0 MB**) dengan konsumsi RAM **~4–7 MB** lewat Unix Domain Socket — terpisah dari daemon layanan Linux yang dikelolanya:

| Plugin (`id`) | Ukuran Sidecar | RAM Sidecar (RSS) | RAM Layanan Dasar | Min / Rek. CPU | Stack yang Dikelola |
| --- | ---: | ---: | ---: | :---: | --- |
| **Nginx & Auto-SSL** (`nginx-proxy`) | **1,6 MB** | **~4,1 MB** | ~15–40 MB | 1 / 1 vCPU | `nginx`, TLS 1.3/HSTS, X.509 Inspector, WAF, ACME DNS-01 |
| **Docker & Compose** (`docker-engine`) | **1,5 MB** | **~7,3 MB** | ~80 MB + container | 1 / 2+ vCPU | `/var/run/docker.sock`, Compose YAML stacks, CIS Audit |
| **PostgreSQL Studio** (`postgres-db`) | **1,5 MB** | **~4,0 MB** | ~128–512 MB | 1 / 2 vCPU | `postgresql`, SCRAM-SHA-256 roles, `pg_dump`/`pg_restore`, Adminer-lite SQL & Table Browser |
| **S3 / R2 Encrypted Backup** (`s3-backup`) | **1,5 MB** | **~4,0 MB** | ~30–120 MB (saat jalan) | 1 / 1 vCPU | `restic` snapshot terenkripsi AES-256 (S3/R2/SFTP/Local) |
| **Mail Server & Webmail** (`mail-suite`) | **2,0 MB** | **~4,7 MB** | ~200–450 MB | 1 / 2 vCPU | Postfix + Dovecot `mail_crypt` + OpenDKIM + Rspamd + `/webmail` |
| **Authoritative DNS** (`powerdns`) | **1,5 MB** | **~3,9 MB** | ~30–60 MB | 1 / 1 vCPU | BIND9 (`named`), DNSSEC ECDSA P-256, `named-checkzone`, `dig` |
| **Fail2Ban Shield** (`fail2ban-shield`) | **1,4 MB** | **~3,9 MB** | ~20–35 MB | 1 / 1 vCPU | `fail2ban-client`, jails, allowlist & loopback guard |
| **Redis Cache & Queue** (`redis-cache`) | **1,4 MB** | **~4,0 MB** | Sesuai `maxmemory` | 1 / 1 vCPU | Klien RESP2 murni ke `redis-server`, Redis 7 ACL, `BGSAVE` |
| **MariaDB / MySQL Studio** (`mariadb-db`) | **1,5 MB** | **~4,0 MB** | ~160–1024 MB | 1 / 2 vCPU | `mariadb`, `mariadb-dump`, least-privilege grants, tuning InnoDB, Adminer-lite SQL & Table Browser |
| **PHP & WordPress Toolkit** (`php-wordpress`) | **1,4 MB** | **~4,0 MB** | ~35–256 MB | 1 / 2 vCPU | Multi-versi `php-fpm`, Nginx FastCGI, WP hardening & staging |
| **Uptime & Endpoint Monitor** (`uptime-monitor`) | **1,5 MB** | **~4,2 MB** | — | 1 / 1 vCPU | Monitor HTTP/HTTPS & TCP mandiri, statistik uptime 24h/7d/30d, grafik latency & alert |
| **Git Deploy & App Manager** (`git-apps`) | **1,6 MB** | **~4,4 MB** | Runtime aplikasi | 1 / 2 vCPU | Deploy Node.js/Next.js/SvelteKit/Python/Go/Static tanpa Dockerfile, SSH key Ed25519, `.env` `0600` & HMAC webhook |
| **Hosting Accounts (WHM)** (`hosting-tenants`) | **0 MB** *(di `vpaneld`)* | **0 MB** *(di `vpaneld`)* | — | 1 / 1 vCPU | Paket/akun multi-tenant SQLite bawaan & Customer Portal `:2083` full parity (Files, DB SQL Browser & Auto-SSL) |

> **Panduan Cepat Pilih Spesifikasi VPS**:
> - **Node Agent / Edge Ringan** (`vpanel-agent` + Nginx): **1 vCPU · 512 MB RAM · 10 GB SSD**
> - **Single-VPS Produksi Standar** (`vpaneld` + Nginx + MariaDB/PostgreSQL + PHP + Redis + Backup): **2 vCPU · 2 GB RAM · 25 GB SSD**
> - **All-in-One Hosting + Mail Server + Docker**: **2–4 vCPU · 4 GB+ RAM · 50 GB+ SSD**

---

## Struktur Repositori

```text
vpanel/
├── README.md                     # Ringkasan proyek (English - Default)
├── README.id.md                  # Ringkasan proyek (Bahasa Indonesia)
├── AGENTS.md                     # Panduan konteks & konvensi untuk AI Coding Agents
├── CHANGELOG.md                  # Riwayat rilis & perubahan (Keep a Changelog)
├── .env.example                  # Contoh environment variable daemon & agent
├── docker-compose.sandbox.yml    # Lab sandbox Docker 3-node multi-VPS lokal
├── docs/
│   ├── PLAN.md                   # Roadmap & milestone pengembangan (EN)
│   ├── ARCHITECTURE.md           # Arsitektur sistem, dual-port & kontrak API (EN)
│   ├── PLUGIN_SPEC.md            # Format .vpkg, signature Ed25519, permissions & UI slots (EN)
│   ├── DOCKER_SANDBOX.md         # Panduan sandbox Docker 3-node + wildcard *.test TLS (EN)
│   └── id/                       # Dokumentasi lengkap Bahasa Indonesia
├── scripts/
│   ├── demo-docker.sh            # Helper start/stop/status/test sandbox Docker 3-node
│   ├── test-sandbox.sh           # Suite uji integrasi E2E otomatis 10-tahap
│   └── setup-local-tld.sh        # Helper split-DNS wildcard *.test & sertifikat mkcert TLS 1.3
├── web/                          # SvelteKit 5 Static SPA (di-embed ke vpaneld via rust-embed)
└── crates/                       # Workspace Cargo Rust
    ├── vpanel-core/              # Shared engine: sysinfo, auth, PTY, systemd, SafeFs, firewall, cron, audit keamanan, .vpkg engine
    ├── vpaneld/                  # Control Plane: dual-port :8443/:2083, SQLite, Fleet Proxy, Alerts/Mailer/HMAC Webhooks
    ├── vpanel-agent/             # Headless Target VPS Agent (0 KB WebUI, Bearer auth di :9443)
    ├── vpanel-plugin-nginx/      # Sidecar Resmi #1: Vhost Nginx nyata, TLS 1.3/HSTS, X.509 Inspector, WAF & ACME DNS-01
    ├── vpanel-plugin-docker/     # Sidecar Resmi #2: /var/run/docker.sock langsung, Compose YAML & CIS Image Audit
    ├── vpanel-plugin-postgres/   # Sidecar Resmi #3: PostgreSQL Studio nyata (DB, SCRAM Roles, pg_dump/pg_restore, tuning)
    ├── vpanel-plugin-backup/     # Sidecar Resmi #4: Backup terenkripsi Restic AES-256 (S3/R2/SFTP/Local)
    ├── vpanel-plugin-mail/       # Sidecar Resmi #5: Postfix + Dovecot mail_crypt + OpenDKIM + Rspamd + Zero-Trust Webmail
    ├── vpanel-plugin-dns/        # Sidecar Resmi #6: Authoritative BIND9 zones, DNSSEC & live dig tester
    ├── vpanel-plugin-fail2ban/   # Sidecar Resmi #7: Fail2Ban jails, ban/unban, allowlist & loopback guard
    ├── vpanel-plugin-redis/      # Sidecar Resmi #8: Klien RESP2 murni, Redis 7 ACL, CONFIG SET & BGSAVE
    ├── vpanel-plugin-mariadb/    # Sidecar Resmi #9: MariaDB/MySQL Studio, Adminer-lite SQL Browser & tuning InnoDB
    ├── vpanel-plugin-php/        # Sidecar Resmi #10: Multi-versi PHP-FPM, Nginx FastCGI, WP hardening & staging
    ├── vpanel-plugin-uptime/     # Sidecar Resmi #11: Monitor Uptime HTTP/HTTPS & TCP mandiri + Alert
    └── vpanel-plugin-git-apps/   # Sidecar Resmi #12: Git Deploy & App Manager tanpa Dockerfile + HMAC Webhook
```

---

## Installer VPS Linux 1-Baris (`systemd`, `amd64` / `arm64`)

Pasang binary rilis terverifikasi SHA-256 dari GitHub Releases di VPS Linux (Ubuntu/Debian/RHEL):

```bash
# 1. Control Plane (vpaneld + embedded WebUI + seluruh 12 sidecar resmi)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh

# 2. Headless Target VPS Agent dengan 1-Click mTLS Auto-Join (buat token 15 menit di /servers)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --agent --join "https://panel.domainanda.com:8443" --join-token "vpj_..."

# 3. Headless Target VPS Agent Mandiri (0 KB WebUI, Bearer Auth di :9443)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --agent

# Uninstall bersih (data /var/lib/vpanel dipertahankan kecuali ditambah --purge)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --uninstall
```

> Binary rilis dibangun otomatis untuk `linux-amd64` dan `linux-arm64` setiap tag `v*.*.*` melalui [release.yml](.github/workflows/release.yml).

---

## Quick Start: Uji Coba Multi-VPS Lokal dengan Docker Sandbox (Tanpa Sewa VPS)

Uji Control Plane (`vpaneld`) + 2 Headless Target VPS Agent (`vpanel-agent`, 0 KB WebUI) + sidecar Nginx & Docker secara lokal tanpa menyentuh OS laptop:

```bash
# 1. Jalankan lab sandbox 3-node (vpanel-control + vpanel-edge-sg + vpanel-edge-eu)
./scripts/demo-docker.sh up

# 2. Cek status container, pemakaian RAM, log, atau jalankan suite tes E2E 10-tahap
./scripts/demo-docker.sh status
./scripts/demo-docker.sh test
./scripts/demo-docker.sh down
```

### Opsional: Wildcard Lokal `*.test` + HTTPS TLS 1.3 Terpercaya

```bash
# Aktifkan split-DNS persisten *.test -> 127.0.0.1 (tidak mengganggu DNS internet utama)
sudo ./scripts/setup-local-tld.sh install

# Buat sertifikat wildcard TLS 1.3 lokal via mkcert (*.test, *.vpanel.test)
./scripts/setup-local-tld.sh tls

# Reload Docker sandbox untuk mengaktifkan HTTPS port 443
./scripts/demo-docker.sh up
```

Akses sandbox:
- **Admin Control Plane**: `https://panel.vpanel.test` atau `http://127.0.0.1:8443` (`supardi` / `vpanel-sandbox`)
- **Customer Hosting Portal**: `https://portal.vpanel.test` atau `http://127.0.0.1:2083` (terisolasi penuh dari Admin API)
- **Headless Target Agents (jaringan privat `vpanel-fleet`, 0 KB WebUI)**: `http://vpanel-edge-sg:9443` & `http://vpanel-edge-eu:9443`

Panduan lengkap tersedia di [docs/id/DOCKER_SANDBOX.md](docs/id/DOCKER_SANDBOX.md).

---

## Menjalankan dari Source (`vpaneld` & `vpanel-agent`)

Prasyarat: **Rust 1.80+**, **Node.js 22+**, dan **pnpm**.

```bash
# 1. Build static SvelteKit SPA terlebih dahulu (untuk di-embed ke vpaneld)
cd web && pnpm install && pnpm build && cd ..

# 2. Jalankan Control Plane (Admin :8443 + Customer Portal :2083 dengan embedded WebUI)
cargo run -p vpaneld

# Atau jalankan Control Plane dalam mode headless (tanpa menyajikan WebUI):
cargo run -p vpaneld -- --headless

# 3. Jalankan Headless Node Agent di VPS Target (0 KB WebUI, port :9443)
VPANEL_AGENT_TOKEN="ganti-dengan-token-kuat" cargo run -p vpanel-agent

# 4. Build binary release optimal (opt-level="z", LTO, stripped)
cargo build --release
```

---

## Development & Testing WebUI

```bash
cd web
pnpm install
pnpm dev          # Mode Mock mandiri di http://localhost:5173 (tanpa backend)

# Perintah validasi
pnpm check        # Typecheck Svelte & TypeScript (0 errors, 0 warnings)
pnpm test         # Unit & component tests cepat (Vitest + happy-dom)
pnpm test:e2e     # E2E browser tests (Playwright headless Chromium)
pnpm build        # Build static SPA -> web/build/
```

Pengujian workspace Rust:

```bash
cargo test
cargo check --no-default-features -p vpaneld
```

---

## Dokumentasi Lengkap

| Dokumen | English (Default) | Bahasa Indonesia |
| --- | --- | --- |
| **Ringkasan** | [README.md](README.md) | [README.id.md](README.id.md) |
| **Roadmap & Rencana** | [docs/PLAN.md](docs/PLAN.md) | [docs/id/PLAN.md](docs/id/PLAN.md) |
| **Arsitektur Sistem** | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | [docs/id/ARCHITECTURE.md](docs/id/ARCHITECTURE.md) |
| **Spesifikasi Plugin (`.vpkg`)** | [docs/PLUGIN_SPEC.md](docs/PLUGIN_SPEC.md) | [docs/id/PLUGIN_SPEC.md](docs/id/PLUGIN_SPEC.md) |
| **Panduan Docker Sandbox** | [docs/DOCKER_SANDBOX.md](docs/DOCKER_SANDBOX.md) | [docs/id/DOCKER_SANDBOX.md](docs/id/DOCKER_SANDBOX.md) |
| **Changelog** | [CHANGELOG.md](CHANGELOG.md) | — |
| **Panduan AI Coding Agent** | [AGENTS.md](AGENTS.md) | — |
