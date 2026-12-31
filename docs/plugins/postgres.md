# PostgreSQL Database (`postgres-db`)

- **Crate**: `crates/vpanel-plugin-postgres`
- **Plugin ID**: `postgres-db`
- **WebUI Route**: `/plugins/postgres-db`
- **Layanan OS**: `postgresql` (`psql`, `pg_dump`, `pg_restore`)

## Kelengkapan Fitur
- **Database Manager**: Membuat dan menghapus database PostgreSQL, melihat ukuran storage, encoding, dan jumlah koneksi aktif.
- **Role & Authentication**: Manajemen role dengan hashing **SCRAM-SHA-256** dan pembatasan hak akses per database.
- **Backup & Restore**: Dump SQL/custom format via `pg_dump` dan pemulihan via `pg_restore`.
- **Network & Tuning**: Manajemen aturan `pg_hba.conf` dan parameter performa (`shared_buffers`, `work_mem`, `max_connections`).
- **Table Browser**: Inspeksi schema, tabel, dan preview baris secara read-only langsung di WebUI.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --postgres
```
