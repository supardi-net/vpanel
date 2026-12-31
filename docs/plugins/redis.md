# Redis In-Memory Cache (`redis-cache`)

- **Crate**: `crates/vpanel-plugin-redis`
- **Plugin ID**: `redis-cache`
- **WebUI Route**: `/plugins/redis-cache`
- **Layanan OS**: `redis-server` (native RESP2 TCP client)

## Kelengkapan Fitur
- **Live Telemetry (`INFO`)**: Pemantauan memori terpakai, hit/miss ratio, jumlah key per DB, klien terhubung, dan uptime langsung via protokol native RESP2.
- **Slowlog Inspector**: Membaca `SLOWLOG GET` untuk mendeteksi query Redis yang lambat.
- **Runtime Configuration (`CONFIG SET`)**: Penyesuaian `maxmemory`, `maxmemory-policy` (`allkeys-lru`, `volatile-lru`, dll.), dan persistence RDB/AOF.
- **Redis 7 ACL Manager**: Pembuatan user ACL granular dengan pembatasan command dan key prefix.

## Keamanan & Guardrails
- **`default` User Guard**: Mencegah penghapusan atau penguncian tak sengaja pada ACL `default` yang memutus panel/aplikasi.
- Default terikat ke `127.0.0.1` saat dipasang via `setup-stack.sh`.

## Instalasi Stack OS
```bash
curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --redis
```
