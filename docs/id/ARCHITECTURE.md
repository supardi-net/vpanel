# Arsitektur Sistem — vPanel

> [English](../ARCHITECTURE.md) | **Bahasa Indonesia**

## 1. Prinsip Desain Utama

1. **Core Sangat Ringan & Headless Target Nodes**:
   - **Control Plane (`vpaneld`)**: Binary Rust utama dengan embedded WebUI (`rust-embed`, bisa dimatikan lewat `--no-default-features` atau `--headless`), melayani Admin/WHM di `:8443` dan Customer Hosting Portal terisolasi di `:2083`, didukung SQLite bundled (`vpanel.db`).
   - **Headless Target Agent (`vpanel-agent`)**: Binary khusus untuk VPS target dengan **0 KB WebUI** — tidak meng-embed aset frontend dan tidak membuka port browser publik; hanya mengekspos API/WebSocket internal di `:9443` yang dilindungi Bearer token / mTLS / SSH Tunnel / WireGuard.
2. **Arsitektur Plugin Modular Bertanda Tangan (`.vpkg`)**:
   - Semua layanan domain besar (Nginx, Docker, Mail, PostgreSQL, MariaDB, Redis, PowerDNS, S3 Backup, PHP/WordPress, Fail2Ban, WHM Hosting) didistribusikan sebagai arsip `.vpkg` bertanda tangan kriptografis (Ed25519 + SHA-256), dipasang on-demand, dan dijalankan sebagai proses sidecar terisolasi di balik Unix Domain Socket.
3. **API-First Frontend**:
   - SvelteKit 5 SPA berkomunikasi melalui kontrak API terdefinisi (`/api/v1/*` dan `/ws/v1/*`). Saat disajikan oleh `vpaneld` (atau memakai `VITE_VPANEL_API_URL`), WebUI otomatis mendeteksi `/api/v1/health` dan beralih dari Mock Mode ke **Live Rust Daemon**.
4. **Zero-Runtime Frontend Deployment**:
   - SvelteKit dikompilasi menjadi aset statis murni (`web/build/`) yang di-embed ke dalam `vpaneld`. Pengguna cukup menjalankan 1 binary Rust tanpa perlu menginstal Node.js di VPS produksi.

---

## 2. Diagram Arsitektur Target (Control Plane + Sidecars + Headless Agents)

```text
+-----------------------------------------------------------------------+
|                           Browser (WebUI SPA)                         |
|    Admin/WHM (:8443)    |   Isolated Customer Hosting Portal (:2083)  |
+------------+------------+----------------------+----------------------+
             | HTTPS + WS                        | HTTPS (Portal Only)
+------------v-----------------------------------v----------------------+
|                vpaneld (Control Plane Rust Binary)                    |
|  +-----------------------+  +--------------------------------------+  |
|  | Embedded Static UI    |  | vpanel-core + SQLite (vpanel.db)     |  |
|  | (optional embed-ui)   |  | sysinfo | Argon2id/TOTP | PTY | SafeFs|  |
|  | --headless supported  |  | systemd | ufw | cron | Security Audit |  |
|  +-----------------------+  | Alerts | SMTP Mailer | HMAC Webhooks |  |
|                             +-------------------+------------------+  |
|  +----------------------------------------------v------------------+  |
|  | Signed .vpkg Plugin Engine & Unix Socket Sidecar Supervisor     |  |
|  |   ├─ run/nginx-proxy.sock   -> vpanel-plugin-nginx              |  |
|  |   └─ run/docker-engine.sock -> vpanel-plugin-docker             |  |
|  +-----------------------------------------------------------------+  |
+----------------------------------+------------------------------------+
                                   | Bearer / mTLS / WireGuard / SSH Tunnel
          ┌────────────────────────┴────────────────────────┐
          ▼                                                 ▼
+-------------------------------+         +-------------------------------+
| vpanel-agent (:9443)          |         | vpanel-agent (:9443)          |
| Target VPS — 0 KB WebUI       |         | Target VPS — 0 KB WebUI       |
| sysinfo + Core APIs + Plugins |         | sysinfo + Core APIs + Plugins |
+-------------------------------+         +-------------------------------+
```

### 2.1 Struktur Cargo Workspace (`crates/`)

```text
Cargo.toml                    # Rust Workspace (profile.release: opt-level="z", LTO, strip)
crates/
├── vpanel-core/              # Shared engine: config, sysinfo MetricsCollector, Argon2id/TOTP auth,
│                             # PTY terminal, systemd, SafeFs, firewall, cron, audit keamanan Linux,
│                             # signed .vpkg plugin engine + Unix socket sidecar supervisor
├── vpaneld/                  # Control Plane: dual-port :8443/:2083, SQLite (fleet, audit, time-series,
│                             # alerts, mailer, deploy webhooks, hosting), Internal Fleet mTLS CA,
│                             # Verified SHA-256 Self-Update Engine, Fleet Proxy, rust-embed UI
├── vpanel-agent/             # Headless Target VPS Agent: 0 KB WebUI, Bearer + native rustls mTLS
├── vpanel-plugin-nginx/      # Sidecar Resmi #1: Vhost Nginx, TLS 1.3/HSTS, ACME v2 Auto-SSL, WAF
├── vpanel-plugin-docker/     # Sidecar Resmi #2: /var/run/docker.sock, Compose YAML & CIS Audit
├── vpanel-plugin-postgres/   # Sidecar Resmi #3: PostgreSQL Studio + Adminer-lite SQL & Table Browser
├── vpanel-plugin-backup/     # Sidecar Resmi #4: Backup terenkripsi Restic AES-256 (S3/R2/SFTP/Local)
├── vpanel-plugin-mail/       # Sidecar Resmi #5: Postfix + Dovecot mail_crypt + OpenDKIM + Rspamd + Webmail
├── vpanel-plugin-dns/        # Sidecar Resmi #6: Authoritative BIND9 zones, DNSSEC & live dig
├── vpanel-plugin-fail2ban/   # Sidecar Resmi #7: Fail2Ban jails, allowlist & loopback guard
├── vpanel-plugin-redis/      # Sidecar Resmi #8: Klien RESP2 murni, Redis 7 ACLs & slowlog
├── vpanel-plugin-mariadb/    # Sidecar Resmi #9: MariaDB/MySQL Studio + Adminer-lite SQL & Table Browser
├── vpanel-plugin-php/        # Sidecar Resmi #10: Multi-versi PHP-FPM, WP/Laravel & staging
├── vpanel-plugin-uptime/     # Sidecar Resmi #11: Monitor Uptime HTTP/HTTPS & TCP mandiri + Alert
└── vpanel-plugin-git-apps/   # Sidecar Resmi #12: Git Deploy & App Manager tanpa Dockerfile + HMAC Webhook
```

---

## 3. Arsitektur Frontend (`web/`)

```text
web/src/
├── app.html                   # Meta color-scheme + FOUC-safe theme init script
├── app.css                    # Tailwind v4 + semantic light-dark() design tokens
├── lib/
│   ├── api/
│   │   ├── types.ts           # Kontrak data TypeScript penuh (System, Plugins, Security, Ops, Hosting)
│   │   ├── mock-data.ts       # Dataset awal multi-node realistis untuk Mock Mode mandiri
│   │   └── client.ts          # Live HTTP/WS API client (mendukung lokal & Multi-Node Fleet Proxy)
│   ├── i18n/
│   │   ├── en.ts              # Kamus utama (default English) & sumber tipe TranslationKey
│   │   ├── id.ts              # Kamus Bahasa Indonesia (type-checked ketat terhadap en.ts)
│   │   └── index.svelte.ts    # Reactive Svelte 5 i18n store + sinkronisasi localStorage & <html lang>
│   ├── stores/
│   │   ├── theme.svelte.ts    # Theme state (system/light/dark) + cross-tab sync
│   │   ├── toast.svelte.ts    # Accessible toast queue + ariaNotify/live-region bridge
│   │   └── panel.svelte.ts    # Multi-server reactive store (fallback mock + sinkronisasi Rust live)
│   └── components/
│       ├── layout/            # Mini/Expanded Sidebar, Server Switcher, Topbar, Command Palette
│       ├── plugins/           # Reusable PluginShell + workspace enterprise per plugin
│       └── ui/                # Native <dialog> Modal, Badge, Sparkline, Skeleton, ToastRegion
└── routes/
    ├── +layout.ts             # ssr = false (SPA mode statis untuk rust-embed)
    ├── +page.svelte           # Dashboard & Live Metrics + Plugin Widgets
    ├── login/                 # Admin Login (Argon2id + 2FA TOTP)
    ├── portal/                # Customer Hosting Portal Terisolasi (:2083)
    ├── servers/               # Multi-Server Fleet Manager
    ├── security/              # Security Center & Live Linux CIS/OWASP Audit
    ├── audit/                 # Immutable Global Audit Logs (Export CSV/JSON)
    ├── plugins/               # Signed .vpkg Plugin Store + 11 Enterprise Plugin Workspaces
    ├── terminal/              # Live PTY WebSocket Terminal
    ├── services/              # Systemd Services & OS CVE Updates
    ├── files/                 # Safe File Manager & SFTP/FTPS Chroot Accounts
    ├── cron/                  # Cron Jobs Manager
    ├── users/                 # Users, SSH Keys, Active Sessions & API Tokens
    ├── firewall/              # Firewall Rules + Anti-Lockout Guard
    └── settings/              # Settings Terkategori (General, Appearance, Plugins, Notifications, Webhooks, Advanced)
```

---

## 4. Kontrak API Core & Enterprise Ops

| Endpoint | Metode | Deskripsi |
| --- | --- | --- |
| `/api/v1/health` | `GET` | Healthcheck daemon, role (`control-plane` / `headless-agent`), status `uiEmbedded` |
| `/api/v1/auth/login`, `/logout`, `/me` | `POST`/`GET` | Login Argon2id + RFC 6238 TOTP, cookie sesi `HttpOnly` bertanda tangan |
| `/api/v1/system/summary`, `/metrics` | `GET` | Info host nyata (`sysinfo`) & snapshot metrik CPU/RAM/Disk/Network |
| `/ws/v1/system/metrics` | `WS` | Streaming live metrik via WebSocket |
| `/ws/v1/terminal` | `WS` | Sesi shell interaktif PTY Linux nyata (`portable-pty`) |
| `/api/v1/services`, `/services/{name}/{action}` | `GET`/`POST` | Listing `systemctl`, log `journalctl`, aksi start/stop/restart/reload |
| `/api/v1/files`, `/files/content`, `/files/chmod` | `CRUD` | Operasi `SafeFs` ter-sandbox dengan proteksi path traversal ketat |
| `/api/v1/firewall`, `/api/v1/cron` | `CRUD` | Manajemen `ufw`/`nftables` (+ Anti-Lockout Guard) & `crontab` tervalidasi |
| `/api/v1/security/audit`, `/policy`, `/baseline` | `GET`/`PUT`/`POST` | Audit host Linux nyata (`sshd_config`, `sysctl`, `unattended-upgrades`), persistensi policy & 1-klik CIS baseline |
| `/api/v1/plugins`, `/{id}/install\|update\|rollback\|toggle\|restart` | `CRUD`/`POST` | Siklus hidup `.vpkg` bertanda tangan, Permission Diff Guard (`409`), swap symlink atomic |
| `/api/v1/plugins/{id}/assets/{ver}/{*path}` | `GET` | Server aset UI ES module plugin berversi (`Cache-Control: immutable`) |
| `/api/v1/plugins/{id}/proxy/{*rest}` | `ANY` | Reverse proxy HTTP/1.1 lewat Unix Domain Socket ke sidecar plugin terisolasi |
| `/api/v1/fleet/nodes`, `/fleet/ca`, `/fleet/join-tokens`, `/fleet/enroll` | `CRUD`/`POST` | Registry Multi-Node Fleet di SQLite, Internal ECDSA P-256 mTLS CA, token join 15m & auto-enroll |
| `/api/v1/panel-updates/{status,check,apply,rollback,config}` | `GET`/`POST`/`PUT` | Self-Update Control Plane terverifikasi SHA-256 (`SHA256SUMS.txt`), dry-run, atomic swap & auto-rollback 15d |
| `/api/v1/metrics/history`, `/metrics/tenants` | `GET` | Riwayat time-series SQLite 24h / 7d / 30d (CPU/RAM/Disk/Bandwidth & kuota per-tenant) |
| `/api/portal/v1/{databases,files,domains/ssl,apps,mailboxes,backups}` | `CRUD`/`POST` | API Customer Portal (`:2083`) terisolasi tenant dengan SQL Isolation Guard & operasi file anti-zip-slip |
| `/api/v1/audit` | `GET`/`POST` | Immutable audit logs tersimpan di SQLite |
| `/api/v1/alerts/channels`, `/{id}/test` | `CRUD`/`POST` | Kanal notifikasi tersimpan di SQLite (Telegram/WhatsApp/Discord/Slack/Email/SIEM) + uji kirim HTTP/SMTP nyata |
| `/api/v1/mailer`, `/mailer/test` | `GET`/`PUT`/`POST` | System Outbound SMTP Mailer di SQLite + probe handshake TCP/SMTP `EHLO` nyata |
| `/api/v1/webhooks/deploy`, `/{id}/test\|rotate` | `CRUD`/`POST` | Admin deploy webhook CI/CD di SQLite & rotasi secret kriptografis |
| `/api/v1/webhooks/deploy/{slug}` | `POST` | Endpoint penerima publik dengan verifikasi **HMAC-SHA256 (`X-Hub-Signature-256`)** constant-time & pemicu sidecar |
