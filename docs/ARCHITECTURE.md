# System Architecture — vPanel

> **English** | [Bahasa Indonesia](id/ARCHITECTURE.md)

## 1. Core Design Principles

1. **Tiny Core Footprint & Optional Headless Target Nodes**:
   - **Control Plane (`vpaneld`)**: Main Rust binary with embedded SvelteKit WebUI (`rust-embed`, toggleable via `--no-default-features` or `--headless`), serving the Admin/WHM Control Plane on `:8443` and an isolated Customer Hosting Portal on `:2083`, backed by bundled SQLite (`vpanel.db`).
   - **Headless Target Agent (`vpanel-agent`)**: Dedicated target VPS binary with **0 KB WebUI** — embeds zero frontend assets and opens no public browser port; exposes only internal API/WebSocket endpoints on `:9443` protected by Bearer token / mTLS / SSH Tunnel / WireGuard.
2. **Modular Signed Plugin Architecture (`.vpkg`)**:
   - All heavy domain stacks (Nginx, Docker, Mail, PostgreSQL, MariaDB, Redis, PowerDNS, S3 Backup, PHP/WordPress, Fail2Ban, WHM Hosting) are distributed as cryptographically signed `.vpkg` archives (Ed25519 + SHA-256), installed on-demand, and executed as isolated sidecar processes over Unix Domain Sockets.
3. **API-First Frontend**:
   - The SvelteKit 5 SPA communicates strictly through typed API contracts (`/api/v1/*` and `/ws/v1/*`). When served by `vpaneld` (or configured via `VITE_VPANEL_API_URL`), the WebUI automatically detects `/api/v1/health` and switches from standalone Mock Mode to **Live Rust Daemon Mode**.
4. **Zero-Runtime Frontend Deployment**:
   - SvelteKit compiles to pure static assets (`web/build/`) embedded inside `vpaneld`. Operators deploy a single Rust binary with zero Node.js runtime on production VPS servers.

---

## 2. Target Architecture (Control Plane + Sidecars + Headless Agents)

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

### 2.1 Cargo Workspace Structure (`crates/`)

```text
Cargo.toml                    # Rust Workspace (profile.release: opt-level="z", LTO, strip)
crates/
├── vpanel-core/              # Shared engine: config, sysinfo MetricsCollector, Argon2id/TOTP auth,
│                             # PTY terminal, systemd, SafeFs, firewall, cron, Linux security audit,
│                             # signed .vpkg plugin engine + Unix socket sidecar supervisor
├── vpaneld/                  # Control Plane: dual-port :8443/:2083, SQLite (fleet, audit, time-series,
│                             # alerts, mailer, deploy webhooks, hosting, admin_passkeys), WebAuthn Passkeys
│                             # (webauthn-rs + vendored OpenSSL), Internal Fleet mTLS CA, Verified SHA-256
│                             # Self-Update Engine, Fleet Proxy, rust-embed UI
├── vpanel-agent/             # Headless Target VPS Agent: 0 KB WebUI, Bearer + native rustls mTLS
├── vpanel-plugin-nginx/      # Official Sidecar #1: Nginx vhosts, TLS 1.3/HSTS, ACME v2 Auto-SSL, WAF
├── vpanel-plugin-docker/     # Official Sidecar #2: Direct /var/run/docker.sock, Compose YAML & CIS Audit
├── vpanel-plugin-postgres/   # Official Sidecar #3: PostgreSQL Studio + Adminer-lite SQL & Table Browser
├── vpanel-plugin-backup/     # Official Sidecar #4: Restic AES-256 encrypted backups (S3/R2/SFTP/Local)
├── vpanel-plugin-mail/       # Official Sidecar #5: Postfix + Dovecot 2.3/2.4 + OpenDKIM + Radicale CalDAV/CardDAV + Webmail
├── vpanel-plugin-dns/        # Official Sidecar #6: Authoritative BIND9 zones, DNSSEC & live dig
├── vpanel-plugin-fail2ban/   # Official Sidecar #7: Fail2Ban jails, allowlist & loopback guard
├── vpanel-plugin-redis/      # Official Sidecar #8: Native RESP2 client, Redis 7 ACLs & slowlog
├── vpanel-plugin-mariadb/    # Official Sidecar #9: MariaDB/MySQL Studio + Adminer-lite SQL & Table Browser
├── vpanel-plugin-php/        # Official Sidecar #10: Multi-version PHP-FPM, WP/Laravel & staging
├── vpanel-plugin-uptime/     # Official Sidecar #11: Standalone HTTP/HTTPS & TCP Uptime Monitor + Alerts
└── vpanel-plugin-git-apps/   # Official Sidecar #12: Zero-Dockerfile Git Deploy & App Manager + HMAC Webhook
```

---

## 3. Frontend Architecture (`web/`)

```text
web/src/
├── app.html                   # Meta color-scheme + FOUC-safe theme init script
├── app.css                    # Tailwind v4 + semantic light-dark() design tokens
├── lib/
│   ├── api/
│   │   ├── types.ts           # Full TypeScript contracts (System, Plugins, Security, Ops, Hosting)
│   │   ├── mock-data.ts       # Realistic multi-node initial dataset for standalone Mock Mode
│   │   └── client.ts          # Live HTTP/WS client facade (local & Multi-Node Fleet Proxy aware)
│   ├── i18n/
│   │   ├── en.ts              # Primary dictionary (default English) & TranslationKey type source
│   │   ├── id.ts              # Bahasa Indonesia dictionary (strictly type-checked against en.ts)
│   │   └── index.svelte.ts    # Reactive Svelte 5 i18n store + localStorage & <html lang> sync
│   ├── stores/
│   │   ├── theme.svelte.ts    # Theme state (system/light/dark) + cross-tab sync
│   │   ├── toast.svelte.ts    # Accessible toast queue + ariaNotify/live-region bridge
│   │   └── panel.svelte.ts    # Multi-server reactive store (mock fallback + live Rust sync)
│   └── components/
│       ├── layout/            # Mini/Expanded Sidebar, Server Switcher, Topbar, Command Palette
│       ├── plugins/           # Reusable PluginShell + dedicated enterprise plugin views
│       └── ui/                # Native <dialog> Modal, Badge, Sparkline, Skeleton, ToastRegion
└── routes/
    ├── +layout.ts             # ssr = false (static SPA mode for rust-embed)
    ├── +page.svelte           # Dashboard & Live Metrics + Plugin Widgets
    ├── login/                 # Admin Login (Argon2id + 2FA TOTP)
    ├── portal/                # Isolated Customer Hosting Portal (:2083)
    ├── servers/               # Multi-Server Fleet Manager
    ├── security/              # Security Center & Live Linux CIS/OWASP Audit
    ├── audit/                 # Immutable Global Audit Logs (CSV/JSON Export)
    ├── plugins/               # Signed .vpkg Plugin Store + 11 Enterprise Plugin Workspaces
    ├── terminal/              # Live PTY WebSocket Terminal
    ├── services/              # Systemd Services & OS CVE Updates
    ├── files/                 # Safe File Manager & SFTP/FTPS Chroot Accounts
    ├── cron/                  # Cron Jobs Manager
    ├── users/                 # Users, SSH Keys, Active Sessions & API Tokens
    ├── firewall/              # Firewall Rules + Anti-Lockout Guard
    └── settings/              # Categorized Settings (General, Appearance, Plugins, Notifications, Webhooks, Advanced)
```

---

## 4. Core & Enterprise Ops API Contracts

| Endpoint | Method | Description |
| --- | --- | --- |
| `/api/v1/health` | `GET` | Daemon health, role (`control-plane` / `headless-agent`), `uiEmbedded` flag |
| `/api/v1/auth/login`, `/logout`, `/me` | `POST`/`GET` | Argon2id + RFC 6238 TOTP login, signed `HttpOnly` cookie session |
| `/api/v1/system/summary`, `/metrics` | `GET` | Real `sysinfo` host metadata & live CPU/RAM/Disk/Net snapshot |
| `/ws/v1/system/metrics` | `WS` | Live streaming telemetry over WebSocket |
| `/ws/v1/terminal` | `WS` | Real Linux `portable-pty` interactive shell session |
| `/api/v1/services`, `/services/{name}/{action}` | `GET`/`POST` | `systemctl` listing, `journalctl` logs, start/stop/restart/reload |
| `/api/v1/files`, `/files/content`, `/files/chmod` | `CRUD` | Sandboxed `SafeFs` operations with strict path-traversal protection |
| `/api/v1/firewall`, `/api/v1/cron` | `CRUD` | `ufw`/`nftables` (+ Anti-Lockout Guard) & validated `crontab` management |
| `/api/v1/security/audit`, `/policy`, `/baseline` | `GET`/`PUT`/`POST` | Real Linux host audit (`sshd_config`, `sysctl`, `unattended-upgrades`), persisted policy & 1-click CIS baseline |
| `/api/v1/plugins`, `/{id}/install\|update\|rollback\|toggle\|restart` | `CRUD`/`POST` | Signed `.vpkg` lifecycle, Permission Diff Guard (`409`), atomic symlink switch |
| `/api/v1/plugins/{id}/assets/{ver}/{*path}` | `GET` | Immutable versioned plugin UI ES module assets |
| `/api/v1/plugins/{id}/proxy/{*rest}` | `ANY` | HTTP/1.1 reverse proxy over Unix Domain Socket to isolated plugin sidecar |
| `/api/v1/fleet/nodes`, `/fleet/ca`, `/fleet/join-tokens`, `/fleet/enroll` | `CRUD`/`POST` | SQLite Multi-Node Fleet registry, Internal ECDSA P-256 mTLS CA, 15m single-use join tokens & auto-enrollment |
| `/api/v1/panel-updates/{status,check,apply,rollback,config}` | `GET`/`POST`/`PUT` | Verified SHA-256 (`SHA256SUMS.txt`) Control Plane self-update, dry-run, POSIX atomic swap & 15s auto-rollback |
| `/api/v1/metrics/history`, `/metrics/tenants` | `GET` | 24h / 7d / 30d SQLite time-series resource, bandwidth & per-tenant quota history |
| `/api/portal/v1/{databases,files,domains/ssl,apps,mailboxes,backups}` | `CRUD`/`POST` | Strictly tenant-isolated Customer Portal (`:2083`) APIs with SQL Isolation Guard & anti-zip-slip file ops |
| `/api/v1/audit` | `GET`/`POST` | SQLite-persisted immutable audit logs |
| `/api/v1/alerts/channels`, `/{id}/test` | `CRUD`/`POST` | SQLite-persisted alert channels (Telegram/WhatsApp/Discord/Slack/Email/SIEM) + live HTTP/SMTP test dispatch |
| `/api/v1/mailer`, `/mailer/test` | `GET`/`PUT`/`POST` | SQLite-persisted System Outbound SMTP Mailer + real TCP/SMTP `EHLO` handshake probe |
| `/api/v1/webhooks/deploy`, `/{id}/test\|rotate` | `CRUD`/`POST` | SQLite-persisted CI/CD deploy webhook admin & cryptographic secret rotation |
| `/api/v1/webhooks/deploy/{slug}` | `POST` | Public inbound receiver with constant-time **HMAC-SHA256 (`X-Hub-Signature-256`)** verification & sidecar trigger |
