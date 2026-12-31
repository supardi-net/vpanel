# AGENTS.md — Panduan AI Coding Agent untuk vPanel

File ini menjadi sumber kebenaran utama (context & rules) bagi AI coding agent yang mengerjakan repositori **vPanel**.

## 1. Visi Produk
vPanel adalah VPS Control Panel berbasis **Rust (backend core)** + **SvelteKit SPA (WebUI)** dengan filosofi **Micro-Core + Downloadable Plugins**:
- Core panel harus tetap kecil, cepat, dan minim dependensi runtime.
- Semua layanan domain besar (Mail Server, Web Server, Database, Docker, DNS, Backup, Monitoring Lanjutan) adalah **plugin terpisah** yang dapat diunduh, dipasang, diaktifkan/nonaktifkan, diperbarui, dan dicopot.
- Tahap saat ini (**Phase 6 selesai — v0.7.1**, menuju **Phase 7 — v0.8.0**): Core panel Rust (`vpanel-core`, `vpaneld` + SQLite + WebAuthn Passkeys, headless `vpanel-agent`), Signed `.vpkg` Plugin Engine + Remote Signed Registry + Unix Domain Socket Sidecar Supervisor, **12 plugin sidecar resmi nyata** (dokumentasi fitur lengkap di `docs/plugins/`), Enterprise Mail + CalDAV/CardDAV Auto-Discovery, Real OpenSSH Hardening (`00-vpanel-hardening.conf`), halaman `/account`, dan 3-Node Docker Sandbox.

## 2. Struktur Direktori
- `web/` — Proyek SvelteKit (Svelte 5 Runes, TypeScript, Tailwind CSS v4, `@sveltejs/adapter-static`).
- `crates/` — Workspace Rust:
  - `crates/vpanel-core` — Shared engine (`sysinfo` metrics, Argon2id/TOTP auth, PTY terminal, systemd, safe filesystem, firewall, cron, **Signed `.vpkg` Plugin Engine**, config, tipe JSON, Axum core API/WS router).
  - `crates/vpaneld` — Control Plane daemon (dual-port `:8443` Admin & `:2083` Customer Portal, Multi-Node Fleet Proxy ke `vpanel-agent`, opsional `embed-ui` via `rust-embed` + flag `--headless`).
  - `crates/vpanel-agent` — Headless Target VPS Agent (**0 KB WebUI**, Bearer token auth, ultra-ringan untuk node target).
  - `crates/vpanel-plugin-nginx` — Plugin sidecar resmi #1 (Unix Domain Socket IPC, vhost Nginx nyata, TLS 1.3/HSTS/WAF, X.509/RFC 6125 TLS Inspector, Basic Auth, Redirects, ACME DNS-01).
  - `crates/vpanel-plugin-docker` — Plugin sidecar resmi #2 (Unix Domain Socket ke `/var/run/docker.sock`, container/image/volume/Compose Stack YAML nyata, Self-Protection Guard & CIS Audit).
  - `crates/vpanel-plugin-postgres` — Plugin sidecar resmi #3 (`psql`, `pg_dump`/`pg_restore`, SCRAM-SHA-256 roles, `pg_hba.conf`, tuning).
  - `crates/vpanel-plugin-backup` — Plugin sidecar resmi #4 (`restic` AES-256 encrypted backup ke S3/R2/SFTP/Local).
  - `crates/vpanel-plugin-mail` — Plugin sidecar resmi #5 (Postfix + Dovecot `mail_crypt` EC P-256 Zero-Access + OpenDKIM + Rspamd milter + Sieve/OOO + Zero-Trust Webmail `/webmail`).
  - `crates/vpanel-plugin-dns` — Plugin sidecar resmi #6 (Authoritative BIND9 zones, DNSSEC, `named-checkzone`, live `dig`).
  - `crates/vpanel-plugin-fail2ban` — Plugin sidecar resmi #7 (`fail2ban-client` jails, ban/unban, allowlist & loopback guard).
  - `crates/vpanel-plugin-redis` — Plugin sidecar resmi #8 (Native RESP2 client ke `redis-server`, `INFO`/`SLOWLOG`, `CONFIG SET`, Redis 7 ACL & `default` guard).
  - `crates/vpanel-plugin-mariadb` — Plugin sidecar resmi #9 (`mariadb`/`mariadb-dump`, least-privilege grants, InnoDB tuning & system schema/root guard).
  - `crates/vpanel-plugin-php` — Plugin sidecar resmi #10 (Multi-version PHP-FPM, Nginx FastCGI vhost, WordPress hardening, staging clone/push & OPcache flush).
  - `crates/vpanel-plugin-uptime` — Plugin sidecar resmi #11 (Uptime Kuma-lite HTTP/HTTPS & TCP monitor untuk endpoint eksternal/internal apa pun, heartbeat timeline, 24h/7d/30d uptime %, latency chart & alert Telegram/Discord/Slack/Webhook).
  - `crates/vpanel-plugin-git-apps` — Plugin sidecar resmi #12 (Git Deploy & App Manager tanpa Dockerfile untuk Node.js/Next.js/SvelteKit/Python/Go/Static via Ed25519 SSH deploy key, editor `.env` `0600`, systemd + Nginx TLS 1.3 reverse proxy, & auto-redeploy HMAC-SHA256 webhook).
- `docs/` — Dokumentasi arsitektur (`ARCHITECTURE.md`), roadmap (`PLAN.md`), dan spesifikasi plugin (`PLUGIN_SPEC.md`).
- `CHANGELOG.md` — Selalu perbarui bagian `[Unreleased]` atau versi rilis saat menambah/mengubah fitur signifikan.

## 3. Konvensi Teknis WebUI (`web/`)

### Svelte 5 & SvelteKit
- Gunakan **Svelte 5 Runes** (`$state`, `$derived`, `$effect`, `$props`, `$bindable`). Hindari `export let`, `$:`, dan legacy `writable` stores kecuali sangat diperlukan.
- Konfigurasi SPA statis (`ssr = false`, `prerender = false` di `src/routes/+layout.ts`, dengan `fallback: 'index.html'` di `svelte.config.js`) agar hasil `web/build/` dapat langsung di-embed ke binary Rust (`rust-embed`).
- Gunakan `@lucide/svelte` untuk ikon (bukan `lucide-svelte` yang deprecated). **Jangan pernah menggunakan emoji (seperti 📁, 📄, 🚀, dll.) di WebUI** — selalu gunakan ikon vektor `@lucide/svelte`.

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
cd web
pnpm check       # TypeScript & Svelte diagnostics (0 errors, 0 warnings)
pnpm test        # Vitest + @testing-library/svelte + happy-dom (cepat, ~1-2 detik)
pnpm test:e2e    # Playwright headless Chromium E2E & smoke test semua rute
pnpm build       # Static SPA build ke web/build/
```
Atau jalankan `pnpm test:all && pnpm build`. Semua harus sukses dengan exit code `0`.

Untuk perubahan kode Rust di `crates/`:
```bash
cargo test                          # Unit & Axum router integration tests seluruh workspace
cargo check --no-default-features -p vpaneld  # Pastikan mode headless tanpa WebUI tetap compile
cargo build --release               # Build binary vpaneld & vpanel-agent optimal
```

## 5. Aturan Dokumentasi & Versioning
- Setiap perubahan arsitektur atau milestone: update `docs/PLAN.md` dan `docs/ARCHITECTURE.md`.
- Setiap perubahan fitur/bugfix user-facing: catat di `CHANGELOG.md` mengikuti format [Keep a Changelog](https://keepachangelog.com/) dan Semantic Versioning.

## 6. Mode Develop Cepat & Disk Hygiene (Wajib Diikuti)
Agar iterasi build tetap cepat (<15–20 detik) tanpa membuat disk host membengkak:
1. **Docker BuildKit Quota Cap (Jangan `prune -af` tiap rebuild)**:
   - Selalu gunakan `docker image prune -f && docker builder prune --reserved-space 4GB -f` (bukan `prune -af` di tengah pengembangan) agar cache Cargo & pnpm di BuildKit tetap hangat (~15 detik rebuild) namun ukuran cache otomatis dibatasi maksimal **4 GB**.
   - Jalankan `./scripts/demo-docker.sh prune` (full clean) hanya ketika disk perlu dikosongkan total atau di akhir sesi besar.
2. **Jangan `cargo clean` di tengah iterasi Rust**:
   - Biarkan `target/` tetap ada selama masih mengedit/menguji crate Rust agar `cargo test` & `cargo check` incremental berjalan dalam hitungan detik.
   - Jalankan `cargo clean` **sekali saja di akhir milestone** (atau saat `target/` melampaui ~3 GB), dan pantau sisa disk lewat `df -h /`.
3. **Iterasi WebUI Cepat**:
   - Untuk perubahan WebUI-only tanpa perubahan Rust, gunakan `cd web && pnpm dev` (hot-reload `<100ms`, 0 MB build Docker) selama eksperimen harian, lalu lakukan 1x rebuild container `docker compose -f docker-compose.sandbox.yml up -d --build vpanel-control` saat finalisasi.
   - Hindari `cargo test` jika tidak ada file di `crates/` yang berubah.
