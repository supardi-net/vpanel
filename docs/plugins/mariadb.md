# MariaDB / MySQL Database (`mariadb-db`)

- **Crate**: `crates/vpanel-plugin-mariadb`
- **Plugin ID**: `mariadb-db`
- **WebUI Route**: `/plugins/mariadb-db`
- **Layanan OS**: `mariadb` (`mariadb`, `mariadb-dump`)

## Kelengkapan Fitur
- **Database Lifecycle**: Membuat, melihat ukuran, dan menghapus database dengan charset `utf8mb4` default.
- **User & Least-Privilege Grants**: Pembuatan user per database dengan isolasi host (`localhost` / `%`) dan pembatasan hak akses (`SELECT`, `INSERT`, `UPDATE`, `DELETE`, `ALL`).
- **Backup & Import**: Ekspor cepat via `mariadb-dump` dan impor SQL.
- **InnoDB Performance Tuning**: Inspeksi dan penyesuaian `innodb_buffer_pool_size`, `max_connections`, dan slow query log.
- **Table Browser**: Melihat daftar tabel, jumlah baris, dan struktur kolom langsung di WebUI.

## Keamanan & Guardrails
- **System Schema & Root Guard**: Memblokir penghapusan database sistem (`mysql`, `information_schema`, `performance_schema`, `sys`) dan akun `root`.
- Default terikat ke `127.0.0.1` saat dipasang via `setup-stack.sh`.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --mariadb
```
