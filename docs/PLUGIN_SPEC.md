# Plugin System Specification — vPanel (`PLUGIN_SPEC.md`)

> **English** | [Bahasa Indonesia](id/PLUGIN_SPEC.md)

The plugin system is **vPanel**'s core differentiator. Heavy workloads — Mail Server, Web Server, Databases, Docker, DNS, Cloud Backup, Redis Cache, and Fail2Ban — are never compiled into the `vpaneld` core binary. Instead, they are distributed as standalone, cryptographically signed packages (`.vpkg`).

---

## 1. Plugin Package Format (`.vpkg` — Signed Archive)

The backend adapter and frontend UI bundle are always packaged together in **a single versioned archive** so UI and plugin API versions can never drift out of sync.

```text
vpanel-plugin-mail-1.5.0-linux-amd64.vpkg
├── plugin.toml          # Manifest metadata, sdk_api, permissions, & UI slots
├── plugin.sig           # Ed25519 signature + SHA-256 digest (TUF-style)
├── bin/
│   └── vpanel-maild     # Standalone Rust sidecar (communicates via Unix Domain Socket)
└── ui/
    ├── entry.js         # Frontend ES Module (~20–60 KB gzip) with mount/unmount contract
    └── style.css        # Optional; inherits vPanel semantic CSS tokens (--bg-*, --accent)
```

---

## 2. Manifest Format (`plugin.toml`)

```toml
[plugin]
id = "mail-suite"
name = "Mail Server Suite"
version = "1.5.0"
sdk_api = 1
min_core_version = "0.2.0"
author = "vPanel Official"
category = "mail"
description = "Full mail stack with Postfix, Dovecot, Rspamd, DKIM, and mailbox management."
download_size_mb = 18.4
installed_size_mb = 64.0
ui_bundle_kb = 48

[runtime]
entrypoint = "bin/vpanel-maild"
ipc = "unix-socket"
systemd_unit = "vpanel-plugin-mail.service"
os_packages = ["postfix", "dovecot-core", "dovecot-imapd", "rspamd"]

[permissions]
filesystem = ["/etc/postfix", "/etc/dovecot", "/var/mail/vhosts", "/var/lib/rspamd"]
systemd_units = ["postfix.service", "dovecot.service", "rspamd.service"]
network_ports = [25, 465, 587, 993, 4190]
require_root_helper = true

[ui]
nav_label = "Mail Server"
nav_icon = "mail"
route = "/plugins/mail-suite"
entry = "ui/entry.js"
dashboard_widget = true
```

> **`sdk_api` stability contract**: As long as `sdk_api` stays compatible, `vpaneld` can be upgraded repeatedly without breaking existing plugins — and plugins can be updated without rebuilding the core daemon.

---

## 3. UI Bundle Contract (ES Module `mount` / `unmount`)

The core WebUI avoids fragile `iframe` embeds and heavy Module Federation setups:
1. `vpaneld` serves versioned plugin UI assets with `Cache-Control: immutable`:
   `/api/v1/plugins/{id}/assets/{version}/entry.js`
2. The core workspace host dynamically imports the module and invokes the standard contract:
   ```ts
   export interface VPanelPluginContext {
     pluginId: string;
     version: string;
     apiBase: string;          // "/api/v1/plugins/{id}/proxy"
     locale: 'en' | 'id';
     toast: (title: string, opts?: { description?: string; tone?: 'ok' | 'warn' | 'danger' | 'info' }) => void;
     navigate: (path: string) => void;
   }

   export function mount(target: HTMLElement, ctx: VPanelPluginContext): void;
   export function unmount(): void;
   ```
3. Plugins inherit vPanel Light/Dark semantic tokens (`--bg-surface`, `--text-primary`, `--accent`, `.vp-card`, `.vp-btn`, `.vp-input`, `.vp-table`) to stay lightweight and visually native.
4. Lightweight third-party plugins can also use **Schema-Driven UI** mode with zero custom JS.

---

## 4. Plugin Lifecycle

1. **Available (Remote Registry)**: Listed in the Marketplace with 0 bytes on VPS disk.
2. **Downloading & Verifying**: `vpaneld` downloads the `.vpkg`, verifies its **SHA-256** digest & **Ed25519** signature (plus anti-downgrade & anti-zip-slip checks), and extracts it to a versioned release directory.
3. **Installing**: Registers permissions, starts the isolated Unix socket sidecar, and optionally installs admin-approved OS packages.
4. **Enabled (Active)**:
   - Sidebar automatically displays the plugin under **Plugins**.
   - Dashboard widget appears on the overview page.
   - `/plugins/<id>` loads the plugin workspace.
5. **Disabled (Installed, Stopped)**: Sidecar process is stopped and UI entries are hidden while user data remains intact.
6. **Uninstalling**: Sidecar is stopped and release files are cleaned up to reclaim disk space.

---

## 5. Enterprise Atomic Update & Auto-Rollback

### Atomic Releases Directory Layout
```text
/var/lib/vpanel/plugins/mail-suite/
├── releases/
│   ├── 1.4.2/                  # Previous release (kept for 1-click rollback)
│   └── 1.5.0/                  # New release (bin/ + ui/ + plugin.toml)
├── current -> releases/1.5.0   # Atomically switched symlink
└── backups/
    └── pre-1.5.0.tar.zst       # Pre-migration internal config/state snapshot
```

### 6-Stage Update Pipeline
1. **Review & Permission Diff Guard**:
   - No new permissions: displays Changelog & package breakdown (`bin/` + `ui/entry.js`) for 1-click update.
   - Requests **new permissions** (new filesystem path, network port, systemd unit, or OS package): backend rejects with `HTTP 409 Conflict` until the admin explicitly approves the **Permission Diff**.
2. **Cryptographic Verification**: Checks SHA-256 + Ed25519 signature + monotonic Semver (anti-downgrade protection).
3. **Config Snapshot**: Automatically snapshots internal plugin state/configuration before migration.
4. **Atomic Symlink Switch**: Extracts to `releases/<new-ver>/` and atomically switches the `current` symlink.
5. **Isolated Restart & IPC Healthcheck**: Restarts **only** the plugin sidecar and verifies its Unix Domain Socket (`/run/vpanel/plugins/<id>.sock`). `vpaneld` and all other plugins keep running uninterrupted.
6. **Auto-Rollback & UI Hot-Swap**:
   - If healthcheck fails → automatically reverts `current` symlink to the previous release and reports the error.
   - If healthy → browser loads `assets/<new-ver>/entry.js`, and admins retain a **1-Click Rollback** button at any time.

### Strict Separation: Plugin Update ≠ OS Package Update
- **Plugin Updates (`.vpkg`)** update only the Rust sidecar adapter and `ui/entry.js`.
- **Underlying OS Engines** (`nginx`, `postfix`, `postgresql`, `docker-ce`, `redis-server`) are **never** silently upgraded during a plugin update to avoid unexpected database/config breaking changes. OS security CVEs are managed separately via **System Updates (`apt`/`dnf`)**.

---

## 6. UI Extension Points

| Slot | Location | Description |
| --- | --- | --- |
| `sidebar.plugins` | Left Sidebar | Quick navigation link to `/plugins/[id]` with active status |
| `dashboard.widgets` | Dashboard | Compact plugin health & KPI widget card |
| `workspace.page` | `/plugins/[id]` | Full plugin management workspace (ES Module or Schema-Driven) |
| `settings.section` | Settings | Plugin-specific configuration section |

---

## 7. Plugin Security Model
- **Explicit Permissions & Permission Diff**: Every requested permission (`filesystem`, `network_ports`, `systemd_units`, `os_packages`) requires approval on initial install and on any escalation during updates.
- **Ed25519 Signature Verification**: Only packages signed by a trusted registry key are accepted by default.
- **Process Isolation**: Each plugin runs as an isolated sidecar behind its own Unix Domain Socket (`/run/vpanel/plugins/<id>.sock`) proxied through `vpaneld`.
