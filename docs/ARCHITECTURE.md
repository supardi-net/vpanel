# Arsitektur Sistem — vPanel

## 1. Prinsip Desain Utama

1. **Tiny Core Footprint & Optional Headless Target Nodes**:
   - **Control Plane (`vpaneld`)**: Binary utama yang meng-embed WebUI (`rust-embed`, bisa dimatikan lewat `--no-default-features` atau `--headless`), melayani Admin di `:8443` dan Customer Hosting Portal terisolasi di `:2083`.
   - **Headless Target Agent (`vpanel-agent`)**: Binary khusus untuk VPS target dengan **0 KB WebUI** — tidak meng-embed aset frontend dan tidak membuka port browser publik; hanya menjalankan API/WebSocket internal (dilindungi Bearer token / mTLS / SSH Tunnel) pada `:9443`.
2. **Modular Plugin Architecture**: Semua kapabilitas di luar manajemen OS dasar dimodelkan sebagai plugin (`.vpkg`) yang dapat diunduh dari Registry, diverifikasi (Ed25519 + SHA-256), dan dipasang secara on-demand.
3. **API-First Frontend**: WebUI (SvelteKit SPA) berkomunikasi melalui kontrak API terdefinisi (`/api/v1/*` dan `/ws/v1/*`). Saat dijalankan langsung oleh `vpaneld`, WebUI otomatis beralih dari Mock ke **Live Rust Daemon** via `/api/v1/health`.
4. **Zero-Runtime Frontend Deployment**: SvelteKit dikompilasi menjadi aset statis murni (`web/build/`) yang di-embed langsung ke `vpaneld`. User cukup menjalankan 1 binary Rust tanpa perlu menginstal Node.js di VPS.

## 2. Diagram Arsitektur Target (Control Plane + Headless Agents)

```text
+-------------------------------------------------------------------+
|                        Browser (WebUI SPA)                        |
|  Admin/WHM (:8443)  |  Isolated Customer Hosting Portal (:2083)   |
+---------------------+---------------------+-----------------------+
                      | HTTPS + WS          | HTTPS (Portal Only)
+---------------------v---------------------v-----------------------+
|             vpaneld (Control Plane Rust Binary)                   |
|  +----------------------+  +-----------------------------------+  |
|  | Embedded Static UI   |  | vpanel-core                       |  |
|  | (optional embed-ui)  |  | Live Metrics (sysinfo) | Auth     |  |
|  | --headless supported |  | PTY | systemd | Files | Firewall  |  |
|  +----------------------+  +-----------------------------------+  |
+------------------------------+------------------------------------+
                               | Bearer / mTLS / Tailscale / SSH Tunnel
          ┌────────────────────┴────────────────────┐
          ▼                                         ▼
+-----------------------------+     +-----------------------------+
| vpanel-agent (:9443)        |     | vpanel-agent (:9443)        |
| Target VPS — 0 KB WebUI     |     | Target VPS — 0 KB WebUI     |
| sysinfo + Plugins (Mail/DB) |     | sysinfo + Plugins (Docker)  |
+-----------------------------+     +-----------------------------+
```

## 2.1 Struktur Cargo Workspace (`crates/`)

```text
Cargo.toml                    # Rust Workspace (profile.release: opt-level="z", LTO, strip)
crates/
├── vpanel-core/              # Shared engine: config, sysinfo MetricsCollector, JSON types, core Axum API + WS
├── vpaneld/                  # Control Plane daemon: dual-port (:8443 Admin + :2083 Portal), rust-embed (feature embed-ui), --headless
└── vpanel-agent/             # Headless Target VPS Agent: 0 KB WebUI, Bearer token auth, minimal RAM/binary footprint
```

## 3. Arsitektur Frontend (`web/`)

```text
web/src/
├── app.html                   # Meta color-scheme + FOUC-safe theme init script
├── app.css                    # Tailwind v4 + semantic light-dark() design tokens
├── lib/
│   ├── api/
│   │   ├── types.ts           # Kontrak data penuh (System, Plugin, Service, File, Cron, Firewall, User)
│   │   ├── mock-data.ts       # Dataset awal realistis (core server + katalog 8 plugin)
│   │   └── client.ts          # API client facade (Phase 1: Mock; Phase 2: fetch/WS ke Rust)
│   ├── i18n/
│   │   ├── en.ts              # Kamus utama (default English) & sumber tipe TranslationKey
│   │   ├── id.ts              # Kamus Bahasa Indonesia (type-checked terhadap en.ts)
│   │   └── index.svelte.ts    # Reactive i18n store + persistensi localStorage & <html lang>
│   ├── stores/
│   │   ├── theme.svelte.ts    # Theme state (system/light/dark) + cross-tab storage sync
│   │   ├── toast.svelte.ts    # Accessible toast queue + ariaNotify/live-region bridge
│   │   └── panel.svelte.ts    # Multi-server reactive store (servers[], activeServerId, per-node state)
│   └── components/
│       ├── layout/            # Sidebar (Server Switcher + Core + Active Plugins), Topbar, Mobile Drawer
│       └── ui/                # Modal (<dialog>), Badge, Sparkline, PluginIcon, ToastRegion
└── routes/
    ├── +layout.ts             # ssr = false (SPA mode untuk rust-embed)
    ├── +layout.svelte         # App Shell + ToastRegion
    ├── +page.svelte           # Dashboard & System Monitor + Plugin Widgets
    ├── servers/+page.svelte   # Multi-Server Fleet Manager & Add Server Modal
    ├── plugins/
    │   ├── +page.svelte       # Plugin Marketplace & Installed Manager
    │   └── [id]/+page.svelte  # Dynamic Plugin Host View
    ├── terminal/+page.svelte  # Web Terminal (multi-server aware)
    ├── services/+page.svelte  # Systemd Services Manager
    ├── files/+page.svelte     # File Manager
    ├── cron/+page.svelte      # Cron Jobs Manager
    ├── users/+page.svelte     # Users & SSH Keys
    ├── firewall/+page.svelte  # Firewall Rules
    └── settings/
        ├── +layout.svelte     # Left-side categorized settings navigation
        ├── +page.svelte       # Redirect ke /settings/general
        ├── general/+page.svelte
        ├── appearance/+page.svelte  # Theme (System/Light/Dark) & Language (EN/ID)
        ├── plugins/+page.svelte     # Plugin Registry & Signature Settings
        └── advanced/+page.svelte    # Advanced & Demo Reset
```

## 4. Kontrak API yang Disiapkan untuk Rust Backend

| Endpoint | Metode | Deskripsi |
| --- | --- | --- |
| `/api/v1/health` | `GET` | Healthcheck daemon, role (`control-plane` / `headless-agent`), status `uiEmbedded` |
| `/api/v1/system/summary` | `GET` | Info host nyata (`sysinfo`), OS, kernel, uptime, ukuran binary & RSS core |
| `/api/v1/system/metrics` | `GET` | Snapshot metrik CPU, RAM, Disk, Network, loadAvg, dan histori 24 titik |
| `/ws/v1/system/metrics` | `WS` | Stream live metrik CPU, RAM, Disk, Network per interval ke Dashboard |
| `/api/v1/plugins/registry` | `GET` | Daftar plugin tersedia dari registry + status instalasi lokal |
| `/api/v1/plugins/{id}/install` | `POST` | Mulai unduh & pasang plugin (stream progres via SSE/WS) |
| `/api/v1/plugins/{id}/toggle` | `PATCH` | Aktifkan atau nonaktifkan plugin terpasang |
| `/api/v1/plugins/{id}` | `DELETE` | Copot plugin beserta layanan/konfig opsional |
| `/api/v1/plugins/{id}/proxy/*` | `ANY` | Forward API request ke backend plugin lewat Unix Socket |
| `/api/v1/services` | `GET` | Daftar systemd services & status |
| `/api/v1/services/{name}/{action}` | `POST` | `start`, `stop`, `restart`, `enable`, `disable` |
| `/api/v1/files` | `GET/POST/PUT/DELETE` | List direktori, baca/tulis/hapus file |
| `/api/v1/cron` | `GET/POST/PATCH/DELETE` | Manajemen cron jobs |
| `/api/v1/users` & `/api/v1/ssh-keys` | `CRUD` | Manajemen pengguna & SSH public keys |
| `/api/v1/firewall/rules` | `CRUD` | Manajemen aturan firewall |
| `/ws/v1/terminal` | `WS` | Sesi PTY interaktif |
