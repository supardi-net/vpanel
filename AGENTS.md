# AGENTS.md — Panduan AI Coding Agent untuk vPanel

File ini menjadi sumber kebenaran utama (context & rules) bagi AI coding agent yang mengerjakan repositori **vPanel**.

## 1. Visi Produk
vPanel adalah VPS Control Panel berbasis **Rust (backend core)** + **SvelteKit SPA (WebUI)** dengan filosofi **Micro-Core + Downloadable Plugins**:
- Core panel harus tetap kecil, cepat, dan minim dependensi runtime.
- Semua layanan domain besar (Mail Server, Web Server, Database, Docker, DNS, Backup, Monitoring Lanjutan) adalah **plugin terpisah** yang dapat diunduh, dipasang, diaktifkan/nonaktifkan, diperbarui, dan dicopot.
- Tahap saat ini (**Phase 1 — v0.1.x**) berfokus menyelesaikan **WebUI lengkap + Mock API Layer** yang mencerminkan kontrak API Rust nantinya.

## 2. Struktur Direktori
- `web/` — Proyek SvelteKit (Svelte 5 Runes, TypeScript, Tailwind CSS v4, `@sveltejs/adapter-static`).
- `docs/` — Dokumentasi arsitektur (`ARCHITECTURE.md`), roadmap (`PLAN.md`), dan spesifikasi plugin (`PLUGIN_SPEC.md`).
- `CHANGELOG.md` — Selalu perbarui bagian `[Unreleased]` atau versi rilis saat menambah/mengubah fitur signifikan.
- `crates/` — *(Belum dibuat di Phase 1)* Workspace Rust untuk daemon `vpaneld` dan `vpanel-plugin-sdk`.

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

## 5. Aturan Dokumentasi & Versioning
- Setiap perubahan arsitektur atau milestone: update `docs/PLAN.md` dan `docs/ARCHITECTURE.md`.
- Setiap perubahan fitur/bugfix user-facing: catat di `CHANGELOG.md` mengikuti format [Keep a Changelog](https://keepachangelog.com/) dan Semantic Versioning.
