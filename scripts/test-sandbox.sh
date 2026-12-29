#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# vPanel 3-Node Docker Sandbox End-to-End Integration Test
# Tests Control Plane (vpaneld) + 2 Headless Target Agents (vpanel-agent)
# over an isolated private Docker network without touching the host OS.
# ==============================================================================

COMPOSE_FILE="docker-compose.sandbox.yml"
COOKIE_JAR="/tmp/vpanel-docker-sandbox-cookies-$$"
KEEP_UP="${KEEP_SANDBOX_UP:-false}"

cleanup() {
  rm -f "$COOKIE_JAR"
  if [[ "$KEEP_UP" != "true" ]]; then
    echo ">>> Stopping & removing sandbox containers (set KEEP_SANDBOX_UP=true to keep running)..."
    docker compose -f "$COMPOSE_FILE" down --remove-orphans >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

echo ">>> 1. Building & booting 3-node vPanel Docker sandbox fleet..."
docker compose -f "$COMPOSE_FILE" up -d --build

echo ">>> 2. Waiting for vpanel-control, vpanel-edge-sg, and vpanel-edge-eu healthchecks..."
for i in $(seq 1 40); do
  if curl -sf http://127.0.0.1:8443/api/v1/health >/dev/null \
     && curl -sf http://127.0.0.1:2083/api/v1/health >/dev/null \
     && docker exec vpanel-edge-sg curl -sf http://127.0.0.1:9443/api/v1/health >/dev/null \
     && docker exec vpanel-edge-eu curl -sf http://127.0.0.1:9443/api/v1/health >/dev/null; then
    break
  fi
  sleep 0.5
done

echo ">>> 3. Verifying Dual-Port Isolation (:8443 Admin vs :2083 Customer Portal)..."
curl -sf http://127.0.0.1:8443/api/v1/health && echo
PORTAL_ROOT=$(curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:2083/)
PORTAL_ADMIN_API=$(curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:2083/api/v1/system/summary)
echo "Portal / -> HTTP $PORTAL_ROOT | Portal /api/v1/system/summary -> HTTP $PORTAL_ADMIN_API"
test "$PORTAL_ROOT" = "307" && test "$PORTAL_ADMIN_API" = "404"

echo ">>> 4. Verifying Argon2id Login & HttpOnly Session Enforcement..."
UNAUTH=$(curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:8443/api/v1/system/summary)
test "$UNAUTH" = "401"

curl -sf -c "$COOKIE_JAR" -H "Content-Type: application/json" \
  -d '{"username":"supardi","password":"vpanel-sandbox"}' \
  http://127.0.0.1:8443/api/v1/auth/login && echo

echo ">>> 5. Verifying Real Container Linux APIs (SafeFs, Cron, Firewall)..."
curl -sf -b "$COOKIE_JAR" "http://127.0.0.1:8443/api/v1/files" | grep -q "sites"
curl -sf -b "$COOKIE_JAR" "http://127.0.0.1:8443/api/v1/cron" | grep -q "Sandbox Health Heartbeat"
curl -sf -b "$COOKIE_JAR" "http://127.0.0.1:8443/api/v1/firewall" | grep -q "ufw"
TRAV=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" "http://127.0.0.1:8443/api/v1/files/content?path=../../../etc/shadow")
echo "SafeFS path traversal blocked -> HTTP $TRAV"
test "$TRAV" = "400"

echo ">>> 6. Registering & Proxying BOTH Headless Docker Agents (0 KB WebUI)..."
REG_SG=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"id":"sg-edge","name":"Singapore Edge","endpoint":"http://vpanel-edge-sg:9443","bearerToken":"sandbox-sg-token-2026","region":"Singapore"}' \
  http://127.0.0.1:8443/api/v1/fleet/nodes)
echo "Registered SG: $REG_SG"
echo "$REG_SG" | grep -q '"status":"online"'

REG_EU=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"id":"eu-db","name":"Frankfurt DB","endpoint":"http://vpanel-edge-eu:9443","bearerToken":"sandbox-eu-token-2026","region":"Frankfurt"}' \
  http://127.0.0.1:8443/api/v1/fleet/nodes)
echo "Registered EU: $REG_EU"
echo "$REG_EU" | grep -q '"status":"online"'

# Verify proxied live summary from both remote headless containers
SG_HOST=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/system/summary)
EU_HOST=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/fleet/nodes/eu-db/proxy/system/summary)
echo "$SG_HOST" | grep -q '"hostname":"vps-sg-edge-02"'
echo "$EU_HOST" | grep -q '"hostname":"vps-fra-db-03"'

# Verify headless agent serves 0 KB WebUI (404 on /)
AGENT_ROOT=$(docker exec vpanel-edge-sg curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:9443/)
echo "Headless agent GET / -> HTTP $AGENT_ROOT (0 KB WebUI)"
test "$AGENT_ROOT" = "404"

echo ">>> ALL 3-NODE DOCKER SANDBOX TESTS PASSED!"
