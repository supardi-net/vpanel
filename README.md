# vPanel

**vPanel** adalah panel manajemen VPS modern yang dirancang ultra-ringan dengan arsitektur **Small Core + Downloadable Plugins**.

- **Core Kecil (Rust + Embedded SvelteKit SPA)**: Binary utama hanya memuat fondasi sistem penting (Monitoring, Plugin Manager, Terminal, Services, Files, Cron, Users/SSH, Firewall, Settings).
- **Fitur Tambahan sebagai Plugin**: Fitur berat seperti Mail Server (Postfix/Dovecot/Rspamd), Web Server (Nginx/Caddy), Database (PostgreSQL/MariaDB/Redis), Docker/Compose, DNS, dan S3 Backup tidak dibundel di core — semuanya diunduh & diaktifkan sesuai kebutuhan dari Plugin Marketplace.

## Stack Teknologi

| Layer | Teknologi | Status |
| --- | --- | --- |
| **WebUI** | SvelteKit 3 + Svelte 5 (Runes) + Tailwind CSS v4 + `@sveltejs/adapter-static` | Phase 1 & 1.5 (Selesai) |
| **Icons** | `@lucide/svelte` | Aktif |
| **Backend Core (Phase 2A & 2B)** | Rust Workspace (`vpanel-core`, `vpaneld` + `rust-embed` + Fleet Proxy, `vpanel-agent` headless 0 KB UI) | Phase 2 (Selesai — v0.2.0) |
| **Real Linux APIs** | Auth Argon2id/TOTP + `HttpOnly` Cookie, PTY Terminal WS, Systemd, Safe Files, Firewall, Cron | Aktif |
| **Plugin Runtime (Phase 3)** | Signed `.vpkg` Plugin Engine (Ed25519 + SHA-256, Permission Diff Guard, Atomic Symlink Update & Rollback, Versioned UI Asset Server) | Phase 3 (Selesai — v0.3.0) |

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
└── crates/                   # Workspace Rust (Phase 2A & 2B — v0.2.0)
    ├── vpanel-core/          # Shared sysinfo metrics, Argon2id/TOTP auth, PTY terminal, systemd, safe files, firewall, cron
    ├── vpaneld/              # Control Plane (dual-port :8443/:2083, Multi-Node Fleet Proxy, rust-embed opsional, --headless)
    └── vpanel-agent/         # Headless Target VPS Agent (0 KB WebUI, Bearer token auth)
```

## Menjalankan Control Plane (`vpaneld`) & Headless Agent (`vpanel-agent`)

```bash
# 1. Build WebUI static SPA terlebih dahulu (untuk di-embed ke vpaneld)
cd web && pnpm build && cd ..

# 2. Jalankan Control Plane (Admin :8443 + Customer Portal :2083 dengan embedded WebUI)
cargo run -p vpaneld
# Atau mode headless tanpa menyajikan WebUI:
cargo run -p vpaneld -- --headless

# 3. Jalankan Headless Node Agent di VPS Target (0 KB WebUI, port :9443)
VPANEL_AGENT_TOKEN="rahasia-node" cargo run -p vpanel-agent

# 4. Build Release Optimal (stripped + LTO)
cargo build --release
# Output: target/release/vpaneld & target/release/vpanel-agent
```

## Uji Coba Multi-VPS Lokal dengan Docker Sandbox (Tanpa Sewa VPS)

Ingin menguji `vpaneld` + 2 VPS target headless `vpanel-agent` (0 KB WebUI) secara realistis tanpa menyentuh OS laptop? Jalankan lab Docker 3-node:

```bash
# Jalankan 3-node demo server (vpanel-control :8443/:2083 + vpanel-edge-sg + vpanel-edge-eu)
./scripts/demo-docker.sh up

# Cek status & RAM container, lihat log, atau jalankan tes otomatis 3-node
./scripts/demo-docker.sh status
./scripts/demo-docker.sh test
./scripts/demo-docker.sh down

# Opsional: aktifkan wildcard domain lokal *.test -> 127.0.0.1 (persisten saat reboot)
sudo ./scripts/setup-local-tld.sh install
```

Panduan lengkap tersedia di [docs/DOCKER_SANDBOX.md](docs/DOCKER_SANDBOX.md).

Akses sandbox:
- **Admin Control Plane**: `http://127.0.0.1:8443` (user: `supardi`, password: `vpanel-sandbox`)
- **Customer Hosting Portal**: `http://127.0.0.1:2083` (terisolasi penuh dari Admin API)
- **Target Edge Agents (0 KB UI, jaringan privat `vpanel-fleet`)**: `http://vpanel-edge-sg:9443` & `http://vpanel-edge-eu:9443`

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
