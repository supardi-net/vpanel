# Rencana Pengembangan (Roadmap & Plan) — vPanel

> [English](../PLAN.md) | **Bahasa Indonesia**

Dokumen ini merinci tahapan pengembangan **vPanel** dari WebUI SvelteKit mandiri hingga panel VPS Micro-Core Rust + Signed Plugin yang siap produksi.

---

## Ringkasan Fase

| Fase | Fokus Utama | Target Versi | Status |
| --- | --- | --- | --- |
| **Phase 1 & 1.5** | WebUI Enterprise Lengkap (Core + 11 Plugin Workspaces + Security Center + Customer Portal) | `v0.1.x` | Selesai |
| **Phase 2A** | Cargo Workspace (`vpanel-core`, Dual-Port `vpaneld` + `rust-embed`, Headless 0 KB UI `vpanel-agent`) + Live `sysinfo` Metrics REST/WS | `v0.2.0-alpha.1` | Selesai |
| **Phase 2B** | Real Linux Core APIs (Argon2id/TOTP + Cookie `HttpOnly`, PTY Terminal, Systemd, SafeFs, Firewall, Cron, Multi-Node Fleet Proxy, SQLite Persistence) | `v0.2.0` | Selesai |
| **Phase 3** | Signed `.vpkg` Plugin Engine (Ed25519 + SHA-256), Permission Diff Guard, Atomic Symlink Update & Rollback 1-Klik, Immutable UI Asset Server | `v0.3.0` | Selesai |
| **Phase 4** | Plugin Sidecar Resmi Nyata (`vpanel-plugin-nginx`, `vpanel-plugin-docker`, `vpanel-plugin-postgres`) + Enterprise Ops (Live Linux Security Audit, SQLite Alerts/SMTP Mailer, Signed HMAC Deploy Webhooks) | `v0.4.0` | Berjalan (3/6 Sidecar Resmi Aktif) |
| **Phase 5** | Sisa Sidecar Resmi, Hardening Keamanan, mTLS Auto-Enroll, Auto-Update & Production Release | `v1.0.0` | Direncanakan |

---

## Phase 1 & 1.5: WebUI Enterprise & Pengalaman Plugin (`v0.1.x` — Selesai)

Tujuan: Menyelesaikan antarmuka pengguna modern, aksesibel, dan siap enterprise sebelum integrasi backend agar seluruh kontrak API dan alur plugin matang sejak awal.

- [x] Setup monorepo & dokumentasi (`README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/*`)
- [x] SvelteKit (Svelte 5 Runes), Tailwind CSS v4 (token semantik `light-dark()`), `@sveltejs/adapter-static`
- [x] Kontrak API TypeScript & reactive multi-server store (`web/src/lib/api/`, `web/src/lib/stores/`)
- [x] App Shell: Sidebar mini icon-rail + Server Switcher, Topbar + Account Menu + Konfirmasi Logout, Command Palette (`Ctrl+K`), Loading Skeleton, Modal `<dialog>` aksesibel & Toast Region
- [x] Halaman core: Dashboard + Plugin Widgets, Plugin Marketplace, Web Terminal, Services + OS CVE Updates, File Manager (`chmod`/Upload/Download + SFTP/FTPS Chroot), Cron Jobs + Logs, Users/SSH + Sessions/API Tokens, Firewall + Anti-Lockout Guard, Security Center (`/security`), Immutable Audit Logs (`/audit`), Multi-Server Fleet (`/servers`), Settings Terkategori (`/settings/*`)
- [x] Dual-port Admin Login (`/login`) & Customer Hosting Portal Terisolasi (`/portal/login`, `/portal`)
- [x] Workspace enterprise khusus untuk seluruh **11 plugin** (Nginx Proxy, Docker & Compose + Trivy CVE, Mail Server + Webmail SSO, PostgreSQL Studio, MariaDB Studio, PHP & WordPress Toolkit, Multi-Tenant WHM Hosting, PowerDNS, S3/R2 Backup, Redis Cache, Fail2Ban Shield)
- [x] i18n multibahasa type-safe (**default English** + Bahasa Indonesia)
- [x] Suite pengujian UI otomatis: `pnpm check`, Vitest (`pnpm test`), Playwright E2E (`pnpm test:e2e`), dan build statis (`pnpm build`)

---

## Phase 2: Rust Core Daemon & Headless Node Agent (`v0.2.0` — Selesai)

Tujuan: Membangun 2 binary Rust ultra-ringan:
- **`vpaneld`** (Control Plane dengan `rust-embed` UI opsional, flag `--headless`, isolasi dual-port `:8443`/`:2083`, dan persistensi SQLite bundled).
- **`vpanel-agent`** (Headless Target VPS Agent dengan **0 KB WebUI** dan autentikasi Bearer token di `:9443`).

- [x] Cargo Workspace (`Cargo.toml`, `crates/vpanel-core`, `crates/vpaneld`, `crates/vpanel-agent`) dengan `profile.release` (`opt-level = "z"`, LTO, `strip = true`)
- [x] Telemetri `sysinfo` nyata (`GET /api/v1/health`, `/system/summary`, `/system/metrics`, `WS /ws/v1/system/metrics`)
- [x] Autentikasi Argon2id + RFC 6238 6-digit 2FA TOTP + cookie sesi `HttpOnly` bertanda tangan HMAC
- [x] Terminal WebSocket PTY Linux asli (`portable-pty` pada `/ws/v1/terminal`)
- [x] API Systemd (`systemctl`/`journalctl`), `SafeFs` ter-sandbox, `ufw`/`nftables` (+ Anti-Lockout Guard), dan `crontab` tervalidasi
- [x] Multi-Node Fleet Proxy (`/api/v1/fleet/nodes/{id}/proxy/*`) & persistensi SQLite (`fleet_nodes`, `audit_logs`)
- [x] Lab Sandbox Docker 3-Node Lokal (`docker-compose.sandbox.yml`, `scripts/demo-docker.sh`, `scripts/test-sandbox.sh`) + helper wildcard `*.test` & `mkcert` TLS 1.3 (`scripts/setup-local-tld.sh`)

---

## Phase 3: Signed `.vpkg` Plugin Engine (`v0.3.0` — Selesai)

- [x] Manifest `plugin.toml` (`sdk_api = 1`) + verifikasi kriptografi **SHA-256** & **Ed25519** (`ed25519-dalek`) dengan proteksi anti-zip-slip
- [x] **Permission Diff Guard** (`HTTP 409 Conflict` bila update meminta path/port/unit systemd baru tanpa persetujuan eksplisit) + anti-downgrade Semver
- [x] **Atomic Symlink Releases & Rollback 1-Klik** (`installed/<id>/releases/<ver>/`, swap symlink `current` secara atomic)
- [x] **Versioned Immutable UI Asset Server** (`/api/v1/plugins/{id}/assets/{ver}/{*path}`)
- [x] **Unix Domain Socket Sidecar Supervisor & HTTP/1.1 IPC Proxy** (`ANY /api/v1/plugins/{id}/proxy/{*rest}` — lokal maupun lewat proxy remote agent)

---

## Phase 4: Plugin Sidecar Resmi & Enterprise Ops Nyata (`v0.4.0` — Aktif)

### Enterprise Ops (Selesai)
- [x] **Real Linux Security Center Audit (`/api/v1/security/*`)**: Inspeksi `/etc/ssh/sshd_config`, `/proc/sys/net/ipv4/*`, `unattended-upgrades`, dan status TOTP di Control Plane & headless agents, lengkap dengan persistensi policy + 1-klik CIS baseline.
- [x] **SQLite Alert Channels & System Outbound SMTP Mailer (`/api/v1/alerts/*`, `/api/v1/mailer*`)**: Kanal notifikasi persisten (Telegram, WhatsApp WAHA/Meta/Fonnte, Discord, Slack, Email, SIEM) dengan uji kirim HTTP nyata + probe TCP/SMTP `EHLO` handshake nyata.
- [x] **Signed Inbound CI/CD Deploy Webhooks (`/api/v1/webhooks/deploy/*`)**: Verifikasi **HMAC-SHA256 `X-Hub-Signature-256`** constant-time, delivery logs di SQLite, rotasi secret kriptografis, dan eksekusi sidecar nyata (reload Nginx / restart Docker).

### Plugin Sidecar Resmi (3/6 Aktif)
1. [x] **`vpanel-plugin-nginx`** (`crates/vpanel-plugin-nginx`) — Vhost Nginx nyata (`static`, `reverse-proxy`, `load-balancer`), TLS 1.3 + HTTP/2 + HSTS + 301 Force HTTPS, blokir bad-bot WAF, `nginx -t` + auto-revert, dan zero-downtime `nginx -s reload`.
2. [x] **`vpanel-plugin-docker`** (`crates/vpanel-plugin-docker`) — Klien HTTP/1.1 langsung ke `/var/run/docker.sock` (container, stacks, images, volumes, deploy hardened, Self-Protection Guard `403`, decoder multiplexed logs, prune, dan CIS Image Security Audit).
3. [x] **`vpanel-plugin-postgres`** (`crates/vpanel-plugin-postgres`) — Manajemen PostgreSQL nyata via Unix Domain Socket (database, ekstensi `uuid-ossp`/`pg_trgm`, role SCRAM-SHA-256, Self-Protection Guard `403`, backup `pg_dump` nyata, `pg_hba.conf`, & `99-vpanel-tuning.conf` + `pg_reload_conf()`).
4. [ ] **`vpanel-plugin-mail`** — Full Mail Stack (Postfix, Dovecot, Rspamd, DKIM/SPF/DMARC, Webmail SSO).
5. [ ] **`vpanel-plugin-backup`** — Incremental Backup terenkripsi client-side (Restic) ke S3 / Cloudflare R2 / Backblaze B2 / SFTP.
6. [ ] **`vpanel-plugin-dns`** — Authoritative DNS (PowerDNS / Bind9), CRUD Zone, dan DNSSEC ECDSA P-256.
