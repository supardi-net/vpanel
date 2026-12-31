# Official vPanel Plugins Documentation

vPanel mengikuti arsitektur **Micro-Core + Downloadable Signed `.vpkg` Sidecars**. Core panel (`vpaneld`) tetap ultra-ringan, sementara setiap layanan domain besar dijalankan sebagai plugin sidecar terisolasi melalui Unix Domain Socket (`/run/vpanel/plugins/<id>.sock`).

## Daftar Plugin Resmi

| # | Plugin | Plugin ID | Crate | Layanan OS | Dokumentasi |
|---|--------|-----------|-------|------------|-------------|
| 1 | **Nginx Reverse Proxy & SSL** | `nginx-proxy` | `vpanel-plugin-nginx` | `nginx`, `certbot` | [nginx.md](./nginx.md) |
| 2 | **Docker & Compose Engine** | `docker-engine` | `vpanel-plugin-docker` | `dockerd` | [docker.md](./docker.md) |
| 3 | **PostgreSQL Database** | `postgres-db` | `vpanel-plugin-postgres` | `postgresql` | [postgres.md](./postgres.md) |
| 4 | **MariaDB / MySQL Database** | `mariadb-db` | `vpanel-plugin-mariadb` | `mariadb` | [mariadb.md](./mariadb.md) |
| 5 | **Redis In-Memory Cache** | `redis-cache` | `vpanel-plugin-redis` | `redis-server` | [redis.md](./redis.md) |
| 6 | **PHP & WordPress Manager** | `php-wordpress` | `vpanel-plugin-php` | `php*-fpm`, `nginx` | [php.md](./php.md) |
| 7 | **Mail Server Suite** | `mail-suite` | `vpanel-plugin-mail` | `postfix`, `dovecot`, `opendkim`, `radicale` | [mail.md](./mail.md) |
| 8 | **Authoritative DNS (BIND9)** | `powerdns` | `vpanel-plugin-dns` | `named` / `bind9` | [dns.md](./dns.md) |
| 9 | **S3 & Restic Encrypted Backup** | `s3-backup` | `vpanel-plugin-backup` | `restic` | [backup.md](./backup.md) |
| 10 | **Fail2Ban Intrusion Shield** | `fail2ban-shield` | `vpanel-plugin-fail2ban` | `fail2ban` | [fail2ban.md](./fail2ban.md) |
| 11 | **Uptime & Endpoint Monitor** | `uptime-monitor` | `vpanel-plugin-uptime` | Native Rust (0 daemon OS) | [uptime.md](./uptime.md) |
| 12 | **Git Deploy & App Manager** | `git-apps` | `vpanel-plugin-git-apps` | `git`, `systemd`, `nginx` | [git-apps.md](./git-apps.md) |

## Instalasi Stack OS Cepat (`setup-stack.sh`)

Seluruh daemon OS yang dibutuhkan plugin dapat dipasang otomatis dalam 1 perintah:

```bash
# Contoh: Web Stack Lengkap (Nginx + MariaDB + PHP + Redis + Fail2Ban + Restic)
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --all-web

# Contoh: Mail Server + CalDAV/CardDAV + DNS + Fail2Ban
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --dns --fail2ban --mail --caldav --mail-domain vpanel.dev --email admin@vpanel.dev
```

Setiap plugin berbasis daemon OS juga dilengkapi **Prerequisite Detector** otomatis di WebUI yang mendeteksi daemon yang belum terpasang/aktif dan menyediakan tombol **Copy 1-Line Setup** serta **Open Web Terminal**.
