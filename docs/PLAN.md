# Rencana Pengembangan (Roadmap & Plan) — vPanel

Dokumen ini merinci tahapan pengembangan **vPanel** dari WebUI standalone hingga panel VPS Rust + Plugin yang siap produksi.

---

## Ringkasan Fase

| Fase | Fokus Utama | Target Versi | Status |
| --- | --- | --- | --- |
| **Phase 1 & 1.5** | WebUI Enterprise Lengkap (Core + 11 Plugin + Security Center + Customer Portal) | `v0.1.x` | Selesai |
| **Phase 2A** | Cargo Workspace (`vpanel-core`, `vpaneld` Dual-Port + `rust-embed`, `vpanel-agent` Headless 0 KB UI) + Live `sysinfo` Metrics REST/WS | `v0.2.0-alpha.1` | Selesai |
| **Phase 2B** | Real Linux Core APIs (Auth Argon2id/TOTP + HttpOnly Cookie, PTY Terminal, Systemd, Safe Files, Firewall, Cron, Multi-Node Fleet Proxy) | `v0.2.0` | Selesai |
| **Phase 3** | Plugin Engine, Signed `.vpkg` Registry (Ed25519 + SHA-256), Permission Diff Guard, Atomic Symlink Update & 1-Click Rollback | `v0.3.0` | Selesai |
| **Phase 4** | Plugin Resmi Nyata (`vpanel-plugin-nginx` + `vpanel-plugin-docker` sidecar Unix Socket IPC) | `v0.4.0` | Berjalan (2/6 Selesai) |
| **Phase 5** | Hardening Keamanan, Multi-Node, Auto-Update & Production Release | `v1.0.0` | Direncanakan |

---

## Phase 1: WebUI Core & Simulasi Arsitektur Plugin (`v0.1.0`)

Tujuan: Menyelesaikan antarmuka pengguna modern, responsif, dan terstruktur penuh sebelum menulis baris Rust pertama, sehingga kontrak API dan pengalaman instalasi plugin sudah matang sejak awal.

### Checklist Phase 1
- [x] Setup monorepo & dokumentasi (`README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/*`)
- [x] Inisialisasi `web/` dengan SvelteKit (Svelte 5), Tailwind CSS v4, `@sveltejs/adapter-static`
- [x] Design system modern minimalis (ala Coolify/Linear/Vercel) dengan `light-dark()` + Dark/Light/System mode
- [x] Kontrak TypeScript API & Reactive Mock Store (`web/src/lib/api/`, `web/src/lib/stores/`)
- [x] App Shell: Sidebar dinamis (Core + Installed Plugins), Topbar + Quick Theme Toggle, Mobile Drawer, Toast Region
- [x] **Dashboard & System Monitor**: Grafik sparkline real-time CPU, RAM, Disk, Network + Dynamic Plugin Widgets
- [x] **Plugin Marketplace & Manager**: Katalog plugin resmi/komunitas, kategori, detail ukuran binary & permissions, progres install/download, enable/disable, update, uninstall
- [x] **Dynamic Plugin Host (`/plugins/[id]`) & 11/11 Enterprise Plugin Workspaces**: Dedicated enterprise UI dengan sub-navigasi kiri, drill-down per resource, dan safe security defaults untuk seluruh 11 plugin (Mail Server + Webmail SSO, Nginx Proxy, PostgreSQL Studio, MariaDB/MySQL Studio, PHP & WordPress Toolkit, Multi-Tenant Hosting/WHM, Docker & Compose + Trivy CVE, PowerDNS Authoritative, S3/R2 Cloud Backup, Redis In-Memory Cache, Fail2Ban Intrusion Shield)
- [x] **Web Terminal**: Simulasi shell interaktif dengan command history & integrasi live state
- [x] **Services Manager**: Manajemen unit `systemd`, filter status, aksi start/stop/restart, modal view logs
- [x] **File Manager**: Breadcrumb navigasi path, tabel file responsif, preview/editor modal, buat folder/file baru
- [x] **Cron Jobs**: Daftar cron schedule, preset ekspresi, modal tambah job, run now
- [x] **Users & SSH Keys**: Manajemen user, role akses, tambah/hapus SSH public keys
- [x] **Firewall**: Status firewall, aturan port/protokol/source, modal tambah rule, quick presets
- [x] **Security Center & Live CIS/OWASP Audit (`/security`)**: Skor keamanan 0–100 real-time (host + seluruh plugin aktif + Trivy Docker Image CVE), 1-Klik Fix & Apply Enterprise Baseline, kontrol SSH/OS hardening (`unattended-upgrades`, `sysctl`, key-only SSH) serta Panel 2FA & IP/VPN Allowlist
- [x] **Phase 1.5 Enterprise Core Polish**: Halaman **Login 2FA/Passkey (`/login`)**, **Command Palette (`Ctrl+K`)**, **Immutable Audit Logs (`/audit`)** + export CSV/JSON, **Alert Channels (`/settings/notifications`)**, **Firewall Anti-Lockout**, **Sessions & Scoped API Tokens**, **File Manager `chmod`/Upload/Download**, **OS CVE Updates (`apt`/`dnf`)**, dan **Cron Execution Logs**
- [x] **Multi-Server Fleet (`/servers`) & Server Switcher**: Kelola banyak VPS node dengan state plugin/service/firewall/cron terisolasi per node + modal koneksi node baru (mTLS Agent / SSH Tunnel)
- [x] **i18n Multibahasa (Default English + Indonesian)**: Kamus type-safe di `web/src/lib/i18n/` dengan penggantian bahasa di Settings
- [x] **Settings Terkategori**: Navigasi kiri dengan sub-route terpisah (`/settings/general`, `/settings/appearance`, `/settings/plugins`, `/settings/advanced`)
- [x] **UI Testing Suite**: Vitest + `@testing-library/svelte` + `happy-dom` (`pnpm test`) dan Playwright E2E headless (`pnpm test:e2e`)
- [x] Verifikasi `pnpm check` (0 errors, 0 warnings), `pnpm test`, `pnpm test:e2e`, & `pnpm build` (static SPA output di `web/build/`)

---

## Phase 2: Rust Core Daemon & Headless Node Agent (`v0.2.0`)

Tujuan: Membangun **2 binary Rust ultra-ringan**:
- **`vpaneld`** (Control Plane, dengan `web/build/` ter-embed via feature `embed-ui` & flag `--headless`, serta isolasi dual-port `:8443` Admin & `:2083` Customer Portal).
- **`vpanel-agent`** (Headless Target VPS Agent, **0 KB WebUI**, Bearer/mTLS auth, khusus untuk VPS target agar konsumsi RAM & disk seminimal mungkin).

### Checklist Phase 2A (Selesai)
- [x] Cargo Workspace (`Cargo.toml`, `crates/vpanel-core`, `crates/vpaneld`, `crates/vpanel-agent`) dengan `profile.release` optimal (`opt-level = "z"`, LTO, `strip = true`)
- [x] `vpanel-core`: `MetricsCollector` berbasis `sysinfo` (CPU, RAM, Disk, Network Mbps, Load Avg, binary size & RSS memory, histori 24 titik + `broadcast` channel)
- [x] Endpoint nyata `GET /api/v1/health`, `GET /api/v1/system/summary`, `GET /api/v1/system/metrics`, dan `GET /ws/v1/system/metrics`
- [x] `vpaneld`: Dual-port listener (`:8443` Admin + `:2083` Customer Portal terisolasi tanpa API Admin), `rust-embed` opsional (`embed-ui` feature), dan flag `--headless`
- [x] `vpanel-agent`: Headless binary murni (0 KB UI) dengan proteksi `VPANEL_AGENT_TOKEN` Bearer auth
- [x] Auto-detect koneksi WebUI (`web/src/lib/api/client.ts`) ke live Rust daemon + fallback halus ke Mock Mode

### Checklist Phase 2B (Selesai)
- [x] **Auth & Session**: Argon2id + Signed `HttpOnly` Cookie (`vpanel_session`) + RFC 6238 6-digit 2FA TOTP (`/api/v1/auth/login`, `/logout`, `/me`, `/sessions`)
- [x] **Terminal**: PTY Linux asli (`portable-pty`) di-bridge secara asinkron ke WebSocket `/ws/v1/terminal` (input + resize + Ctrl+C)
- [x] **Systemd**: Integrasi `systemctl` (`list-units`, `start`/`stop`/`restart`/`reload`) & `journalctl` nyata dengan validasi ketat nama unit
- [x] **Files**: Safe filesystem API (`SafeFs`) dengan proteksi path traversal sandbox (`VPANEL_FILES_ROOT`), baca/tulis UTF-8, `mkdir`, hapus, & `chmod`
- [x] **Firewall & Cron**: Integrasi `ufw`/`nftables` (+ Anti-Lockout Guard SSH 22 & panel 8443) serta parser/editor `crontab` tervalidasi
- [x] **Multi-Node Proxy**: `vpaneld` mendaftarkan & meneruskan request terautentikasi ke remote headless `vpanel-agent` (`/api/v1/fleet/nodes/{id}/proxy/*`)

---

## Phase 3: Plugin Engine & Registry (`v0.3.0` — Selesai)

Tujuan: Mengaktifkan ekosistem plugin dinamis yang benar-benar bisa diunduh, diverifikasi secara kriptografi, dan dipasang tanpa memperbesar binary core.

- [x] Definisi & parser manifest `plugin.toml` (`sdk_api = 1`) + verifikasi integritas **SHA-256** & tanda tangan **Ed25519** (`ed25519-dalek`) pada arsip `.vpkg` dengan proteksi anti-zip-slip / path-traversal.
- [x] Registry `.vpkg` bertanda tangan (`PluginEngine` di `crates/vpanel-core/src/plugins.rs`, aktif di `vpaneld` & headless `vpanel-agent`).
- [x] **Permission Diff Guard** (HTTP `409 Conflict` jika update meminta path/port/unit baru tanpa persetujuan eksplisit) + anti-downgrade Semver.
- [x] **Atomic Symlink Releases & 1-Click Rollback** (`installed/<id>/releases/<ver>/` + swap atomic `current -> releases/<ver>`).
- [x] **Versioned UI Asset Server** (`/api/v1/plugins/{id}/assets/{version}/{*path}` dengan `Cache-Control: immutable`) & sinkronisasi penuh dengan WebUI Plugin Store.

---

## Phase 4: Ekosistem Plugin Resmi (`v0.4.0`)

Plugin prioritas pertama yang tersedia di registry resmi:
1. [x] **`vpanel-plugin-nginx`** (`crates/vpanel-plugin-nginx`) — Sidecar Rust mandiri di balik Unix Domain Socket IPC (`/api/v1/plugins/nginx-proxy/proxy/*`), generator virtual host nyata (`static`, `reverse-proxy`, `load-balancer`), header keamanan & WAF bad-bot, validasi `nginx -t` + auto-revert, dan zero-downtime `nginx -s reload`.
2. [ ] `vpanel-plugin-mail` — Full Mail Stack (Postfix, Dovecot, Rspamd, DKIM/SPF/DMARC helper, Webmail).
3. [ ] `vpanel-plugin-postgres` — PostgreSQL Server, Database, Roles, & Backup dump.
4. [x] **`vpanel-plugin-docker`** (`crates/vpanel-plugin-docker`) — Sidecar Rust mandiri yang berbicara langsung ke `/var/run/docker.sock` via HTTP/1.1 Unix Domain Socket (list/deploy/start/stop/restart/remove container + Self-Protection Guard, Compose stacks, images, volumes, real logs decoder, prune, dan CIS Image Security Audit `USER root`/`:latest`/ENV secret detector).
5. [ ] `vpanel-plugin-backup` — Incremental Backup (Restic/Borg) ke S3 / Cloudflare R2 / SFTP.
6. [ ] `vpanel-plugin-dns` — Authoritative DNS (PowerDNS / Bind9) & manajemen zone records.
