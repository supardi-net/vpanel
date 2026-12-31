# S3 & Restic Encrypted Backup (`s3-backup`)

- **Crate**: `crates/vpanel-plugin-backup`
- **Plugin ID**: `s3-backup`
- **WebUI Route**: `/plugins/s3-backup`
- **Layanan OS**: `restic`

## Kelengkapan Fitur
- **AES-256 Encrypted Deduplicated Backups**: Seluruh backup dienkripsi end-to-end sebelum keluar dari VPS dengan deduplikasi blok Restic.
- **Multi-Target Repository**: Mendukung **AWS S3**, **Cloudflare R2**, **Backblaze B2 / MinIO (S3-compatible)**, **SFTP**, dan **Local Storage** (`/var/backups/vpanel`).
- **Policy & Retention Scheduler**: Konfigurasi jadwal backup otomatis dan aturan retensi (`keep-daily`, `keep-weekly`, `keep-monthly`) + pruning otomatis.
- **Snapshot Explorer & Restore**: Melihat daftar snapshot historis, ukuran, tag, dan memulihkan file/direktori tertentu ke path tujuan.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --backup
```
