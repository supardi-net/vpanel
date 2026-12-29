# Changelog

Semua perubahan penting pada proyek **vPanel** akan didokumentasikan di file ini.

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/), dan proyek ini menggunakan [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Planned
- Phase 2: Inisialisasi backend core daemon Rust (`vpaneld`) menggunakan `axum`, `tokio`, dan `sysinfo`.
- Phase 2: Embedding static build SvelteKit (`web/build`) ke dalam binary Rust via `rust-embed`.
- Phase 3: Implementasi Plugin Engine, signature verification, dan registry unduhan plugin resmi.

## [0.1.0] - 2026-12-29

### Added
- **Dokumentasi & AI Context**: Menambahkan `README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/PLAN.md`, `docs/ARCHITECTURE.md`, dan `docs/PLUGIN_SPEC.md`.
- **Fondasi WebUI (`web/`)**: Inisialisasi SvelteKit (Svelte 5 Runes), TypeScript, Tailwind CSS v4, `@lucide/svelte`, dan `@sveltejs/adapter-static` untuk output SPA yang siap di-embed ke binary Rust.
- **Sistem Tema Modern**: Dukungan Dark/Light/System berbasis CSS `color-scheme` & `light-dark()` dengan FOUC prevention, sync antar tab, toggle cepat di header, dan kontrol 3-state di Settings.
- **Mock API & Plugin State Engine**: Layer kontrak TypeScript (`web/src/lib/api/`) + store reaktif Svelte 5 dengan simulasi download/install/update/enable/disable/uninstall plugin yang persisten di `localStorage`.
- **Halaman Core WebUI**:
  - **Dashboard & System Monitor**: Metrik real-time CPU, RAM, Disk, Network, aktivitas terbaru, dan slot widget dinamis dari plugin yang aktif.
  - **Plugin Marketplace & Manager**: Katalog plugin modular (Mail Server, Nginx Proxy, PostgreSQL, Docker Engine, PowerDNS, S3 Backup, Fail2Ban, Redis), simulasi progres unduhan, filter kategori, inspeksi permission & ukuran paket.
  - **Dynamic Plugin Workspace (`/plugins/[id]`)**: Host antarmuka dinamis untuk plugin yang sudah terpasang & aktif, muncul otomatis di sidebar.
  - **Web Terminal**: Emulator terminal interaktif (simulasi shell Linux dasar: `help`, `ls`, `uname`, `free`, `df`, `uptime`, `vpanel plugins`, `clear`, dll).
  - **Services Manager (`systemd`)**: Kontrol start/stop/restart/enable-at-boot serta inspeksi log unit service.
  - **File Manager**: Browser direktori, preview/edit file teks, buat file/folder, dan info permission.
  - **Cron Jobs**: Daftar jadwal cron, preset ekspresi, toggle aktif/nonaktif, dan eksekusi manual.
  - **Users & SSH Keys**: Manajemen akun OS/panel, role, dan public SSH keys.
  - **Firewall**: Manajemen aturan inbound/outbound (UFW/nftables style) dan toggle status firewall.
  - **Settings**: Konfigurasi host, tema 3-state, channel registry plugin, dan reset demo state.
