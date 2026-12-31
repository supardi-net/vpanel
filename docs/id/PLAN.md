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
| **Phase 4** | 12 Plugin Sidecar Resmi Nyata (`nginx`, `docker`, `postgres`, `backup`, `mail`, `dns`, `fail2ban`, `redis`, `mariadb`, `php`, `uptime`, `git-apps`) + Enterprise Ops (Live Linux Security Audit, Alert Watchdog, Time-Series 30d, ACME v2, Adminer-lite SQL Browser) | `v0.4.0`–`v0.5.0` | Selesai (12/12 Sidecar Resmi Aktif) |
| **Phase 5** | Hardening Keamanan 5-Lapis, Customer Portal `:2083` Full Parity, Multi-Node 1-Click mTLS Auto-Enroll CA, Verified SHA-256 Self-Update + Atomic Rollback | `v0.5.0` | Selesai |
| **Phase 6** | Remote Signed Plugin Registry, Mail+CalDAV/CardDAV Auto-Discovery, Real WebAuthn Passkeys, Halaman `/account`, Real OpenSSH Hardening & Docs 12 Plugin | `v0.6.0`–`v0.7.1` | Selesai |
| **Phase 7** | Isolasi Plugin Sidecar Non-Root (`User=vpanel-*`), Systemd Sandboxing, CI `cargo audit` & Cakupan Penuh i18n | `v0.8.0` | Direncanakan |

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

## Phase 4: 12 Plugin Sidecar Resmi & Enterprise Ops Nyata (`v0.4.0`–`v0.5.0` — Selesai)

### Enterprise Ops (Selesai)
- [x] **Real Linux Security Center Audit (`/api/v1/security/*`)**: Inspeksi `/etc/ssh/sshd_config`, `/proc/sys/net/ipv4/*`, `unattended-upgrades`, dan status TOTP di Control Plane & headless agents, lengkap dengan persistensi policy + 1-klik CIS baseline.
- [x] **SQLite Alert Channels, Real-Time Watchdog & System Outbound SMTP Mailer (`/api/v1/alerts/*`, `/api/v1/mailer*`)**: Kanal notifikasi persisten (Telegram, WhatsApp WAHA/Meta/Fonnte, Discord, Slack, Email, SIEM), evaluasi threshold CPU/RAM/Disk/SSL otomatis + cooldown, dan uji kirim HTTP/SMTP nyata.
- [x] **Signed Inbound CI/CD Deploy Webhooks (`/api/v1/webhooks/deploy/*`)**: Verifikasi **HMAC-SHA256 `X-Hub-Signature-256`** constant-time, delivery logs di SQLite, rotasi secret kriptografis, dan eksekusi sidecar nyata.

### Plugin Sidecar Resmi (12/12 Aktif — Phase 4 Selesai!)
1. [x] **`vpanel-plugin-nginx`** (`crates/vpanel-plugin-nginx`) — Vhost Nginx nyata, TLS 1.3/HSTS, WAF, Basic Auth, Redirects, **ACME v2 Auto-SSL** (HTTP-01 webroot, Cloudflare DNS-01 wildcard, auto-renew 12 jam), `nginx -t` + auto-revert, dan reload zero-downtime.
2. [x] **`vpanel-plugin-docker`** (`crates/vpanel-plugin-docker`) — Klien `/var/run/docker.sock` langsung (container, Compose YAML stacks, images, volumes, Self-Protection Guard `403`, logs, prune, CIS Image Security Audit).
3. [x] **`vpanel-plugin-postgres`** (`crates/vpanel-plugin-postgres`) — Manajemen PostgreSQL nyata (database, ekstensi, role SCRAM-SHA-256, `pg_dump`/`pg_restore`, `pg_hba.conf`, tuning, dan **Adminer-lite Table Browser, Schema Inspector, SQL Runner & Import `.sql`**).
4. [x] **`vpanel-plugin-backup`** (`crates/vpanel-plugin-backup`) — Backup inkremental terenkripsi client-side via `restic` (Local Vault, Cloudflare R2, S3, B2, SFTP) dengan sandbox restore & prune.
5. [x] **`vpanel-plugin-mail`** (`crates/vpanel-plugin-mail`) — Postfix + Dovecot **Zero-Access `mail_crypt` EC P-256** + OpenDKIM `:8891` + Rspamd + Sieve/OOO + Mail-Tester 10/10 Audit + Webmail Zero-Trust `/webmail`.
6. [x] **`vpanel-plugin-dns`** (`crates/vpanel-plugin-dns`) — Authoritative BIND9 (`named`/`rndc`), `named-checkzone`, DNSSEC ECDSA P-256 KSK `0600` + DS records, dan tester `dig` live.
7. [x] **`vpanel-plugin-fail2ban`** (`crates/vpanel-plugin-fail2ban`) — Jails `fail2ban-client`, ban/unban IP, allowlist & loopback guard.
8. [x] **`vpanel-plugin-redis`** (`crates/vpanel-plugin-redis`) — Klien RESP2 murni ke `redis-server`, `INFO`/`SLOWLOG`, `CONFIG SET`, dan Redis 7 ACLs.
9. [x] **`vpanel-plugin-mariadb`** (`crates/vpanel-plugin-mariadb`) — MariaDB/MySQL Studio (`mariadb`/`mariadb-dump`, least-privilege grants, InnoDB tuning, dan **Adminer-lite Table Browser, Schema Inspector, SQL Runner & Import `.sql`**).
10. [x] **`vpanel-plugin-php`** (`crates/vpanel-plugin-php`) — Multi-versi PHP-FPM, Nginx FastCGI, installer WordPress/Laravel 1-klik, staging clone/push & flush OPcache.
11. [x] **`vpanel-plugin-uptime`** (`crates/vpanel-plugin-uptime`) — Monitor Uptime HTTP/HTTPS & TCP mandiri (Uptime Kuma-lite) untuk endpoint eksternal/internal, statistik 24h/7d/30d, grafik latency & alert.
12. [x] **`vpanel-plugin-git-apps`** (`crates/vpanel-plugin-git-apps`) — Git Deploy & App Manager tanpa Dockerfile (Node.js/Next.js/SvelteKit/Python/Go/Static), SSH deploy key Ed25519 `0600`, editor `.env` `0600`, systemd + Nginx TLS 1.3, & HMAC webhook auto-redeploy.

---

## Phase 5: Hardening Produksi, Portal Full Parity, Fleet mTLS & Self-Update (`v0.5.0` — Selesai)

- [x] **Hardening Keamanan 5-Lapis**: Per-IP rate limiter (`HTTP 429`), Same-Origin CORS + Anti-CSRF/CSWSH Origin Guard, header keamanan defensif, native `rustls` TLS/mTLS, dan sandboxing ketat PHP-FPM/systemd per-tenant.
- [x] **Operasional Harian**: Alert Watchdog real-time, grafik metrik historis SQLite 24h/7d/30d & kuota per-tenant, File Manager biner/arsip/rename/move/copy/bulk, serta Live Log Viewer & Top Processes Manager.
- [x] **Customer Portal (`:2083`) Full Parity**: Table Browser & SQL Runner khusus DB tenant (dengan SQL Isolation Guard `403`), File Manager ter-sandbox lengkap (`mkdir`, `rename`, binary `upload`, `download`, anti-zip-slip `extract`), serta status SSL X.509 live & tombol Issue Auto-SSL per domain.
- [x] **Multi-Node Fleet 1-Click Join & Internal mTLS CA**: CA internal ECDSA P-256 di Control Plane, token join 15 menit sekali pakai, `POST /api/v1/fleet/enroll` ter-rate-limit, serta flag `--join` / `--join-token` di `scripts/install.sh`.
- [x] **Panel Self-Update Engine**: Cek rilis GitHub terbaru, verifikasi checksum SHA-256 (`SHA256SUMS.txt`), dry-run, swap binary atomic POSIX, watchdog auto-rollback 15 detik, dan halaman `/settings/updates`.

---

## Phase 6: Produksi Live, Passkeys, CalDAV/CardDAV & Real OpenSSH Hardening (`v0.6.0`–`v0.7.1` — Selesai)

- [x] **Remote Signed Plugin Registry (`v0.6.0`)**: Katalog plugin remote bertanda tangan Ed25519 (`registry/index.json`), sinkronisasi live (`/api/v1/plugins/registry/sync`), dan UI Registry Sync di Marketplace.
- [x] **Mail <-> DNS Auto-Sync & Multi-Domain Auto-Discovery (`v0.6.1`–`v0.6.3`)**: Auto-Sync 1-klik Mail ke BIND9 DNS, Export Cloudflare/BIND `.txt`, BIND Zone Importer RFC 1035, deteksi Primary/Shared Mail Hostname, SRV RFC 6186 (`_imaps`, `_submissions`, `_submission`), wildcard Autoconfig XML (Hyperbox/Thunderbird/Apple Mail), dan Universal OS Prerequisite Detector di 10 plugin.
- [x] **Enterprise CalDAV & CardDAV (`v0.7.0`)**: Provisioner 1-baris Radicale (`setup-stack.sh --caldav`) berbagi autentikasi Dovecot IMAP Argon2id tanpa duplikasi password, Nginx HTTPS `/dav/`, auto-discovery RFC 6764 (`_caldavs._tcp`, `_carddavs._tcp`), serta auto-subscribe folder `Archive` Dovecot (`v0.7.1`).
- [x] **WebAuthn Passkeys & Halaman `/account` (`v0.7.0`–`v0.7.1`)**: `webauthn-rs` (OpenSSL vendored statis) + SQLite `admin_passkeys`, resolusi `Origin`/`Host` dinamis, halaman khusus `/account` (Profile, Passkeys, 2FA QR, Active Sessions), serta tampilan `/login` & `/portal/login` yang bersih.
- [x] **Real OpenSSH Hardening & Mail Header Privacy (`v0.7.0`–`v0.7.1`)**: Penulisan nyata `/etc/ssh/sshd_config.d/00-vpanel-hardening.conf` dengan Anti-Lockout Guard & audit live `sshd -T`, Postfix `subcleanup` Anti-`RCVD_IN_PBL`, jail Fail2Ban mail, serta dokumentasi 12 plugin (`docs/plugins/`).

---

## Phase 7: Isolasi Sidecar Non-Root, Audit Supply-Chain & Full i18n (`v0.8.0` — Direncanakan)

- [ ] **Isolasi Plugin Sidecar Non-Root (`User=vpanel-*`)**:
  - Menurunkan hak akses plugin sidecar yang tidak membutuhkan `root` (seperti `uptime-monitor`, `redis-cache`, `git-apps`, `postgres-db`, `mariadb-db`, `s3-backup`, dan proses worker `mail-suite`) ke user Linux terisolasi (`vpanel-<plugin>`) dengan ACL direktori & Unix socket minimal — sehingga jika terdapat celah di 1 plugin, penyerang tidak otomatis memperoleh akses `root`.
- [ ] **Systemd Sandboxing untuk `vpaneld.service`**:
  - Menerapkan `PrivateTmp=yes`, `ProtectKernelModules=yes`, `ProtectKernelTunables=yes`, dan pembatasan jalur tulis seminimal mungkin tanpa mengganggu fungsi manajemen host.
- [ ] **Audit Keamanan Supply-Chain Otomatis di CI**:
  - Menambahkan `cargo audit` dan `pnpm audit` pada `.github/workflows/ci.yml` untuk mendeteksi CVE dependensi Rust/JS sebelum rilis.
- [ ] **Cakupan Penuh Multi-Bahasa (`en` / `id`)**:
  - Melengkapi terjemahan `t(...)` di `/login`, `/portal/login`, `/account`, `/webmail`, dan seluruh 12 workspace plugin + switcher bahasa cepat.
