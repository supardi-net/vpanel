# Changelog

Semua perubahan penting pada proyek **vPanel** akan didokumentasikan di file ini.

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/), dan proyek ini menggunakan [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- **Phase 4 — Official Plugin Sidecar #2: `vpanel-plugin-docker` (Real Docker Engine Socket + CIS Audit)**:
  - **`crates/vpanel-plugin-docker`**: Binary sidecar Rust mandiri tanpa dependensi CLI `docker` yang berbicara langsung ke `/var/run/docker.sock` lewat HTTP/1.1 Unix Domain Socket (listing container, Compose stacks, images, volumes, deploy container hardened `no-new-privileges` + `Memory` limit, start/stop/restart/remove dengan **Self-Protection Guard** anti-matikan `vpanel-control`, decoder multiplexed logs, prune nyata, serta **CIS Image Security Audit** yang memeriksa `USER root`, `:latest`, dan kebocoran secret di `Config.Env`).
  - **Bundling `.vpkg` & WebUI Docker Studio Live**: Otomatis dikemas & ditandatangani Ed25519 di `vpanel-plugin-docker-engine-2.1.0.vpkg`, disambungkan ke `/plugins/docker-engine/*`, dan terverifikasi live di Docker Sandbox (`scripts/test-sandbox.sh`).
- **Local HTTPS / TLS 1.3 Testing (`mkcert` + Port `443` + Force HTTPS/HSTS di `vpanel-plugin-nginx`)**:
  - Menambahkan subperintah `./scripts/setup-local-tld.sh tls` untuk membuat sertifikat wildcard lokal terpercaya (`*.test`, `*.vpanel.test`) via `mkcert` ke `deploy/docker/certs/` (di-gitignore agar private key tidak pernah masuk Git).
  - Mengupgrade `vpanel-plugin-nginx` untuk otomatis menghasilkan blok `listen 443 ssl http2;`, `ssl_protocols TLSv1.3;`, header `Strict-Transport-Security` (HSTS), dan redirect `301 https://` saat Auto-SSL aktif dan sertifikat domain/wildcard tersedia.
  - Menambahkan reverse proxy HTTPS TLS 1.3 otomatis di Docker Sandbox (`deploy/docker/entrypoint-control.sh` + port `127.0.0.1:443:443`) untuk `https://panel.vpanel.test`, `https://portal.vpanel.test`, dan semua situs `.test` buatan vPanel.
- **Phase 4 — Official Plugin Sidecar #1: `vpanel-plugin-nginx` & Unix Domain Socket IPC (`v0.4.0`)**:
  - **Sidecar Supervisor & Unix Socket IPC Proxy (`crates/vpanel-core/src/plugins.rs`, `router.rs`)**: Menjalankan binary plugin sidecar secara terisolasi (`installed/<id>/current/<entrypoint>`) pada Unix Domain Socket `run/<id>.sock` dengan proxy HTTP/1.1 di `ANY /api/v1/plugins/{id}/proxy/{*rest}` (berfungsi baik lokal maupun lewat Multi-Node Fleet Proxy ke remote headless `vpanel-agent`) serta pembungkusan otomatis binary sidecar ke dalam `.vpkg` bertanda tangan Ed25519.
  - **`crates/vpanel-plugin-nginx`**: Binary sidecar Rust resmi pertama untuk manajemen **Nginx Virtual Hosts** (`static`, `reverse-proxy`, `load-balancer`), scaffold `index.html`, security headers & WAF bad-bot (`403`), global `server_tokens off`, validasi `nginx -t` + auto-revert saat gagal, dan zero-downtime `nginx -s reload`.
  - **WebUI Nginx Studio & Live Port 80 Sandbox**: Halaman `/plugins/nginx-proxy/*` terhubung langsung ke sidecar Unix Socket, dan Docker Sandbox mengekspose port `127.0.0.1:80:80` sehingga domain `.test` buatan vPanel (mis. `http://tokobagus.test`) langsung aktif di browser!
- **Local Wildcard TLD Helper (`scripts/setup-local-tld.sh`)**: Skrip CLI developer untuk memasang/mengecek/menghapus split-DNS lokal `*.test -> 127.0.0.1` (`dnsmasq` + `systemd-resolved` pada dummy interface `vpanel0` + unit `systemd` persisten saat reboot tanpa mengganggu DNS internet/DoT host).
- **SQLite Persistence & Full Live Core WebUI Wiring**:
  - **SQLite State (`crates/vpaneld/src/db.rs`)**: Persistensi permanen berbasis `rusqlite` (bundled, 0 dependensi OS) di `VPANEL_DATA_DIR/vpanel.db` untuk daftar node Multi-Server Fleet (`fleet_nodes`) dan **Immutable Audit Logs** (`/api/v1/audit`).
  - **Full Live Core WebUI**: Menghubungkan halaman **Multi-Server Fleet (`/servers` + Server Switcher)** ke node headless `vpanel-agent` nyata (termasuk proxy metrik, plugin `.vpkg`, file, firewall, & cron lintas node), **File Manager (`/files`)** langsung ke `SafeFs` Rust (browse, edit/save, mkdir, upload, download, `chmod`, delete), **Firewall & Cron CRUD**, **Services `journalctl` Logs**, serta **SQLite Audit Logs (`/audit`)**.
- **Phase 3 — Real Signed `.vpkg` Plugin Engine & Versioned UI Asset Server (`v0.3.0`)**:
  - **`crates/vpanel-core/src/plugins.rs`**: Engine plugin lengkap untuk Control Plane (`vpaneld`) dan Headless Agent (`vpanel-agent`) yang mengemas & memverifikasi arsip `.vpkg` (`tar.gz` berisi `plugin.toml`, `ui/entry.js`, `bin/`) dengan **SHA-256** + tanda tangan kriptografi **Ed25519 (`ed25519-dalek`)** serta proteksi anti-zip-slip / path-traversal.
  - **Atomic Releases & 1-Click Rollback**: Layout direktori `installed/<id>/releases/<version>/` dengan perpindahan symlink `current` secara atomic dan penyimpanan rilis sebelumnya untuk rollback 1-klik.
  - **Permission Diff Guard & Anti-Downgrade**: Update yang meminta izin baru (`filesystem`, `systemd_units`, `network_ports`, `os_packages`, `require_root_helper`) ditolak (`HTTP 409 Conflict`) hingga disetujui eksplisit (`approvePermissionDiff: true`), disertai validasi Semver monotonik.
  - **Plugin REST API & Immutable UI Asset Server**: Endpoint `/api/v1/plugins`, `/install`, `/update`, `/rollback`, `/toggle`, `/restart`, `DELETE /api/v1/plugins/{id}`, dan `/api/v1/plugins/{id}/assets/{version}/{*path}` (`Cache-Control: immutable`) — tersedia lokal maupun lewat Multi-Node Fleet Proxy.
  - **WebUI Live Plugin Store Integration**: `web/src/lib/api/client.ts` & `panelStore` kini menyinkronkan status plugin on-disk dari `vpaneld` dan menjalankan install/update/rollback/toggle/restart/uninstall nyata pada mode Live Daemon.
- **Multi-VPS Docker Sandbox Lab (`docker-compose.sandbox.yml`, `deploy/docker/`, `scripts/test-sandbox.sh`)**:
  - Multi-stage `Dockerfile` (`node:22-bookworm-slim` → `rust:1-bookworm` → `debian:bookworm-slim`) dengan 2 target image terpisah (`control-plane` & `headless-agent` 0 KB UI) yang 100% bebas masalah kompatibilitas glibc antar distro.
  - Lab 3-node lokal (`vpanel-control` di `:8443`/`:2083` + 2 node headless `vpanel-edge-sg` & `vpanel-edge-eu` di jaringan privat `vpanel-fleet`) lengkap dengan seed sandbox `/srv/vpanel-sandbox`, `crontab`, `ufw`, healthcheck, dan skrip verifikasi otomatis `scripts/test-sandbox.sh`.
- **Phase 2B — Real Linux Core APIs & Multi-Node Fleet Proxy (`v0.2.0`)**:
  - **Auth & Session (`crates/vpanel-core/src/auth.rs`)**: Autentikasi Argon2id nyata + token sesi HMAC-SHA256 dalam cookie `HttpOnly; SameSite=Lax` (`vpanel_session`) + verifikasi **RFC 6238 6-digit 2FA TOTP** (`/api/v1/auth/login`, `/logout`, `/me`, `/sessions`).
  - **Real Linux PTY WebSocket Terminal (`crates/vpanel-core/src/terminal.rs`)**: PTY asli berbasis `portable-pty` di-bridge secara asinkron ke `/ws/v1/terminal` (mendukung input interaktif, resize terminal, dan Ctrl+C) serta terhubung otomatis di halaman WebUI `/terminal` saat mode Live Daemon aktif.
  - **Systemd & Journalctl (`crates/vpanel-core/src/systemd.rs`)**: Listing unit layanan nyata (`systemctl list-units`), baca log (`journalctl`), dan aksi `start|stop|restart|reload` dengan validasi karakter nama unit anti-injeksi.
  - **Safe Filesystem API (`crates/vpanel-core/src/files.rs`)**: Sandbox root (`VPANEL_FILES_ROOT`) dengan kanonikalisasi ketat anti-path-traversal (`..`), list direktori, baca/tulis UTF-8 (batas 2 MiB), `mkdir`, hapus, dan `chmod` oktal Unix.
  - **Firewall & Cron (`crates/vpanel-core/src/firewall.rs`, `cron.rs`)**: Integrasi `ufw`/`nftables` lengkap dengan **Anti-Lockout Guard** (memblokir deny SSH `22` / panel `8443`) serta pembacaan/validasi/penambahan/penghapusan `crontab`.
  - **Multi-Node Fleet Proxy (`crates/vpaneld/src/fleet.rs`)**: Registrasi & readiness-probe remote `vpanel-agent` (`/api/v1/fleet/nodes`) serta proxy request terautentikasi (`/api/v1/fleet/nodes/{id}/proxy/*`) dari Control Plane ke VPS target headless.
  - **WebUI Live Integration**: `web/src/lib/api/client.ts`, `panelStore`, `/login`, dan `/terminal` kini mendukung autentikasi Argon2id, live PTY terminal, dan sinkronisasi layanan/firewall/cron nyata dari `vpaneld`.
- **Multi-Server Fleet Management (`/servers`)**: Manajemen banyak VPS node dari satu panel dengan Server Switcher di sidebar, state plugin/service/firewall/cron/files terisolasi per node, 3 node contoh (Jakarta Primary, Singapore Mail & DNS, Frankfurt DB), serta modal *Add Server* lengkap dengan perintah instalasi agen Rust 1-baris.
- **Multilingual i18n (`web/src/lib/i18n/`)**: Dukungan multibahasa type-safe dengan **English (`en`)** sebagai bahasa default utama dan **Bahasa Indonesia (`id`)**, tersinkron ke `<html lang>` & `localStorage`.
- **Categorized Settings Routes**: Memisahkan pengaturan ke sub-route dengan navigasi kategori di kiri (`/settings/general`, `/settings/appearance`, `/settings/plugins`, `/settings/advanced`) dan menjaga Topbar tetap minimalis (tanpa shortcut plugin update atau language switcher di navbar).
- **UI Testing Suite**: Unit & component testing cepat menggunakan **Vitest + `@testing-library/svelte` + `happy-dom`** (`pnpm test`) serta E2E browser testing headless menggunakan **Playwright** (`pnpm test:e2e`).
- **Phase 2A — Rust Core Daemon (`vpaneld`) & Headless Target VPS Agent (`vpanel-agent`)**:
  - Inisialisasi Cargo Workspace (`Cargo.toml`, `crates/vpanel-core`, `crates/vpaneld`, `crates/vpanel-agent`) dengan `profile.release` ultra-ringan (`opt-level = "z"`, LTO, `strip = true`).
  - **`crates/vpanel-core`**: `MetricsCollector` berbasis `sysinfo` untuk membaca metrik Linux nyata (CPU, RAM, Disk, Network RX/TX Mbps, Load Average, uptime, binary size & RSS memory) + streaming WebSocket `/ws/v1/system/metrics` dan REST `/api/v1/health`, `/api/v1/system/summary`, `/api/v1/system/metrics`.
  - **`crates/vpaneld` (Control Plane)**: Dual-port Axum listener (`:8443` Admin + `:2083` Customer Hosting Portal terisolasi tanpa API Admin), embedding `web/build/` via `rust-embed` (opsional lewat Cargo feature `embed-ui`), serta flag runtime `--headless`.
  - **`crates/vpanel-agent` (Headless Node Agent)**: Binary khusus VPS target dengan **0 KB WebUI**, tidak membuka port browser publik, dan dilindungi `VPANEL_AGENT_TOKEN` Bearer auth di `:9443`.
  - **Auto-Detect Live Rust Backend di WebUI**: `web/src/lib/api/client.ts` & `panelStore` otomatis mendeteksi dan streaming metrik nyata saat WebUI disajikan oleh `vpaneld` (atau `VITE_VPANEL_API_URL`), sambil tetap 404-free pada mode Mock development.
- **User Account Menu, Logout Confirmation, & Admin/Hosting Port Separation (`:8443` vs `:2083`)**:
  - Menambahkan dropdown **User Account Menu** (avatar + username) di Topbar Admin & Customer Portal lengkap dengan modal konfirmasi native `<dialog>` **Confirm Sign Out** sebelum logout.
  - Memisahkan port jaringan **Admin vPanel/WHM (`8443` — dapat dikunci ke VPN/IP Allowlist)** dengan **Customer Hosting Portal (`2083` — public HTTPS khusus klien)** di `/settings/general`, `/login`, `/portal/login`, Firewall plugin `hosting-tenants`, URL reset password, serta validasi anti-tabrakan port.
- **Admin Logout & Isolated Customer Hosting Portal (`/portal/login` & `/portal`)**:
  - Menambahkan tombol **Sign Out** di Topbar admin yang mencatat event audit dan mengarahkan ke `/login`.
  - Membangun halaman **Customer Hosting Login (`/portal/login`)** dengan demo quick-fill akun klien, proteksi akun *Suspended* (menampilkan alasan suspend), dan **Forgot Password** terhubung ke System Mailer.
  - Membangun **Customer Hosting Portal (`/portal`)** ala cPanel terisolasi penuh (tanpa Sidebar Admin/Multi-Server), menampilkan kuota Disk/BW/Inodes/cgroups, Domains CRUD, WordPress/PHP + *WP-Admin SSO*, Webmail SSO, SFTP URI, *Feature List enforcement*, logout klien, serta **Admin SSO Impersonation Banner** langsung dari WHM.
- **Centralized System Outbound Mailer (`/settings/notifications`) & Smart Reset Fallback**: Menambahkan konfigurasi **System Outbound SMTP Mailer** terpusat (1 konfigurasi dipakai bersama oleh Core & semua plugin — mendukung *External SMTP Relay* dengan preset Resend/SES/Postmark/Brevo, *Auto-Use Local `mail-suite` Plugin*, atau *Disabled / Manual Fallback Link*) yang langsung terhubung dengan modal **Reset Password** di WHM Customer Accounts.
- **WhatsApp Alerts, SFTP Chroot / FTPS, & Inbound CI/CD Deploy Webhooks**:
  - **WhatsApp Notifications (`/settings/notifications`)**: Menambahkan provider **WhatsApp** dengan pilihan gateway (*WAHA / Evolution API Self-Hosted*, *Meta WhatsApp Cloud API*, *Fonnte*) berdampingan dengan Telegram, Discord, Slack, Email, dan SIEM Webhook.
  - **SFTP Chroot & FTPS Accounts (`/files` → tab *SFTP / FTPS Accounts*)**: Pembuatan akun transfer file *chrooted* per direktori (`internal-sftp` port 22 direkomendasikan atau FTPS Explicit TLS port 21, plain FTP diblokir), salin FileZilla URI, lock/unlock, dan kuota disk.
  - **Inbound Deploy Webhooks (`/settings/webhooks`)**: Endpoint auto-deploy untuk **GitHub Actions, GitLab CI, Gitea, dan Custom CI** dengan verifikasi tanda tangan **HMAC-SHA256 (`X-Hub-Signature-256`)**, generator snippet **GitHub Actions YAML** siap pakai, rotasi secret, **Test Deploy**, dan riwayat **Delivery History**.
- **Hosting Ecosystem Plugins ala cPanel/CyberPanel (Total 11/11 Official Enterprise Plugins)**:
  - **MariaDB / MySQL Studio (`/plugins/mariadb-db/*`)**: Databases (`utf8mb4`), 1-klik **Web DB Explorer SSO (Adminer)** tanpa ekspos URL publik, Least-Privilege Users (`127.0.0.1`), 1-klik InnoDB RAM presets (*WordPress Shared / WooCommerce / Dedicated DB*), dan Slow Query Inspector.
  - **PHP & WordPress Toolkit (`/plugins/php-wordpress/*`)**: 1-klik **WordPress / Laravel Installer** (auto-SSL, LSCache/FastCGI, auto WP hardening XML-RPC & `/uploads`), **WP-Admin SSO**, **Clone to Staging** + *Push Staging → Production*, dan **Multi-PHP 8.2/8.3/8.4 FPM Runtimes** (OPcache JIT, memory/upload limit, extensions).
  - **Hosting Accounts & Packages — WHM (`/plugins/hosting-tenants/*`)**: Multi-tenant customer accounts lengkap dengan pencarian/filter (*Active/Suspended/Resellers*), **drill-down per akun (`/accounts/[username]`)** berisi meter Disk/Bandwidth/Inode/cgroups v2, **Upgrade/Downgrade Package**, **Reseller mode**, **Full Account Backup/Migrate (`.tar.zst`)**, Addon Domains CRUD sesuai kuota, modal **Suspend Reason**, **Customer Portal Preview (cPanel SSO)**, **Edit/Delete Hosting Packages + Feature List** (SSH, WP Staging, Git Auto-Deploy, Redis, Cron, Webmail), serta **WHMCS / FOSSBilling API** interaktif (*Rotate Key*, *Callback URL*, *Provisioning Simulator & Logs*).
  - **Webmail SSO di Mail Server**: Tombol 1-klik **Webmail (SnappyMail / Roundcube)** langsung dari setiap baris mailbox.
  - **Security Center Integration**: Audit live otomatis untuk MariaDB (`127.0.0.1` + TLS) dan WordPress Hardening (XML-RPC & blokir eksekusi PHP di `/uploads`).
- **Phase 1.5 Enterprise Core Upgrade (100% Core Enterprise-Ready)**:
  - **Zero-Trust Login (`/login`)**: Halaman login terpisah mendukung 1-klik **WebAuthn Passkey / Hardware Key** serta **Password + 2FA TOTP 6-digit**.
  - **Command Palette (`Ctrl+K` / `⌘K`)**: Lompat cepat antar rute core, plugin aktif, ganti VPS node, hingga aksi cepat (Security Scan, Theme, Login/Lock).
  - **Immutable Global Audit Logs (`/audit`)**: Riwayat audit terpusat dengan filter kategori/status, pencarian, dan tombol **Export CSV & JSON** (otomatis terisi setiap aksi di panel).
  - **Alert Channels & SIEM Webhooks (`/settings/notifications`)**: Konfigurasi notifikasi **Telegram, Slack, Discord, Email, dan Custom SIEM Webhook** lengkap dengan tombol **Test Alert**.
  - **Dashboard Security & OS Patches Strip**: Ringkasan live **Security Posture Score** & **OS Security CVE Updates** langsung di Dashboard.
  - **Upgrade Fitur Core**: Firewall **Anti-Lockout Guard** (port SSH & panel terkunci aman) + Default Policy switcher; Users & SSH dengan status **2FA/Passkey**, tab **Active Sessions (Revoke)**, & **Scoped API Tokens (copy-once secret)**; File Manager dengan pencarian, **Upload/Download**, & modal visual **`chmod`/`chown`**; Services dengan tab **OS Security CVE Updates (`apt`/`dnf`)** terpisah dari `.vpkg` + filter log; Cron Jobs dengan modal **Execution Output & Exit Code Logs**.
- **Docker Image CVE & Supply-Chain Audit (Trivy-style)**: Menambahkan pemindaian kerentanan image di `/plugins/docker-engine/images` (deteksi Critical/High/Medium CVE per paket, cek `USER root`, `:latest` tag, leaked secrets, dan Cosign signature), modal laporan CVE lengkap dengan tombol **Pull Patched Tag**, serta integrasi langsung ke skor **Security Center (`/security`)**.
- **Security Center & Live CIS/OWASP Audit (`/security`)**: Menambahkan mesin audit keamanan real-time yang menghitung **Security Posture Score (0–100 + Grade A+–F)** dari kondisi host (SSH Key-Only, Disable Root SSH, Unattended CVE Upgrades, Kernel `sysctl`, 2FA Panel, Firewall, Plugin Signature) dan seluruh plugin aktif secara dinamis (Nginx WAF, PostgreSQL Localhost/TLS, Redis Localhost/ACL, Docker CIS, Mail SPF/DKIM/DMARC, PowerDNS DNSSEC, S3 Off-Site Backup), lengkap dengan **1-Klik Fix**, **Apply Enterprise Baseline**, dan **Panel IP/VPN Allowlist**.
- **Enterprise Atomic Plugin Update & Rollback**: Memperbarui spesifikasi [PLUGIN_SPEC.md](docs/PLUGIN_SPEC.md) (6 pilar: paket terpadu `.vpkg` `bin/` + `ui/entry.js`, `sdk_api`, Ed25519+SHA-256, Atomic Symlink Switch, Permission Diff Guard, isolasi OS package) serta menerapkan **Modal Review Update** (Changelog, rincian backend+UI, Permission Diff approval wajib saat ada izin baru, catatan isolasi OS package), pipeline update atomic 5-tahap, dan tombol **Rollback 1-Klik** di Plugin Store & header Workspace (`PluginShell`).
- **Enterprise Plugins Lengkap (8/8 Plugin Siap Produksi)** dengan reusable [PluginShell](web/src/lib/components/plugins/PluginShell.svelte):
  - **Nginx & Auto-SSL (`/plugins/nginx-proxy/*`)**: Sites + drill-down per site (Routing, SSL/HSTS/HTTP3, WAF/Rate Limit, Custom Directives, `nginx -t`), SSL Certificates (ACME Renew), Global Security/WAF presets, dan Access/WAF Logs.
  - **PostgreSQL Studio (`/plugins/postgres-db/*`)**: Databases + drill-down per database (Extensions 1-klik, SQL Dump/Restore, TLS Connection Strings), Roles (SCRAM-SHA-256), Access Control (`pg_hba.conf` + localhost/VPC toggle), dan Auto-Performance Tuning sesuai RAM host.
  - **Docker & Compose (`/plugins/docker-engine/*`)**: Containers + drill-down per container (Live Logs, Masked Secrets/Env, Resource/Security Caps), Compose Stacks dengan 1-click starter templates, Images & Volumes Prune, serta CIS Daemon Hardening.
  - **PowerDNS Authoritative (`/plugins/powerdns/*`)**: DNS Zones dengan starter template (*Web + Mail*, *Web Only*, *Blank*) + drill-down per zone (`/zones/[zone]`, CRUD record, 1-klik Let's Encrypt CAA, DS Record copy), DNSSEC ECDSA P-256 management, dan Nameserver & AXFR allowlist.
  - **S3 / R2 Cloud Backup (`/plugins/s3-backup/*`)**: Scheduled Restic Backup Policies dengan GFS retention & 1-klik *Run Now*, Snapshots & Point-in-Time Restore, Multi-Provider Targets (Cloudflare R2, AWS S3, Backblaze B2, SFTP), dan Zero-Knowledge AES-256 Encryption Vault.
  - **Redis In-Memory Cache (`/plugins/redis-cache/*`)**: Memory Guard (`maxmemory` + 4 preset eviction), Localhost-only & disable legacy `default` user hardening, Redis 7 per-app ACL Users + key namespace isolation, Persistence profile (*Off / RDB / AOF Everysec* + `BGSAVE`), dan Slowlog Inspector.
  - **Fail2Ban Intrusion Shield (`/plugins/fail2ban-shield/*`)**: 1-klik Security Posture presets (*Standard / Aggressive / Paranoid*), tuning & toggle per-service Jail (`sshd`, `nginx-botsearch`, `postfix-sasl`, `dovecot`), Active Banned IPs + manual ban/unban, Trusted Allowlist (`ignoreip`) dengan proteksi loopback, dan filterable Ban Action Logs.
- **Enterprise Mail Server Suite (`/plugins/mail-suite/*`)**: Refactor penuh ke arsitektur sub-navigasi kiri (*Domains*, *Mail Queue*, *Anti-Spam / Rspamd*, *SMTP & Security / Relay*, *Mail Logs*) + halaman drill-down per-domain (`/plugins/mail-suite/domains/[domain]`) yang terpisah dari Nginx dengan *Mailboxes* + panduan *Client Setup (IMAP/SMTP)*, *Aliases*, *DNS & DKIM Key Rotation (2048/4096-bit)*, dan *Domain Rate Limits*.
- **Plugin Workspace Modals & Restart**: Modal `<dialog>` berbasis schema untuk menambah resource di seluruh plugin serta tombol **Restart** service plugin di header workspace.
- **Mini Icon-Rail Sidebar & Loading Skeletons**: Toggle sidebar desktop kini menyusut menjadi mini icon-rail (`w-16`) lengkap dengan floating hover tooltip, serta menambahkan komponen shimmer `Skeleton` & `PageSkeleton` yang muncul saat berpindah VPS node.
- **All-In-One Showcase Node**: Menambahkan node demo ke-4 (`allinone-jkt-04.vpanel.dev`) dengan seluruh 8 plugin terpasang & aktif.

### Fixed
- Membungkus `.vp-input`, `.vp-btn`, dan `.vp-card` ke dalam `@layer components` agar utility Tailwind v4 (`pl-9`, `p-1.5`, dll) tidak tertimpa dan ikon pencarian tidak bertumpuk dengan teks.
- Merapikan layout header halaman `/servers` agar tombol **Add Server** sejajar di pojok kanan atas dan KPI stats berada pada baris 3 kolom tersendiri.
- Menambahkan static `/favicon.svg` langsung di `src/app.html` untuk menghilangkan error 404 `/favicon.ico` di browser.

### Planned
- Phase 2: Inisialisasi backend core daemon Rust (`vpaneld`) menggunakan `axum`, `tokio`, dan `sysinfo`.
- Phase 2: Embedding static build SvelteKit (`web/build`) ke dalam binary Rust via `rust-embed`.
- Phase 3: Implementasi Plugin Engine, signature verification, dan registry unduhan plugin resmi.

## [0.1.0] - 2026-12-29

### Added
- **Dokumentasi & AI Context**: Menambahkan `README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/PLAN.md`, `docs/ARCHITECTURE.md`, dan `docs/PLUGIN_SPEC.md`.
- **Fondasi WebUI (`web/`)**: Inisialisasi SvelteKit (Svelte 5 Runes), TypeScript, Tailwind CSS v4, `@lucide/svelte`, dan `@sveltejs/adapter-static` untuk output SPA yang siap di-embed ke binary Rust.
- **Sistem Tema Modern**: Dukungan Dark/Light/System berbasis CSS `color-scheme` & `light-dark()` dengan FOUC prevention, sync antar tab, toggle cepat di header, dan kontrol 3-state di Settings.
- **Mock API & Plugin State Engine**: Layer kontrak TypeScript (`web/src/lib/api/`) + store reaktif Svelte 5 dengan simulasi download/install/update/enable/disable/uninstall plugin yang persisten di `localStorage`.
- **Halaman Core WebUI**:
  - **Dashboard & System Monitor**: Metrik real-time CPU, RAM, Disk, Network, aktivitas terbaru, dan slot widget dinamis dari plugin yang aktif.
  - **Plugin Marketplace & Manager**: Katalog plugin modular (Mail Server, Nginx Proxy, PostgreSQL, Docker Engine, PowerDNS, S3 Backup, Fail2Ban, Redis), simulasi progres unduhan, filter kategori, inspeksi permission & ukuran paket.
  - **Dynamic Plugin Workspace (`/plugins/[id]`)**: Host antarmuka dinamis untuk plugin yang sudah terpasang & aktif, muncul otomatis di sidebar.
  - **Web Terminal**: Emulator terminal interaktif (simulasi shell Linux dasar: `help`, `ls`, `uname`, `free`, `df`, `uptime`, `vpanel plugins`, `clear`, dll).
  - **Services Manager (`systemd`)**: Kontrol start/stop/restart/enable-at-boot serta inspeksi log unit service.
  - **File Manager**: Browser direktori, preview/edit file teks, buat file/folder, dan info permission.
  - **Cron Jobs**: Daftar jadwal cron, preset ekspresi, toggle aktif/nonaktif, dan eksekusi manual.
  - **Users & SSH Keys**: Manajemen akun OS/panel, role, dan public SSH keys.
  - **Firewall**: Manajemen aturan inbound/outbound (UFW/nftables style) dan toggle status firewall.
  - **Settings**: Konfigurasi host, tema 3-state, channel registry plugin, dan reset demo state.
