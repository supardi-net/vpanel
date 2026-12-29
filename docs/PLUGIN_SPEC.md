# Spesifikasi Sistem Plugin — vPanel (`PLUGIN_SPEC.md`)

Sistem plugin adalah inti diferensiasi **vPanel**. Fitur berat seperti Mail Server, Web Server, Database, Container, DNS, dan Backup tidak dikompilasi ke dalam core `vpaneld`, melainkan didistribusikan sebagai paket plugin terpisah.

---

## 1. Struktur Paket Plugin (`.vpkg` / tarball terverifikasi)

```text
vpanel-plugin-mail-1.4.2-linux-amd64.tar.zst
├── plugin.toml          # Manifest metadata, dependensi OS, permissions, & UI slots
├── plugin.sig           # Tanda tangan Ed25519 dari publisher/registry
├── bin/
│   └── vpanel-maild     # Backend adapter / worker plugin (berkomunikasi via Unix socket)
└── ui/
    └── entry.js         # Frontend ES Module (opsional) atau deklarasi schema UI
```

## 2. Format Manifest (`plugin.toml`)

```toml
[plugin]
id = "mail-suite"
name = "Mail Server Suite"
version = "1.4.2"
author = "vPanel Official"
category = "mail"
description = "Full mail stack dengan Postfix, Dovecot, Rspamd, DKIM, dan manajemen mailbox."
min_core_version = "0.2.0"
download_size_mb = 18.4
installed_size_mb = 64.0

[runtime]
entrypoint = "bin/vpanel-maild"
ipc = "unix-socket"
systemd_unit = "vpanel-plugin-mail.service"
os_packages = ["postfix", "dovecot-core", "dovecot-imapd", "rspamd"]

[permissions]
filesystem = ["/etc/postfix", "/etc/dovecot", "/var/mail"]
systemd_units = ["postfix.service", "dovecot.service", "rspamd.service"]
network_ports = [25, 465, 587, 993]
require_root_helper = true

[ui]
nav_label = "Mail Server"
nav_icon = "mail"
route = "/plugins/mail-suite"
dashboard_widget = true
```

## 3. Lifecycle Plugin

1. **Available (Remote Registry)**: Terdaftar di Marketplace, 0 byte di disk VPS.
2. **Downloading & Verifying**: `vpaneld` mengunduh paket `.vpkg`, memeriksa checksum SHA-256 & signature Ed25519, lalu mengekstrak ke `/var/lib/vpanel/plugins/<id>/`.
3. **Installing**: Menjalankan hook instalasi (dan opsional memasang dependensi paket OS yang disetujui user setelah melihat daftar permission).
4. **Enabled (Active)**:
   - Sidebar WebUI otomatis menampilkan entri menu plugin di grup **Plugins**.
   - Widget dashboard plugin (jika ada) muncul di halaman Dashboard.
   - Route `/plugins/<id>` aktif melayani workspace plugin.
5. **Disabled (Installed, Stopped)**: Service plugin dihentikan, menu navigasi & widget disembunyikan, namun data konfigurasi tetap tersimpan.
6. **Uninstalling**: Service dihentikan, file plugin dibersihkan, ruang disk dikembalikan (dengan opsi menjaga atau menghapus data user).

## 4. UI Extension Points (Slot di WebUI)

| Slot | Lokasi | Deskripsi |
| --- | --- | --- |
| `sidebar.plugins` | Sidebar kiri | Tautan cepat menuju `/plugins/[id]` dengan badge status aktif |
| `dashboard.widgets` | Halaman Dashboard | Kartu ringkas metrik/status khusus plugin (mis. antrian mail, container aktif) |
| `workspace.page` | `/plugins/[id]` | Halaman utama manajemen penuh fitur plugin |
| `settings.section` | Halaman Settings | *(Phase 3)* Pengaturan khusus plugin |

## 5. Model Keamanan Plugin
- **Explicit Permissions**: Sebelum menekan *Install*, WebUI selalu menampilkan daftar permission (`filesystem`, `network_ports`, `systemd_units`, `os_packages`) kepada administrator.
- **Signature Verification**: Hanya plugin bertanda tangan valid dari registry tepercaya yang boleh dipasang secara default.
- **Process Isolation**: Setiap plugin berjalan sebagai proses terpisah berkomunikasi melalui Unix Domain Socket di bawah `/run/vpanel/plugins/<id>.sock`.
