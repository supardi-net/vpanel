# Arsitektur Sistem — vPanel

## 1. Prinsip Desain Utama

1. **Tiny Core Footprint**: Binary `vpaneld` + embedded SvelteKit SPA harus sangat kecil dan minim konsumsi memori. Tidak ada server mail, database engine, atau web server tambahan yang ikut terpasang secara default.
2. **Modular Plugin Architecture**: Semua kapabilitas di luar manajemen OS dasar dimodelkan sebagai plugin yang dapat diunduh dari Registry, diverifikasi, dan dipasang secara on-demand.
3. **API-First Frontend**: WebUI (SvelteKit SPA) berkomunikasi secara eksklusif melalui kontrak API terdefinisi (`/api/v1/*` dan `/ws/v1/*`). Pada Phase 1, kontrak ini dilayani oleh Mock Engine di sisi klien.
4. **Zero-Runtime Frontend Deployment**: SvelteKit dikompilasi menjadi aset statis murni (`web/build/`) yang pada Phase 2 di-embed langsung ke binary Rust. User cukup menjalankan 1 binary tanpa perlu menginstal Node.js di VPS target.

## 2. Diagram Arsitektur Target

```text
+-------------------------------------------------------------------+
|                        Browser (WebUI SPA)                        |
|  SvelteKit 5 + Tailwind v4 + Dynamic Plugin Slots & Workspace     |
+-------------------------------+-----------------------------------+
                                | HTTPS (REST /api/v1/* & WS /ws/*)
+-------------------------------v-----------------------------------+
|                   vpaneld (Single Rust Binary)                    |
|  +----------------------+  +-----------------------------------+  |
|  | Embedded Static UI   |  | Core Modules                      |  |
|  | (rust-embed)         |  | Auth | Metrics | PTY | systemd    |  |
|  +----------------------+  | Files | Cron | Users | Firewall   |  |
|                            +-----------------------------------+  |
|  +-------------------------------------------------------------+  |
|  | Plugin Manager & Reverse Proxy / IPC Router                 |  |
|  | Registry Client | Ed25519 Verifier | Unix Socket IPC Proxy  |  |
|  +--------------+--------------------------+-------------------+  |
+-----------------|--------------------------|----------------------+
                  | Unix Socket / IPC        | Unix Socket / IPC
        +---------v----------+     +---------v----------+
        | Plugin: Mail Stack |     | Plugin: Nginx/SSL  |   ... (installed on demand)
        | (bin + ui bundle)  |     | (bin + ui bundle)  |
        +--------------------+     +--------------------+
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
| `/api/v1/system/summary` | `GET` | Info host, OS, kernel, uptime, ukuran core vs plugin |
| `/ws/v1/system/metrics` | `WS` | Stream metrik CPU, RAM, Disk, Network per detik |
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
