# Panduan Demo Server Multi-VPS Menggunakan Docker Sandbox

> [English](../DOCKER_SANDBOX.md) | **Bahasa Indonesia**

Dokumen ini menjelaskan cara membuat dan menguji **lab demo 3-VPS vPanel** secara lokal menggunakan **Docker** tanpa perlu menyewa VPS cloud dan tanpa mengubah konfigurasi OS host (laptop/PC) Anda.

---

## 1. Arsitektur Demo 3-Node

Lab sandbox menjalankan **3 container Linux (`debian:bookworm-slim`)** yang saling terhubung melalui jaringan privat Docker (`vpanel-fleet`):

```mermaid
flowchart LR
    Browser["Browser Lokal"] -->|"Admin UI + API :8443 / HTTPS :443"| CP["vpanel-control\n(vps-jkt-01 / vpaneld)\nEmbedded WebUI + SQLite + Sidecars"]
    Browser -->|"Customer Portal :2083 / HTTPS :443\n(Isolasi Tanpa Admin API)"| CP
    CP -->|"Bearer Auth :9443\n(Private Network)"| SG["vpanel-edge-sg\n(vps-sg-edge-02 / vpanel-agent)\n0 KB WebUI"]
    CP -->|"Bearer Auth :9443\n(Private Network)"| EU["vpanel-edge-eu\n(vps-fra-db-03 / vpanel-agent)\n0 KB WebUI"]
```

Setiap container sudah di-seed otomatis dengan:
- Direktori sandbox `/srv/vpanel-sandbox/` (`etc/vpanel/node.toml`, `sites/acme.example.com/index.html`, `backups/`, `logs/`) untuk menguji **Safe Filesystem API** (`list`, `read`, `write`, `chmod`, dan blokir path traversal).
- Contoh `crontab` nyata (`Sandbox Health Heartbeat` & `Nightly Sandbox Cleanup`) untuk menguji **Cron API**.
- Paket `ufw` + capability `NET_ADMIN` khusus di dalam container untuk menguji **Firewall API** tanpa menyentuh firewall host.
- Shell `/bin/bash` interaktif untuk menguji **Live Linux PTY WebSocket Terminal** (`/ws/v1/terminal`).
- Binary sidecar resmi (`vpanel-plugin-nginx` + `nginx`, serta `vpanel-plugin-docker` yang terhubung ke `/var/run/docker.sock`) di `vpanel-control`.

---

## 2. Prasyarat

- **Docker Engine** (v24+) dan **Docker Compose v2** (`docker compose version`).
- Port lokal `80`, `443`, `8443`, dan `2083` sedang tidak dipakai aplikasi lain (hanya di-bind ke `127.0.0.1` sehingga aman dan tidak terekspos ke jaringan Wi-Fi/publik).

---

## 3. Quick Start

Jalankan dari root repositori `vpanel`:

```bash
# 1. Buat & jalankan seluruh 3-node demo server (+ auto-register 2 headless agent)
./scripts/demo-docker.sh up

# 2. Cek status container, healthcheck, serta pemakaian RAM & CPU nyata
./scripts/demo-docker.sh status

# 3. Lihat log real-time semua container (atau spesifik 1 container)
./scripts/demo-docker.sh logs
./scripts/demo-docker.sh logs vpanel-control

# 4. Jalankan uji integrasi E2E otomatis 10-tahap
#    (Dual-Port, Auth, SafeFs, Cron, Firewall, Fleet Proxy, Signed .vpkg,
#     Nginx TLS 1.3 + WAF, Docker CIS Audit, Security Audit & HMAC Webhooks)
./scripts/demo-docker.sh test

# 5. Reset demo server ke kondisi bersih awal
./scripts/demo-docker.sh reset

# 6. Matikan & hapus semua container demo (0 sisa di host)
./scripts/demo-docker.sh down
```

---

## 4. Kredensial & Endpoint Demo

| Layanan | URL / Alamat | Keterangan / Kredensial |
| --- | --- | --- |
| **Admin Control Plane** | `http://127.0.0.1:8443` (atau `https://panel.vpanel.test`) | Username: `supardi`, Password: `vpanel-sandbox` (Argon2id + `HttpOnly` Cookie) |
| **Customer Hosting Portal** | `http://127.0.0.1:2083` (atau `https://portal.vpanel.test`) | Terisolasi penuh — `/` redirect ke `/portal/login`, semua `/api/v1/*` Admin diblokir (`404`) |
| **Target Agent #1 (SG)** | `http://vpanel-edge-sg:9443` | Internal jaringan `vpanel-fleet` saja · **0 KB WebUI** · Token: `sandbox-sg-token-2026` |
| **Target Agent #2 (EU)** | `http://vpanel-edge-eu:9443` | Internal jaringan `vpanel-fleet` saja · **0 KB WebUI** · Token: `sandbox-eu-token-2026` |

---

## 5. Contoh Uji Manual via `curl`

```bash
# 1. Login Argon2id & simpan HttpOnly cookie sesi
curl -c /tmp/vp.cookie -H "Content-Type: application/json" \
  -d '{"username":"supardi","password":"vpanel-sandbox"}' \
  http://127.0.0.1:8443/api/v1/auth/login

# 2. Cek daftar remote headless agent yang terdaftar di SQLite Fleet Registry
curl -b /tmp/vp.cookie http://127.0.0.1:8443/api/v1/fleet/nodes

# 3. Ambil metrik & daftar file dari VPS target Singapore lewat Control Plane Proxy
curl -b /tmp/vp.cookie http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/system/summary
curl -b /tmp/vp.cookie http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/files

# 4. Uji proteksi path traversal (harus ditolak HTTP 400)
curl -i -b /tmp/vp.cookie "http://127.0.0.1:8443/api/v1/files/content?path=../../../etc/passwd"
```

---

## 6. Menambah Node Target Demo Tambahan (Opsional)

Ingin menyimulasikan VPS target ke-4 secara instan?

```bash
docker run -d --name vpanel-edge-us --hostname vps-us-west-04 \
  --network vpanel_vpanel-fleet \
  -e VPANEL_AGENT_ADDR=0.0.0.0:9443 \
  -e VPANEL_AGENT_TOKEN=sandbox-us-token-2026 \
  -e VPANEL_REGION="US West (Headless)" \
  -e VPANEL_FILES_ROOT=/srv/vpanel-sandbox \
  vpanel-agent-sandbox:local
```

Lalu daftarkan `http://vpanel-edge-us:9443` ke `vpaneld` lewat `POST /api/v1/fleet/nodes` (atau modal **Add Server** di `/servers`).

---

## 7. Wildcard Local TLD (`*.test` → `127.0.0.1`) & HTTPS TLS 1.3 Terpercaya

Ingin mengakses sandbox & situs uji coba lewat domain realistis (`https://panel.vpanel.test`, `https://portal.vpanel.test`, `https://tokobagus.test`) tanpa edit `/etc/hosts` manual dan persisten lintas reboot?

Gunakan skrip helper Linux (`dnsmasq` + `systemd-resolved` split-DNS pada interface dummy `vpanel0` sehingga DNS internet utama/DoT tidak terganggu):

```bash
# 1. Pasang split-DNS wildcard *.test -> 127.0.0.1 (persisten saat reboot)
sudo ./scripts/setup-local-tld.sh install

# 2. Buat sertifikat wildcard HTTPS terpercaya (mkcert) untuk *.test & *.vpanel.test
./scripts/setup-local-tld.sh tls

# 3. Nyalakan / reload Docker sandbox agar HTTPS TLS 1.3 (port 443) aktif
./scripts/demo-docker.sh up

# Cek status dnsmasq, vpanel0, sertifikat TLS, & uji resolve (tanpa sudo)
./scripts/setup-local-tld.sh status

# Hapus bersih split-DNS kapan saja
sudo ./scripts/setup-local-tld.sh uninstall
```

Setelah langkah 1–3 aktif, Anda bisa langsung membuka tanpa mengetik port dengan **HTTPS TLS 1.3 valid**:
- `https://panel.vpanel.test` — Admin Control Plane (WebSocket + PTY Terminal)
- `https://portal.vpanel.test` — Customer Hosting Portal (Terisolasi)
- `https://tokobagus.test` — Virtual host dengan Auto-SSL + Force HTTPS 301 + HSTS + WAF dari `vpanel-plugin-nginx`

---

## 8. Catatan Perbedaan Sandbox Docker vs VPS Produksi

- **Systemd PID 1**: Container `debian:bookworm-slim` standar menjalankan `vpaneld`/`vpanel-agent` langsung sebagai PID 1 (ringan, boot < 1 detik, RAM ~10 MB), sehingga `systemctl` di dalam container tidak aktif. Untuk uji `systemd` penuh, gunakan VM lokal (**Incus / LXD / Multipass**).
- **TLS & Jaringan**: Di produksi nyata, selalu pasang reverse proxy TLS 1.3 di depan `:8443`/`:2083` dan jalankan komunikasi `vpaneld ↔ vpanel-agent` melewati **WireGuard / Tailscale / SSH Tunnel / mTLS**.
