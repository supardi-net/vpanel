# vPanel

**vPanel** adalah panel manajemen VPS modern yang dirancang ultra-ringan dengan arsitektur **Small Core + Downloadable Plugins**.

- **Core Kecil (Rust + Embedded SvelteKit SPA)**: Binary utama hanya memuat fondasi sistem penting (Monitoring, Plugin Manager, Terminal, Services, Files, Cron, Users/SSH, Firewall, Settings).
- **Fitur Tambahan sebagai Plugin**: Fitur berat seperti Mail Server (Postfix/Dovecot/Rspamd), Web Server (Nginx/Caddy), Database (PostgreSQL/MariaDB/Redis), Docker/Compose, DNS, dan S3 Backup tidak dibundel di core — semuanya diunduh & diaktifkan sesuai kebutuhan dari Plugin Marketplace.

## Stack Teknologi

| Layer | Teknologi | Status |
| --- | --- | --- |
| **WebUI** | SvelteKit 3 + Svelte 5 (Runes) + Tailwind CSS v4 + `@sveltejs/adapter-static` | Phase 1 (Aktif) |
| **Icons** | `@lucide/svelte` | Phase 1 (Aktif) |
| **Data Layer (Phase 1)** | Typed Mock API Client + LocalStorage Persistence (`web/src/lib/api/`) | Phase 1 (Aktif) |
| **Backend Core (Phase 2)** | Rust (`axum`, `tokio`, `sysinfo`, `rust-embed`, `sqlx`/SQLite) | Direncanakan |
| **Plugin Runtime (Phase 3)** | Signed Plugin Bundles (`plugin.toml` + binary/WASM + UI bundle) | Direncanakan |

## Struktur Repositori

```text
vpanel/
├── README.md                 # Ringkasan proyek dan cara menjalankan
├── AGENTS.md                 # Panduan konteks & konvensi untuk AI Coding Agents
├── CHANGELOG.md              # Riwayat perubahan versi (Keep a Changelog)
├── docs/
│   ├── PLAN.md               # Roadmap bertahap & milestone pengembangan
│   ├── ARCHITECTURE.md       # Arsitektur core daemon, embedded SPA, & API contract
│   └── PLUGIN_SPEC.md        # Spesifikasi format plugin, permissions, & UI slots
├── web/                      # Frontend WebUI (SvelteKit Static SPA)
│   ├── src/
│   │   ├── lib/
│   │   │   ├── api/          # Interface & mock backend siap swap ke Rust API
│   │   │   ├── stores/       # Reactive Svelte 5 runes state (plugins, theme, toast)
│   │   │   └── components/   # Layout shell, UI primitives, plugin UI host
│   │   └── routes/           # Halaman core + dynamic route /plugins/[id]
│   └── build/                # Output static build (target embed ke binary Rust)
└── crates/                   # (Phase 2) Workspace Rust daemon & plugin SDK
```

## Menjalankan WebUI (Development)

Pastikan Node.js 22+ dan `pnpm` sudah terpasang:

```bash
cd web
pnpm install
pnpm dev
```

Buka browser ke `http://localhost:5173`.

### Testing & Build Static SPA (untuk di-embed di Rust)

```bash
cd web
pnpm check       # Typecheck Svelte & TypeScript
pnpm test        # Unit & component tests cepat (Vitest + happy-dom)
pnpm test:e2e    # E2E browser tests (Playwright headless Chromium)
pnpm build       # Output static build ke web/build/
```

Hasil build statis berada di `web/build/` dengan `index.html` sebagai fallback SPA.

## Dokumentasi Lengkap

- [Roadmap & Rencana Pengembangan](docs/PLAN.md)
- [Arsitektur Sistem](docs/ARCHITECTURE.md)
- [Spesifikasi Plugin](docs/PLUGIN_SPEC.md)
- [Panduan AI Agents](AGENTS.md)
- [Changelog](CHANGELOG.md)
