# AGENTS.md — Panduan AI Coding Agent untuk vPanel

File ini menjadi sumber kebenaran utama (context & rules) bagi AI coding agent yang mengerjakan repositori **vPanel**.

## 1. Visi Produk
vPanel adalah VPS Control Panel berbasis **Rust (backend core)** + **SvelteKit SPA (WebUI)** dengan filosofi **Micro-Core + Downloadable Plugins**:
- Core panel harus tetap kecil, cepat, dan minim dependensi runtime.
- Semua layanan domain besar (Mail Server, Web Server, Database, Docker, DNS, Backup, Monitoring Lanjutan) adalah **plugin terpisah** yang dapat diunduh, dipasang, diaktifkan/nonaktifkan, diperbarui, dan dicopot.
- Tahap saat ini (**Phase 4 — v0.4.0**): Core panel Rust (`vpanel-core`, `vpaneld` + SQLite, headless `vpanel-agent`), Signed `.vpkg` Plugin Engine + Unix Domain Socket Sidecar Supervisor, 3-Node Docker Sandbox, serta **plugin sidecar resmi nyata pertama (`crates/vpanel-plugin-nginx`)** yang menulis vhost Nginx, memvalidasi `nginx -t`, dan me-reload Nginx secara nyata sudah lengkap.

## 2. Struktur Direktori
- `web/` — Proyek SvelteKit (Svelte 5 Runes, TypeScript, Tailwind CSS v4, `@sveltejs/adapter-static`).
- `crates/` — Workspace Rust:
  - `crates/vpanel-core` — Shared engine (`sysinfo` metrics, Argon2id/TOTP auth, PTY terminal, systemd, safe filesystem, firewall, cron, **Signed `.vpkg` Plugin Engine**, config, tipe JSON, Axum core API/WS router).
  - `crates/vpaneld` — Control Plane daemon (dual-port `:8443` Admin & `:2083` Customer Portal, Multi-Node Fleet Proxy ke `vpanel-agent`, opsional `embed-ui` via `rust-embed` + flag `--headless`).
  - `crates/vpanel-agent` — Headless Target VPS Agent (**0 KB WebUI**, Bearer token auth, ultra-ringan untuk node target).
  - `crates/vpanel-plugin-nginx` — Plugin sidecar resmi #1 (Unix Domain Socket IPC, mengelola virtual host `nginx` nyata, TLS 1.3/HSTS, `nginx -t`, & reload).
  - `crates/vpanel-plugin-docker` — Plugin sidecar resmi #2 (Unix Domain Socket IPC langsung ke `/var/run/docker.sock`, manajemen container/image/volume nyata, Self-Protection Guard, & CIS Image Audit).
- `docs/` — Dokumentasi arsitektur (`ARCHITECTURE.md`), roadmap (`PLAN.md`), dan spesifikasi plugin (`PLUGIN_SPEC.md`).
- `CHANGELOG.md` — Selalu perbarui bagian `[Unreleased]` atau versi rilis saat menambah/mengubah fitur signifikan.

## 3. Konvensi Teknis WebUI (`web/`)

### Svelte 5 & SvelteKit
- Gunakan **Svelte 5 Runes** (`$state`, `$derived`, `$effect`, `$props`, `$bindable`). Hindari `export let`, `$:`, dan legacy `writable` stores kecuali sangat diperlukan.
- Konfigurasi SPA statis (`ssr = false`, `prerender = false` di `src/routes/+layout.ts`, dengan `fallback: 'index.html'` di `svelte.config.js`) agar hasil `web/build/` dapat langsung di-embed ke binary Rust (`rust-embed`).
- Gunakan `@lucide/svelte` untuk ikon (bukan `lucide-svelte` yang deprecated).

### Styling, Tema & Modern Web Practices
- Gunakan **Tailwind CSS v4** (`@tailwindcss/vite`) bersama semantic CSS custom properties memakai `light-dark()`.
- **Dark/Light Mode**:
  - Default selalu mengikuti OS (`<meta name="color-scheme" content="light dark">`).
  - `:root` tetap mendeklarasikan `color-scheme: light dark` dan memetakan override `<meta>` via `:has(> head > meta[name="color-scheme"][content="dark"|"light"])`.
  - FOUC prevention dijalankan lewat inline `<script>` kecil di `src/app.html` tepat setelah `<meta name="color-scheme">`.
  - Toggle di header bersifat 2-state pintar (revert ke system jika target cocok dengan preferensi OS); halaman Settings menyediakan kontrol 3-state eksplisit (System, Light, Dark).
- **Dialogs**: Selalu gunakan native `<dialog>` dengan `showModal()`, `aria-labelledby`, `overscroll-behavior: contain` pada `dialog:modal` & `dialog::backdrop`, dan `closedby="any"` (dengan fallback pointer click-outside untuk browser tanpa `closedBy`).
- **Tables**: Gunakan semantik `<table>` (`<thead>`, `<tbody>`, `<th scope="row">`) dibungkus container `role="region"` + `tabindex="0"` + `container-type: inline-size`.
- **Accessibility**: Hormati `prefers-reduced-motion`, pastikan navigasi keyboard berfungsi penuh, gunakan live region / `ariaNotify` untuk notifikasi.

### Mock API & Integrasi Rust Nantinya
- Semua data dan aksi sistem **WAJIB** melewati modul di `web/src/lib/api/` (`types.ts`, `client.ts`, `mock-data.ts`).
- Jangan menaruh hardcoded mock data acak langsung di dalam file route tanpa tipe kontrak yang jelas, agar migrasi Phase 2 dari Mock ke HTTP/WebSocket Rust (`axum`) cukup mengganti implementasi adapter API.
- Perubahan state plugin (install, enable, disable, uninstall, update) harus persisten di `localStorage` pada mode mock dan langsung bereaksi pada Sidebar, Dashboard Widgets, dan dynamic route `/plugins/[id]`.

## 4. Perintah Validasi Wajib
Sebelum menyelesaikan tugas apa pun yang mengubah kode di `web/`, jalankan:
```bash
cd /home/supardi/Projects/vpanel/web
pnpm check       # TypeScript & Svelte diagnostics (0 errors, 0 warnings)
pnpm test        # Vitest + @testing-library/svelte + happy-dom (cepat, ~1-2 detik)
pnpm test:e2e    # Playwright headless Chromium E2E & smoke test semua rute
pnpm build       # Static SPA build ke web/build/
```
Atau jalankan `pnpm test:all && pnpm build`. Semua harus sukses dengan exit code `0`.

Untuk perubahan kode Rust di `crates/`:
```bash
cd /home/supardi/Projects/vpanel
cargo test                          # Unit & Axum router integration tests seluruh workspace
cargo check --no-default-features -p vpaneld  # Pastikan mode headless tanpa WebUI tetap compile
cargo build --release               # Build binary vpaneld & vpanel-agent optimal
```

## 5. Aturan Dokumentasi & Versioning
- Setiap perubahan arsitektur atau milestone: update `docs/PLAN.md` dan `docs/ARCHITECTURE.md`.
- Setiap perubahan fitur/bugfix user-facing: catat di `CHANGELOG.md` mengikuti format [Keep a Changelog](https://keepachangelog.com/) dan Semantic Versioning.
