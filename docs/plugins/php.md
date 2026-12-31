# PHP & WordPress Manager (`php-wordpress`)

- **Crate**: `crates/vpanel-plugin-php`
- **Plugin ID**: `php-wordpress`
- **WebUI Route**: `/plugins/php-wordpress`
- **Layanan OS**: `php*-fpm` (8.1 / 8.2 / 8.3 / 8.4), `nginx`

## Kelengkapan Fitur
- **Multi-Version PHP-FPM**: Deteksi dan pengelolaan beberapa versi PHP-FPM secara paralel, konfigurasi `php.ini` (`memory_limit`, `upload_max_filesize`, `max_execution_time`), dan **OPcache Flush**.
- **Nginx FastCGI Integration**: Pembuatan vhost Nginx + PHP-FPM pool terisolasi per situs.
- **WordPress Lifecycle & Hardening**:
  - Instalasi cepat WordPress, manajemen plugin/tema, dan hardening otomatis (blokir `xmlrpc.php`, nonaktifkan file editor `DISALLOW_FILE_EDIT`, proteksi `wp-config.php`).
  - **Staging Clone & Push-to-Live**: Kloning situs produksi ke subdomain staging dan push balik setelah pengujian.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --nginx --php
```
