# Spesifikasi Sistem Plugin — vPanel (`PLUGIN_SPEC.md`)

Sistem plugin adalah inti diferensiasi **vPanel**. Fitur berat seperti Mail Server, Web Server, Database, Container, DNS, Backup, Cache, dan Intrusion Shield tidak dikompilasi ke dalam core `vpaneld`, melainkan didistribusikan sebagai paket plugin terpisah (`.vpkg`).

---

## 1. Struktur Paket Plugin (`.vpkg` / `tar.zst` Terverifikasi)

Backend adapter dan Frontend UI selalu dikemas dalam **1 paket berversi sama** agar tidak pernah terjadi *version skew* antara UI dan API backend plugin.

```text
vpanel-plugin-mail-1.5.0-linux-amd64.tar.zst
├── plugin.toml          # Manifest metadata, sdk_api, permissions, & UI slots
├── plugin.sig           # Tanda tangan Ed25519 + SHA-256 checksum (standar TUF)
├── bin/
│   └── vpanel-maild     # Backend adapter Rust (berkomunikasi via Unix Domain Socket)
└── ui/
    ├── entry.js         # Frontend ES Module (~20–60 KB gzip) dengan kontrak mount/unmount
    └── style.css        # Opsional; menggunakan semantic CSS tokens vPanel (--bg-*, --accent)
```

---

## 2. Format Manifest (`plugin.toml`)

```toml
[plugin]
id = "mail-suite"
name = "Mail Server Suite"
version = "1.5.0"
sdk_api = 1
min_core_version = "0.2.0"
author = "vPanel Official"
category = "mail"
description = "Full mail stack dengan Postfix, Dovecot, Rspamd, DKIM, dan manajemen mailbox."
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

> **Kontrak `sdk_api`**: Selama `sdk_api` tidak berubah, core `vpaneld` dapat di-update berkali-kali tanpa mematahkan plugin lama (dan plugin dapat di-update tanpa perlu rebuild core).

---

## 3. Kontrak UI Bundle (ES Module `mount` / `unmount`)

Core WebUI tidak menggunakan `iframe` ataupun Module Federation yang rapuh. Sebagai gantinya:
1. `vpaneld` menyajikan aset UI plugin pada URL berversi (`Cache-Control: immutable`):
   `/api/v1/plugins/{id}/assets/{version}/entry.js`
2. Host workspace core memuat modul secara dinamis dan memanggil kontrak standar:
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
3. Plugin mewarisi langsung token tema Light/Dark vPanel (`--bg-surface`, `--text-primary`, `--accent`, `.vp-card`, `.vp-btn`, `.vp-input`, `.vp-table`) sehingga ukuran bundle sangat kecil dan konsisten.
4. Untuk plugin pihak ketiga yang sangat ringan, tersedia mode **Schema-Driven UI** tanpa JS kustom.

---

## 4. Lifecycle Plugin

1. **Available (Remote Registry)**: Terdaftar di Marketplace, 0 byte di disk VPS.
2. **Downloading & Verifying**: `vpaneld` mengunduh `.vpkg`, memeriksa SHA-256 & tanda tangan Ed25519 (plus proteksi anti-downgrade ala TUF), lalu mengekstrak ke direktori versi.
3. **Installing**: Menjalankan hook instalasi (dan memasang paket OS yang sudah disetujui admin lewat modal permission).
4. **Enabled (Active)**:
   - Sidebar WebUI otomatis menampilkan menu plugin di grup **Plugins**.
   - Widget dashboard plugin muncul di halaman Dashboard.
   - Route `/plugins/<id>` memuat UI bundle plugin.
5. **Disabled (Installed, Stopped)**: Service plugin dihentikan, menu & widget disembunyikan, namun data tetap aman.
6. **Uninstalling**: Service dihentikan, file plugin dibersihkan, ruang disk dikembalikan (dengan opsi menjaga atau menghapus data user).

---

## 5. Standar Enterprise Update & Auto-Rollback

### Layout Direktori Atomic Releases
```text
/var/lib/vpanel/plugins/mail-suite/
├── releases/
│   ├── 1.4.2/                  # Versi sebelumnya (disimpan untuk rollback 1-klik)
│   └── 1.5.0/                  # Versi baru (bin/ + ui/ + plugin.toml)
├── current -> releases/1.5.0   # Symlink dipindah secara atomic
└── backups/
    └── pre-1.5.0.tar.zst       # Snapshot state/config internal sebelum migrasi
```

### Pipeline Update 6 Tahap
1. **Review & Permission Diff Guard**:
   - Update tanpa izin tambahan: tampilkan Changelog & isi paket (`bin/` + `ui/entry.js`), lalu 1-klik update.
   - Update yang meminta **permission baru** (path filesystem, port, atau unit systemd baru): update ditahan hingga admin mencentang persetujuan **Permission Diff** secara eksplisit.
2. **Cryptographic Verification**: Cek SHA-256 & signature Ed25519 + verifikasi nomor versi monotonik (anti-rollback attack).
3. **Config Snapshot**: Backup otomatis konfigurasi & state internal plugin sebelum migrasi.
4. **Atomic Symlink Switch**: Ekstrak ke `releases/<new-ver>/`, jalankan migrasi, lalu pindah symlink `current` secara atomic.
5. **Isolated Restart & IPC Healthcheck**: Restart **hanya** daemon plugin (`vpanel-plugin-<id>.service`), lalu ping Unix socket `/run/vpanel/plugins/<id>.sock` (timeout 10 detik). Core `vpaneld` dan plugin lain tetap berjalan tanpa gangguan.
6. **Auto-Rollback & UI Hot-Swap**:
   - Jika healthcheck gagal → otomatis kembalikan symlink `current` ke versi sebelumnya, restore snapshot, dan laporkan error.
   - Jika sukses → kirim event WebSocket `plugin.updated` sehingga browser otomatis memuat `assets/<new-ver>/entry.js`.
   - Admin juga tetap memiliki tombol **Rollback 1-Klik** ke versi sebelumnya kapan saja.

### Pemisahan Tegas: Plugin Update ≠ OS Package Update
- **Update Plugin (`.vpkg`)** hanya memperbarui adapter Rust `vpanel-<id>d` dan bundle UI `ui/entry.js`.
- **Engine OS** (`nginx`, `postfix`, `postgresql`, `docker-ce`, `redis-server`, dll.) **tidak pernah** di-upgrade diam-diam saat update plugin untuk mencegah breaking change database/service. Security patch OS dikelola lewat jalur **System Updates (`apt`/`dnf`)** terpisah.

---

## 6. UI Extension Points (Slot di WebUI)

| Slot | Lokasi | Deskripsi |
| --- | --- | --- |
| `sidebar.plugins` | Sidebar kiri | Tautan cepat menuju `/plugins/[id]` dengan badge status aktif |
| `dashboard.widgets` | Halaman Dashboard | Kartu ringkas metrik/status khusus plugin |
| `workspace.page` | `/plugins/[id]` | Halaman utama manajemen penuh fitur plugin (ES Module atau Schema-Driven) |
| `settings.section` | Halaman Settings | *(Phase 3)* Pengaturan khusus plugin |

---

## 7. Model Keamanan Plugin
- **Explicit Permissions & Permission Diff**: Semua izin (`filesystem`, `network_ports`, `systemd_units`, `os_packages`) wajib disetujui saat install pertama maupun saat eskalasi izin pada update.
- **Signature Verification**: Hanya paket bertanda tangan Ed25519 valid dari registry tepercaya yang boleh dipasang secara default.
- **Process Isolation**: Setiap plugin berjalan sebagai proses terpisah di balik Unix Domain Socket `/run/vpanel/plugins/<id>.sock` dengan hak akses minimal.
