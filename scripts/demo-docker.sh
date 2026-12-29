#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# vPanel Docker Demo Server Manager
# Membuat, memantau, menguji, mereset, dan menghapus lab demo 3-VPS lokal
# (1 Control Plane `vpaneld` + 2 Headless Target VPS `vpanel-agent` 0 KB UI).
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
COMPOSE_FILE="$ROOT_DIR/docker-compose.sandbox.yml"

ADMIN_URL="http://127.0.0.1:8443"
PORTAL_URL="http://127.0.0.1:2083"
ADMIN_USER="supardi"
ADMIN_PASS="vpanel-sandbox"

usage() {
  cat <<'EOF'
vPanel Docker Demo Server CLI

Penggunaan:
  ./scripts/demo-docker.sh <perintah>

Perintah:
  up       Build & jalankan 3-node demo VPS + auto-register 2 headless agent
  status   Tampilkan status container, healthcheck, dan konsumsi RAM/CPU
  logs     Tampilkan log container (opsional: logs vpanel-control|vpanel-edge-sg|vpanel-edge-eu)
  test     Jalankan skrip uji integrasi end-to-end 3-node (test-sandbox.sh)
  reset    Hapus & bangun ulang seluruh demo server dari awal (bersih)
  prune    Bersihkan Docker BuildKit cache, dangling images, target/ Rust & pnpm store
  down     Matikan & hapus semua container demo (0 sisa di host)
EOF
}

require_docker() {
  if ! command -v docker >/dev/null 2>&1; then
    echo "Error: Docker tidak ditemukan. Pasang Docker Engine terlebih dahulu." >&2
    exit 1
  fi
  if ! docker info >/dev/null 2>&1; then
    echo "Error: Docker daemon tidak berjalan. Jalankan service docker terlebih dahulu." >&2
    exit 1
  fi
}

wait_healthy() {
  echo ">>> Menunggu 3 node demo server siap..."
  for _ in $(seq 1 50); do
    if curl -sf "$ADMIN_URL/api/v1/health" >/dev/null \
       && curl -sf "$PORTAL_URL/api/v1/health" >/dev/null \
       && docker exec vpanel-edge-sg curl -sf http://127.0.0.1:9443/api/v1/health >/dev/null \
       && docker exec vpanel-edge-eu curl -sf http://127.0.0.1:9443/api/v1/health >/dev/null; then
      return 0
    fi
    sleep 0.5
  done
  echo "Error: Timeout menunggu container demo siap." >&2
  docker compose -f "$COMPOSE_FILE" ps
  exit 1
}

register_demo_agents() {
  local cookie_jar="/tmp/vpanel-demo-init-$$"

  curl -sf -c "$cookie_jar" -H "Content-Type: application/json" \
    -d "{\"username\":\"$ADMIN_USER\",\"password\":\"$ADMIN_PASS\"}" \
    "$ADMIN_URL/api/v1/auth/login" >/dev/null

  curl -sf -b "$cookie_jar" -X POST -H "Content-Type: application/json" \
    -d '{"id":"sg-edge","name":"Singapore Edge","endpoint":"http://vpanel-edge-sg:9443","bearerToken":"sandbox-sg-token-2026","region":"Singapore","connectionMode":"mtls-agent"}' \
    "$ADMIN_URL/api/v1/fleet/nodes" >/dev/null

  curl -sf -b "$cookie_jar" -X POST -H "Content-Type: application/json" \
    -d '{"id":"eu-db","name":"Frankfurt DB","endpoint":"http://vpanel-edge-eu:9443","bearerToken":"sandbox-eu-token-2026","region":"Frankfurt","connectionMode":"mtls-agent"}' \
    "$ADMIN_URL/api/v1/fleet/nodes" >/dev/null

  curl -sf -b "$cookie_jar" -X POST "$ADMIN_URL/api/v1/auth/logout" >/dev/null || true
  rm -f "$cookie_jar"
}

cmd_up() {
  require_docker
  echo ">>> Membangun & menyalakan 3-node vPanel Docker Demo Server..."
  docker compose -f "$COMPOSE_FILE" up -d --build
  # Prevent BuildKit cache & dangling images from bloating host disk across rebuilds
  docker image prune -f >/dev/null 2>&1 || true
  docker builder prune --reserved-space 4GB -f >/dev/null 2>&1 \
    || docker builder prune --keep-storage 4GB -f >/dev/null 2>&1 \
    || true
  wait_healthy
  echo ">>> Mendaftarkan 2 headless agent (sg-edge & eu-db) ke Control Plane..."
  register_demo_agents

  cat <<EOF

================================================================================
 vPanel 3-Node Docker Demo Server SIAP DIGUNAKAN!
================================================================================
 1. Admin Control Plane : $ADMIN_URL
    - Login Username    : $ADMIN_USER
    - Login Password    : $ADMIN_PASS
    - Sandbox Files     : /srv/vpanel-sandbox
    - Live Terminal PTY : $ADMIN_URL/terminal

 2. Customer Portal     : $PORTAL_URL
    - Terisolasi penuh dari API Admin (:8443)

 3. Headless Target VPS (0 KB WebUI, jaringan privat 'vpanel-fleet'):
    - vps-sg-edge-02    : http://vpanel-edge-sg:9443 (id: sg-edge)
    - vps-fra-db-03     : http://vpanel-edge-eu:9443 (id: eu-db)

 Perintah cepat:
   ./scripts/demo-docker.sh status   # Cek status & RAM container
   ./scripts/demo-docker.sh logs     # Lihat log real-time
   ./scripts/demo-docker.sh down     # Matikan & hapus semua container demo
================================================================================
EOF
}

cmd_status() {
  require_docker
  docker compose -f "$COMPOSE_FILE" ps
  echo
  docker stats --no-stream --format "table {{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}\t{{.NetIO}}" \
    vpanel-control vpanel-edge-sg vpanel-edge-eu 2>/dev/null || true
}

cmd_logs() {
  require_docker
  if [[ $# -gt 0 ]]; then
    docker compose -f "$COMPOSE_FILE" logs -f --tail=100 "$1"
  else
    docker compose -f "$COMPOSE_FILE" logs -f --tail=50
  fi
}

cmd_down() {
  require_docker
  echo ">>> Mematikan & menghapus seluruh container demo vPanel..."
  docker compose -f "$COMPOSE_FILE" down --remove-orphans
  echo ">>> Selesai. Tidak ada container demo tersisa."
}

cmd_reset() {
  require_docker
  echo ">>> Menghapus container & volume data sandbox (reset bersih)..."
  docker compose -f "$COMPOSE_FILE" down -v --remove-orphans
  cmd_up
}

cmd_prune() {
  require_docker
  echo ">>> Membersihkan Docker BuildKit cache, dangling images, target/ Rust & pnpm store..."
  docker image prune -f
  docker builder prune -af
  (cd "$ROOT_DIR" && cargo clean >/dev/null 2>&1 || true)
  pnpm store prune >/dev/null 2>&1 || true
  echo ">>> Sisa disk host saat ini:"
  df -h / | tail -n 1
}

cmd_test() {
  require_docker
  cd "$ROOT_DIR"
  bash "$ROOT_DIR/scripts/test-sandbox.sh"
}

ACTION="${1:-help}"
shift || true

case "$ACTION" in
  up) cmd_up ;;
  status) cmd_status ;;
  logs) cmd_logs "$@" ;;
  test) cmd_test ;;
  reset) cmd_reset ;;
  prune) cmd_prune ;;
  down) cmd_down ;;
  *) usage ;;
esac
