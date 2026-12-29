# Multi-VPS Docker Sandbox Guide — vPanel

> **English** | [Bahasa Indonesia](id/DOCKER_SANDBOX.md)

This guide explains how to spin up and test a complete **3-node vPanel VPS lab** locally using **Docker** — without renting cloud VPS instances and without modifying your host OS.

---

## 1. 3-Node Sandbox Architecture

The sandbox runs **3 Linux containers (`debian:bookworm-slim`)** connected over an isolated Docker bridge network (`vpanel-fleet`):

```mermaid
flowchart LR
    Browser["Local Browser"] -->|"Admin UI + API :8443 / HTTPS :443"| CP["vpanel-control\n(vps-jkt-01 / vpaneld)\nEmbedded WebUI + SQLite + Sidecars"]
    Browser -->|"Customer Portal :2083 / HTTPS :443\n(Isolated, No Admin API)"| CP
    CP -->|"Bearer Auth :9443\n(Private Network)"| SG["vpanel-edge-sg\n(vps-sg-edge-02 / vpanel-agent)\n0 KB WebUI"]
    CP -->|"Bearer Auth :9443\n(Private Network)"| EU["vpanel-edge-eu\n(vps-fra-db-03 / vpanel-agent)\n0 KB WebUI"]
```

Each container is automatically seeded with:
- `/srv/vpanel-sandbox/` (`etc/vpanel/node.toml`, `sites/acme.example.com/index.html`, `backups/`, `logs/`) for testing the **Safe Filesystem API** (`list`, `read`, `write`, `chmod`, and path-traversal blocking).
- Real `crontab` entries (`Sandbox Health Heartbeat` & `Nightly Sandbox Cleanup`) for testing the **Cron API**.
- `ufw` + container-scoped `NET_ADMIN` capability for testing the **Firewall API** without touching your host firewall.
- Real `/bin/bash` for testing the **Live Linux PTY WebSocket Terminal** (`/ws/v1/terminal`).
- Official sidecar binaries (`vpanel-plugin-nginx` + `nginx`, and `vpanel-plugin-docker` mounted to `/var/run/docker.sock`) on `vpanel-control`.

---

## 2. Prerequisites

- **Docker Engine** (v24+) and **Docker Compose v2** (`docker compose version`).
- Local ports `80`, `443`, `8443`, and `2083` available on `127.0.0.1` (bound strictly to loopback — never exposed to Wi-Fi/public LAN).

---

## 3. Quick Start

Run from the root of the `vpanel` repository:

```bash
# 1. Build & boot all 3 sandbox nodes (+ auto-register both headless agents)
./scripts/demo-docker.sh up

# 2. Inspect container status, healthchecks, and real CPU/RAM usage
./scripts/demo-docker.sh status

# 3. Follow real-time logs (all containers or a specific one)
./scripts/demo-docker.sh logs
./scripts/demo-docker.sh logs vpanel-control

# 4. Run the automated 10-step E2E integration test suite
#    (Dual-Port, Auth, SafeFs, Cron, Firewall, Fleet Proxy, Signed .vpkg,
#     Nginx TLS 1.3 + WAF, Docker CIS Audit, Security Audit & HMAC Webhooks)
./scripts/demo-docker.sh test

# 5. Reset the sandbox back to a clean initial state
./scripts/demo-docker.sh reset

# 6. Stop & remove all sandbox containers (zero leftovers on host)
./scripts/demo-docker.sh down
```

---

## 4. Demo Credentials & Endpoints

| Service | URL / Address | Credentials / Notes |
| --- | --- | --- |
| **Admin Control Plane** | `http://127.0.0.1:8443` (or `https://panel.vpanel.test`) | Username: `supardi`, Password: `vpanel-sandbox` (Argon2id + `HttpOnly` Cookie) |
| **Customer Hosting Portal** | `http://127.0.0.1:2083` (or `https://portal.vpanel.test`) | Strictly isolated — `/` redirects to `/portal/login`, all Admin `/api/v1/*` routes return `404` |
| **Target Agent #1 (SG)** | `http://vpanel-edge-sg:9443` | Internal `vpanel-fleet` network only · **0 KB WebUI** · Token: `sandbox-sg-token-2026` |
| **Target Agent #2 (EU)** | `http://vpanel-edge-eu:9443` | Internal `vpanel-fleet` network only · **0 KB WebUI** · Token: `sandbox-eu-token-2026` |

---

## 5. Manual `curl` Verification Examples

```bash
# 1. Login via Argon2id and save the HttpOnly session cookie
curl -c /tmp/vp.cookie -H "Content-Type: application/json" \
  -d '{"username":"supardi","password":"vpanel-sandbox"}' \
  http://127.0.0.1:8443/api/v1/auth/login

# 2. List registered remote headless agents in the SQLite Fleet Registry
curl -b /tmp/vp.cookie http://127.0.0.1:8443/api/v1/fleet/nodes

# 3. Proxy live system summary & files from the Singapore headless agent
curl -b /tmp/vp.cookie http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/system/summary
curl -b /tmp/vp.cookie http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/files

# 4. Verify SafeFs path-traversal protection (must return HTTP 400)
curl -i -b /tmp/vp.cookie "http://127.0.0.1:8443/api/v1/files/content?path=../../../etc/passwd"
```

---

## 6. Adding an Extra Target Node (Optional)

Simulate a 4th headless target VPS on the fly:

```bash
docker run -d --name vpanel-edge-us --hostname vps-us-west-04 \
  --network vpanel_vpanel-fleet \
  -e VPANEL_AGENT_ADDR=0.0.0.0:9443 \
  -e VPANEL_AGENT_TOKEN=sandbox-us-token-2026 \
  -e VPANEL_REGION="US West (Headless)" \
  -e VPANEL_FILES_ROOT=/srv/vpanel-sandbox \
  vpanel-agent-sandbox:local
```

Then register `http://vpanel-edge-us:9443` in `vpaneld` via `POST /api/v1/fleet/nodes` (or the **Add Server** modal in `/servers`).

---

## 7. Local Wildcard TLD (`*.test` → `127.0.0.1`) & Trusted HTTPS TLS 1.3

Want to access the sandbox and vPanel-provisioned Nginx websites via realistic domains (`https://panel.vpanel.test`, `https://portal.vpanel.test`, `https://tokobagus.test`) without manually editing `/etc/hosts`?

Use the included Linux developer helper script (`dnsmasq` + `systemd-resolved` split-DNS on dummy interface `vpanel0` so your host's primary internet DNS/DoT remains untouched):

```bash
# 1. Install persistent wildcard *.test -> 127.0.0.1 split-DNS
sudo ./scripts/setup-local-tld.sh install

# 2. Generate locally trusted wildcard TLS 1.3 certs via mkcert (*.test & *.vpanel.test)
./scripts/setup-local-tld.sh tls

# 3. Boot / reload Docker sandbox so HTTPS TLS 1.3 (port 443) activates
./scripts/demo-docker.sh up

# Check dnsmasq, vpanel0, TLS certs, and DNS resolution (no sudo required)
./scripts/setup-local-tld.sh status

# Cleanly remove split-DNS anytime
sudo ./scripts/setup-local-tld.sh uninstall
```

Once enabled, open directly with valid **HTTPS TLS 1.3** (no port numbers required):
- `https://panel.vpanel.test` — Admin Control Plane (WebSocket + PTY Terminal)
- `https://portal.vpanel.test` — Isolated Customer Hosting Portal
- `https://tokobagus.test` — Live Nginx virtual host with Auto-SSL + Force HTTPS 301 + HSTS + WAF

---

## 8. Docker Sandbox vs Production VPS Notes

- **Systemd PID 1**: Lightweight `debian:bookworm-slim` containers run `vpaneld`/`vpanel-agent` directly as PID 1 (< 1s boot, ~10 MB RAM), so `systemctl` is inactive inside the container. For full `systemd` unit testing, use a local Linux VM (**Incus / LXD / Multipass**).
- **TLS & Networking**: Always place a TLS 1.3 reverse proxy in front of `:8443`/`:2083` in production, and route `vpaneld ↔ vpanel-agent` traffic over **WireGuard / Tailscale / SSH Tunnel / mTLS**.
