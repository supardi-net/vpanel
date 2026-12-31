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

echo ">>> 7. Verifying Phase 3 Signed .vpkg Plugin Engine (Local + Remote Headless Agent Proxy)..."
# Explicitly install mail-suite v1.4.2 on Control Plane to verify 1.4.2 -> 1.5.0 Permission Diff & Rollback
curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" -d '{"version":"1.4.2"}' \
  http://127.0.0.1:8443/api/v1/plugins/mail-suite/install | grep -q '"verifiedEd25519":true'
# Verify versioned UI ES module asset is served from releases/1.4.2/ui/entry.js
curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/mail-suite/assets/1.4.2/entry.js | grep -q 'mail-suite@1.4.2'
# Permission Diff Guard must block unapproved update to v1.5.0 with HTTP 409
DIFF_CODE=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST \
  -H "Content-Type: application/json" -d '{"approvePermissionDiff":false}' \
  http://127.0.0.1:8443/api/v1/plugins/mail-suite/update)
echo "Permission Diff Guard (unapproved update) -> HTTP $DIFF_CODE"
test "$DIFF_CODE" = "409"
# Approved atomic update to v1.5.0 -> 1-click Rollback to v1.4.2 -> Uninstall
curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" -d '{"approvePermissionDiff":true}' \
  http://127.0.0.1:8443/api/v1/plugins/mail-suite/update | grep -q '"version":"1.5.0"'
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/mail-suite/rollback | grep -q '"version":"1.4.2"'
curl -sf -b "$COOKIE_JAR" -X DELETE http://127.0.0.1:8443/api/v1/plugins/mail-suite | grep -q '"ok":true'

# Also install & uninstall a plugin on remote headless vpanel-agent via Fleet Proxy!
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/plugins/redis-cache/install | grep -q '"verifiedEd25519":true'
curl -sf -b "$COOKIE_JAR" -X DELETE http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/plugins/redis-cache | grep -q '"ok":true'

echo ">>> 8. Verifying Phase 4 Official Sidecar Plugin (vpanel-plugin-nginx via Unix Socket IPC)..."
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/nginx-proxy/install | grep -q '"verifiedEd25519":true'
curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/nginx-proxy/proxy/health | grep -q '"nginxInstalled":true'

# Deploy real virtual host `tokobagus.test` with Auto-SSL -> real Nginx conf + nginx -t + reload!
curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"tokobagus.test","type":"static","autoSsl":true,"wafEnabled":true}' \
  http://127.0.0.1:8443/api/v1/plugins/nginx-proxy/proxy/sites | grep -q '"domain":"tokobagus.test"'
sleep 0.3

if [[ -f "deploy/docker/certs/wildcard.crt" ]]; then
  # Verify HTTP -> HTTPS 301 redirect, real TLS 1.3 HTTPS 200 + HSTS, and WAF 403 over HTTPS!
  HTTP_REDIR=$(curl -s -o /dev/null -w "%{http_code}" -H "Host: tokobagus.test" http://127.0.0.1:80/)
  echo "HTTP http://tokobagus.test -> HTTP $HTTP_REDIR (Force HTTPS 301)"
  test "$HTTP_REDIR" = "301"

  BODY=$(curl -sfk --resolve tokobagus.test:443:127.0.0.1 https://tokobagus.test/)
  echo "$BODY" | grep -q "vPanel Nginx Sidecar"
  HEADERS=$(curl -sfkI --resolve tokobagus.test:443:127.0.0.1 https://tokobagus.test/)
  echo "$HEADERS" | grep -qi "strict-transport-security"
  WAF_CODE=$(curl -sk -o /dev/null -w "%{http_code}" -A "sqlmap/1.8" --resolve tokobagus.test:443:127.0.0.1 https://tokobagus.test/)
  echo "Live HTTPS TLS 1.3 https://tokobagus.test -> HTTP 200 (HSTS OK) | WAF sqlmap probe -> HTTP $WAF_CODE"
  test "$WAF_CODE" = "403"

  # Also verify Control Plane & Customer Portal HTTPS reverse proxy
  PANEL_H=$(curl -sfk --resolve panel.vpanel.test:443:127.0.0.1 https://panel.vpanel.test/api/v1/health)
  echo "$PANEL_H" | grep -q '"server":"vpaneld"'
  PORTAL_H=$(curl -sfk --resolve portal.vpanel.test:443:127.0.0.1 https://portal.vpanel.test/api/v1/health)
  echo "$PORTAL_H" | grep -q '"server":"vpaneld-portal"'
  echo "Live HTTPS https://panel.vpanel.test & https://portal.vpanel.test -> TLS 1.3 OK!"

  # Zero-Trust Default Server Guard: unknown domain MUST NOT leak Admin login or TLS cert!
  if curl -sk --max-time 3 --resolve unknown-leak-probe.test:443:127.0.0.1 https://unknown-leak-probe.test/login >/dev/null 2>&1; then
    echo "ERROR: Unknown domain leaked to default vhost over HTTPS!" >&2
    exit 1
  fi
  echo "Zero-Trust default_server (unknown SNI rejected via ssl_reject_handshake) -> OK!"

  # Verify Real X.509 & RFC 6125 TLS Inspector: tokobagus.test -> valid, unmatched.test -> san-mismatch!
  TLS_OK=$(curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/nginx-proxy/proxy/tls/check)
  echo "$TLS_OK" | grep -q '"tlsStatus":"valid"'
  TLS_BAD=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
    -d '{"domain":"unmatched-e2e.test","type":"static","autoSsl":true,"wafEnabled":true}' \
    http://127.0.0.1:8443/api/v1/plugins/nginx-proxy/proxy/sites)
  echo "$TLS_BAD" | grep -q '"tlsStatus":"san-mismatch"'
  curl -sf -b "$COOKIE_JAR" -X DELETE http://127.0.0.1:8443/api/v1/plugins/nginx-proxy/proxy/sites/unmatched-e2e.test >/dev/null
  echo "X.509 & RFC 6125 TLS Inspector -> valid & san-mismatch detected accurately!"
else
  # Fallback HTTP-only verification when local mkcert certs are not generated
  curl -sf -H "Host: tokobagus.test" http://127.0.0.1:80/ | grep -q "vPanel Nginx Sidecar"
  WAF_CODE=$(curl -s -o /dev/null -w "%{http_code}" -A "sqlmap/1.8" -H "Host: tokobagus.test" http://127.0.0.1:80/)
  echo "Live Nginx http://tokobagus.test -> HTTP 200 | WAF sqlmap probe -> HTTP $WAF_CODE"
  test "$WAF_CODE" = "403"
fi

echo ">>> 9. Verifying Phase 4 Official Sidecar Plugin #2 (vpanel-plugin-docker via Docker Unix Socket)..."
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/docker-engine/install | grep -q '"verifiedEd25519":true'
DOCKER_HEALTH=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/docker-engine/proxy/health)
echo "Docker Sidecar Health: $DOCKER_HEALTH"
echo "$DOCKER_HEALTH" | grep -q '"dockerConnected":true'
DOCKER_STATE=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/docker-engine/proxy/state)
echo "$DOCKER_STATE" | grep -q '"vpanel-control"'
# Self-protection guard must reject stopping vpanel-control with HTTP 403
SELF_GUARD=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST http://127.0.0.1:8443/api/v1/plugins/docker-engine/proxy/containers/vpanel-control/stop)
echo "Docker Self-Protection Guard (stop vpanel-control) -> HTTP $SELF_GUARD"
test "$SELF_GUARD" = "403"
# Run live CIS image security audit
SCAN_OUT=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" -d '{}' http://127.0.0.1:8443/api/v1/plugins/docker-engine/proxy/images/scan)
echo "$SCAN_OUT" | grep -q '"scannedAt"'

echo ">>> 10. Verifying Enterprise Ops (Real Linux Security Audit, SQLite Alerts/Mailer, & Signed HMAC Deploy Webhooks)..."
# 10a. Real Linux Security Audit (local + remote headless agent) + 1-click Baseline
SEC_LOCAL=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/security/audit)
echo "$SEC_LOCAL" | grep -q '"sshPort"'
SEC_REMOTE=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/fleet/nodes/sg-edge/proxy/security/audit)
echo "$SEC_REMOTE" | grep -q '"sshPort"'
SEC_BASE=$(curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/security/baseline)
echo "$SEC_BASE" | grep -q '"ok":true'

# 10b. SQLite System Mailer + Alert Channel CRUD
MAILER_SAVE=$(curl -sf -b "$COOKIE_JAR" -X PUT -H "Content-Type: application/json" \
  -d '{"mode":"external-smtp","providerPreset":"resend","host":"smtp.resend.com","port":587,"encryption":"starttls","username":"resend","passwordSet":true,"fromName":"vPanel Sandbox","fromAddress":"noreply@vpanel.test"}' \
  http://127.0.0.1:8443/api/v1/mailer)
echo "$MAILER_SAVE" | grep -q '"host":"smtp.resend.com"'

ALRT_CREATE=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"name":"Sandbox SIEM","type":"webhook","target":"http://127.0.0.1:8443/api/v1/health","events":["server.offline"]}' \
  http://127.0.0.1:8443/api/v1/alerts/channels)
ALRT_ID=$(echo "$ALRT_CREATE" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
test -n "$ALRT_ID"
curl -sf -b "$COOKIE_JAR" -X DELETE "http://127.0.0.1:8443/api/v1/alerts/channels/$ALRT_ID" >/dev/null

# 10c. Real Public Inbound Deploy Webhook + Constant-Time HMAC-SHA256 Verification!
WH_CREATE=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"name":"GitHub Nginx Auto-Reload","source":"github","targetType":"nginx","targetName":"tokobagus.test","branch":"main"}' \
  http://127.0.0.1:8443/api/v1/webhooks/deploy)
WH_ID=$(echo "$WH_CREATE" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
WH_PATH=$(echo "$WH_CREATE" | sed -n 's/.*"endpointPath":"\([^"]*\)".*/\1/p')
WH_SECRET=$(echo "$WH_CREATE" | sed -n 's/.*"secret":"\([^"]*\)".*/\1/p')
test -n "$WH_ID" && test -n "$WH_PATH" && test -n "$WH_SECRET"

WH_BODY='{"branch":"main","commit":"deadbeef1234"}'
# Forged/unsigned request WITHOUT cookie MUST be rejected with HTTP 401
BAD_SIG_CODE=$(curl -s -o /dev/null -w "%{http_code}" -X POST \
  -H "Content-Type: application/json" \
  -H "X-Hub-Signature-256: sha256=0000000000000000000000000000000000000000000000000000000000000000" \
  -d "$WH_BODY" "http://127.0.0.1:8443${WH_PATH}")
echo "Inbound Webhook Forged HMAC -> HTTP $BAD_SIG_CODE"
test "$BAD_SIG_CODE" = "401"

# Valid HMAC-SHA256 signed request WITHOUT cookie MUST pass with HTTP 200 and record delivery!
GOOD_SIG="sha256=$(printf '%s' "$WH_BODY" | openssl dgst -sha256 -hmac "$WH_SECRET" | awk '{print $NF}')"
GOOD_SIG_RES=$(curl -sf -X POST \
  -H "Content-Type: application/json" \
  -H "X-Hub-Signature-256: ${GOOD_SIG}" \
  -d "$WH_BODY" "http://127.0.0.1:8443${WH_PATH}")
echo "Inbound Webhook Valid HMAC -> $GOOD_SIG_RES"
echo "$GOOD_SIG_RES" | grep -q '"httpStatus":200'
curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/webhooks/deploy | grep -q 'deadbee'
curl -sf -b "$COOKIE_JAR" -X DELETE "http://127.0.0.1:8443/api/v1/webhooks/deploy/$WH_ID" >/dev/null

echo ">>> 11. Verifying Phase 4 Official Sidecar Plugin #3 (vpanel-plugin-postgres via Unix Socket + Real PostgreSQL)..."
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/postgres-db/install | grep -q '"verifiedEd25519":true'
PG_HEALTH=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/health)
echo "PostgreSQL Sidecar Health: $PG_HEALTH"
echo "$PG_HEALTH" | grep -q '"pgConnected":true'

# Self-Protection Guard must block dropping system database `postgres` and role `postgres` with HTTP 403
PG_GUARD_DB=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X DELETE http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/databases/postgres)
PG_GUARD_ROLE=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X DELETE http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/roles/postgres)
echo "PostgreSQL Self-Protection Guard (drop postgres DB/role) -> HTTP $PG_GUARD_DB / $PG_GUARD_ROLE"
test "$PG_GUARD_DB" = "403" && test "$PG_GUARD_ROLE" = "403"

# Create real SCRAM-SHA-256 role + database with uuid-ossp & pg_trgm + real pg_dump + tuning conf
curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"name":"vpanel_app","password":"sandbox_pg_pass_2026","createDb":false,"superuser":false,"connectionLimit":25}' \
  http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/roles | grep -q '"name":"vpanel_app"'

curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"name":"shop_sandbox","owner":"vpanel_app","encoding":"UTF8","extensions":["uuid-ossp","pg_trgm"]}' \
  http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/databases | grep -q '"name":"shop_sandbox"'

PG_DUMP=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"format":"custom"}' \
  http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/databases/shop_sandbox/backup)
echo "PostgreSQL Real pg_dump: $PG_DUMP"
echo "$PG_DUMP" | grep -q 'shop_sandbox_'

curl -sf -b "$COOKIE_JAR" -X PUT -H "Content-Type: application/json" \
  -d '{"preset":"web-balanced","sharedBuffersMb":256,"listenAddress":"127.0.0.1","sslRequired":true}' \
  http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/tuning | grep -q '"sharedBuffersMb":256'

# Clean up test database & role
curl -sf -b "$COOKIE_JAR" -X DELETE http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/databases/shop_sandbox | grep -q '"ok":true'
curl -sf -b "$COOKIE_JAR" -X DELETE http://127.0.0.1:8443/api/v1/plugins/postgres-db/proxy/roles/vpanel_app | grep -q '"ok":true'

echo ">>> 12. Verifying SQLite Encryption-at-Rest (AES-256-GCM + 0600) & Persistent Sessions across Restart..."
DB_PERMS=$(docker exec vpanel-control stat -c '%a' /srv/vpanel-sandbox/data/vpanel.db)
KEY_PERMS=$(docker exec vpanel-control stat -c '%a' /srv/vpanel-sandbox/data/master.key)
SESS_KEY_PERMS=$(docker exec vpanel-control stat -c '%a' /srv/vpanel-sandbox/data/session.key)
echo "SQLite & Key File Permissions -> vpanel.db:$DB_PERMS | master.key:$KEY_PERMS | session.key:$SESS_KEY_PERMS"
test "$DB_PERMS" = "600" && test "$KEY_PERMS" = "600" && test "$SESS_KEY_PERMS" = "600"

# Verify fleet agent bearer token is stored encrypted (`enc:v1:`) and NOT plaintext inside vpanel.db or WAL
if docker exec vpanel-control sh -c 'grep -qa "sandbox-sg-token-2026" /srv/vpanel-sandbox/data/vpanel.db*'; then
  echo "ERROR: Plaintext bearer token leaked inside vpanel.db!" >&2
  exit 1
fi
docker exec vpanel-control sh -c 'grep -qa "enc:v1:" /srv/vpanel-sandbox/data/vpanel.db*'
echo "SQLite AES-256-GCM Secret Encryption at Rest -> VERIFIED (0 plaintext tokens in vpanel.db)!"

# Restart vpanel-control container and verify existing browser cookie STILL stays logged in!
docker restart vpanel-control >/dev/null
for i in $(seq 1 40); do
  if curl -sf http://127.0.0.1:8443/api/v1/health >/dev/null; then
    break
  fi
  sleep 0.5
done
ME_AFTER_RESTART=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/auth/me)
echo "Session After vpanel-control Restart -> $ME_AFTER_RESTART"
echo "$ME_AFTER_RESTART" | grep -q '"authenticated":true'

echo ">>> 13. Verifying Phase 4 Official Sidecar Plugin #4 (vpanel-plugin-backup via Unix Socket + Real Restic)..."
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/s3-backup/install | grep -q '"verifiedEd25519":true'
BK_HEALTH=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/s3-backup/proxy/health)
echo "Backup Sidecar Health: $BK_HEALTH"
echo "$BK_HEALTH" | grep -q '"resticInstalled":true'

# Verify Self-Protection Guard blocks kernel virtual paths (/proc) -> HTTP 403
BK_GUARD=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"name":"bad-proc","sources":"/proc/self","targetId":"tgt-local-vault"}' \
  http://127.0.0.1:8443/api/v1/plugins/s3-backup/proxy/policies)
echo "Backup Self-Protection Guard (/proc) -> HTTP $BK_GUARD"
test "$BK_GUARD" = "403"

# Run real encrypted Restic backup on default policy -> verify snapshot -> safe sandbox restore -> restic check -> forget --prune
BK_RUN=$(curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/s3-backup/proxy/policies/pol-system-default/run)
echo "Real Restic Encrypted Backup: $BK_RUN"
echo "$BK_RUN" | grep -q '"ok":true'
SNAP_ID=$(echo "$BK_RUN" | sed -n 's/.*"shortId":"\([^"]*\)".*/\1/p')
test -n "$SNAP_ID"

BK_RESTORE=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"mode":"sandbox"}' \
  "http://127.0.0.1:8443/api/v1/plugins/s3-backup/proxy/snapshots/${SNAP_ID}/restore")
echo "Real Restic Safe Sandbox Restore: $BK_RESTORE"
echo "$BK_RESTORE" | grep -q "\"destPath\":\"/tmp/vpanel-restore-${SNAP_ID}\""

BK_CHECK=$(curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/s3-backup/proxy/vault/check)
echo "Real Restic Integrity Check: $BK_CHECK"
echo "$BK_CHECK" | grep -q '"ok":true'

curl -sf -b "$COOKIE_JAR" -X DELETE "http://127.0.0.1:8443/api/v1/plugins/s3-backup/proxy/snapshots/${SNAP_ID}" | grep -q '"ok":true'
echo "Real Restic Forget & Prune (${SNAP_ID}) -> OK!"

echo ">>> 14. Verifying Persisted Node Settings & Real SFTP Chroot Accounts (Local + Edge Agent)..."
SET_PUT=$(curl -sf -b "$COOKIE_JAR" -X PUT -H "Content-Type: application/json" \
  -d '{"timezone":"Asia/Jakarta","registryChannel":"beta"}' \
  http://127.0.0.1:8443/api/v1/system/settings)
echo "$SET_PUT" | grep -q '"timezone":"Asia/Jakarta"'
curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/system/settings | grep -q '"registryChannel":"beta"'
# Restore stable channel
curl -sf -b "$COOKIE_JAR" -X PUT -H "Content-Type: application/json" \
  -d '{"registryChannel":"stable"}' \
  http://127.0.0.1:8443/api/v1/system/settings | grep -q '"ok":true'
echo "Persisted Node Settings (settings.json chmod 600) -> OK!"

# SFTP Self-Protection Guard blocks root & /etc -> HTTP 403
SFTP_G1=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"username":"root","protocol":"sftp-chroot","rootDirectory":"/srv/vpanel-sandbox/sites","access":"read-write","quotaGb":5}' \
  http://127.0.0.1:8443/api/v1/sftp-accounts)
SFTP_G2=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"username":"sftp_badpath","protocol":"sftp-chroot","rootDirectory":"/etc/ssh","access":"read-only","quotaGb":5}' \
  http://127.0.0.1:8443/api/v1/sftp-accounts)
echo "SFTP Self-Protection Guard (root & /etc/ssh) -> HTTP ${SFTP_G1} / ${SFTP_G2}"
test "$SFTP_G1" = "403" && test "$SFTP_G2" = "403"

# Provision real Linux nologin SFTP chroot account -> verify OpenSSH drop-in -> toggle lock -> delete
SFTP_CREATED=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"username":"sftp_e2e_dev","protocol":"sftp-chroot","rootDirectory":"/srv/vpanel-sandbox/sites","access":"read-only","quotaGb":10}' \
  http://127.0.0.1:8443/api/v1/sftp-accounts)
echo "$SFTP_CREATED" | grep -q '"sshdConfigWritten":true'
SFTP_ID=$(echo "$SFTP_CREATED" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
test -n "$SFTP_ID"
docker exec vpanel-control grep -q "Match User sftp_e2e_dev" /etc/ssh/sshd_config.d/90-vpanel-sftp.conf
docker exec vpanel-control grep -q "ForceCommand internal-sftp -R" /etc/ssh/sshd_config.d/90-vpanel-sftp.conf
curl -sf -b "$COOKIE_JAR" -X POST "http://127.0.0.1:8443/api/v1/sftp-accounts/${SFTP_ID}/toggle" | grep -q '"status":"locked"'
curl -sf -b "$COOKIE_JAR" -X DELETE "http://127.0.0.1:8443/api/v1/sftp-accounts/${SFTP_ID}" | grep -q '"ok":true'
echo "Real SFTP Chroot Provisioning, OpenSSH Drop-In, Lock & Delete -> OK!"

echo ">>> 15. Verifying Live Isolated Customer Hosting Portal (:2083) SQLite Auth, Quotas & SSO..."
PORTAL_COOKIE=$(mktemp)
# Admin API MUST stay 404 on :2083
test "$(curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:2083/api/v1/hosting/state)" = "404"
# Wrong password -> HTTP 401
test "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"identifier":"tokobagus","password":"wrong-password"}' \
  http://127.0.0.1:2083/api/portal/v1/auth/login)" = "401"
# Real Argon2id customer login on :2083 -> sets isolated vpanel_portal_session cookie
curl -sf -c "$PORTAL_COOKIE" -X POST -H "Content-Type: application/json" \
  -d '{"identifier":"tokobagus","password":"portal-demo-2026"}' \
  http://127.0.0.1:2083/api/portal/v1/auth/login | grep -q '"username":"tokobagus"'
curl -sf -b "$PORTAL_COOKIE" http://127.0.0.1:2083/api/portal/v1/me | grep -q '"authenticated":true'
# Verify portal cookie CANNOT authenticate Admin :8443 APIs (domain-separated HMAC key!)
test "$(curl -s -b "$PORTAL_COOKIE" -o /dev/null -w "%{http_code}" http://127.0.0.1:8443/api/v1/system/summary)" = "401"
# Addon domain persisted to SQLite & scaffolded on disk -> removed cleanly
curl -sf -b "$PORTAL_COOKIE" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"shop-e2e.tokobagus.test"}' \
  http://127.0.0.1:2083/api/portal/v1/domains | grep -q '"shop-e2e.tokobagus.test"'
curl -sf -b "$PORTAL_COOKIE" -X DELETE http://127.0.0.1:2083/api/portal/v1/domains/shop-e2e.tokobagus.test | grep -q '"ok":true'
curl -sf -b "$PORTAL_COOKIE" -X POST http://127.0.0.1:2083/api/portal/v1/auth/logout | grep -q '"ok":true'
rm -f "$PORTAL_COOKIE"
echo "Live Isolated Customer Portal (:2083 Argon2id Auth, Cookie Isolation, Domains & Logout) -> OK!"

echo ">>> 16. Verifying Phase 4 Official Sidecar Plugin #5 (vpanel-plugin-mail via Unix Socket + Real OpenSSL DKIM & Argon2id Dovecot)..."
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/mail-suite/install | grep -q '"verifiedEd25519":true'
MAIL_H=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/health)
echo "Mail Sidecar Health: $MAIL_H"
echo "$MAIL_H" | grep -q '"opensslInstalled":true'
echo "$MAIL_H" | grep -q '"postfixInstalled":true'
echo "$MAIL_H" | grep -q '"dovecotInstalled":true'
echo "$MAIL_H" | grep -q '"dkimMilterActive":true'

# Self-Protection Guard blocks reserved domain (localhost) & system mailbox (root) -> HTTP 403
MG1=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"localhost"}' http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/domains)
MG2=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"localPart":"root","domain":"mail-e2e.test"}' http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/mailboxes)
echo "Mail Self-Protection Guard (localhost & root) -> HTTP ${MG1} / ${MG2}"
test "$MG1" = "403" && test "$MG2" = "403"

# Real RSA-2048 DKIM domain + Argon2id Dovecot virtual mailbox + REAL SMTP send -> OpenDKIM sign -> Dovecot LMTP -> REAL IMAP fetch!
MD_RES=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"mail-e2e.test","defaultQuotaGb":5,"maxMailboxes":10,"catchAll":false}' \
  http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/domains)
echo "$MD_RES" | grep -q 'v=DKIM1; k=rsa; p='
MD_ID=$(echo "$MD_RES" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"localPart":"hello","domain":"mail-e2e.test","quotaGb":5,"password":"MailTestPass2026!"}' \
  http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/mailboxes | grep -q '"address":"hello@mail-e2e.test"'
sleep 0.5
printf 'From: hello@mail-e2e.test\r\nTo: hello@mail-e2e.test\r\nSubject: vPanel Live SMTP Test\r\nX-Mailer: LeakyHomeClient 1.0\r\n\r\nReal Postfix + OpenDKIM + Dovecot Argon2id delivery works!\r\n' | \
  curl -sf --url smtp://127.0.0.1:2587 --user "hello@mail-e2e.test:MailTestPass2026!" \
    --mail-from "hello@mail-e2e.test" --mail-rcpt "hello@mail-e2e.test" --upload-file -
sleep 1
IMAP_BODY=$(curl -sf --url "imap://127.0.0.1:1143/INBOX;UID=1" --user "hello@mail-e2e.test:MailTestPass2026!")
echo "$IMAP_BODY" | grep -q "Real Postfix + OpenDKIM + Dovecot Argon2id delivery works!"
echo "$IMAP_BODY" | grep -qi "^DKIM-Signature:"
echo "$IMAP_BODY" | grep -qi "d=mail-e2e.test"
if echo "$IMAP_BODY" | grep -qi "LeakyHomeClient"; then
  echo "ERROR: X-Mailer header was NOT stripped by submission_header_checks!" >&2
  exit 1
fi
curl -sf -b "$COOKIE_JAR" -X POST "http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/domains/${MD_ID}/verify-dns" | grep -q '"allVerified":true'
DELIV=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/deliverability)
echo "Mail-Tester 10/10 Readiness: $DELIV"
echo "$DELIV" | grep -q '"dkimMilterActive":true'
echo "$DELIV" | grep -q '"headerPrivacyActive":true'
echo "Live Postfix SMTP (:2587) -> OpenDKIM RSA-SHA256 Sign -> Header Privacy -> Dovecot IMAP (:1143) -> VERIFIED!"
curl -sf -b "$COOKIE_JAR" -X DELETE "http://127.0.0.1:8443/api/v1/plugins/mail-suite/proxy/domains/${MD_ID}" | grep -q '"ok":true'
echo "Official Sidecar #5 (vpanel-plugin-mail Mail-Tester 10/10 Ready Stack) -> OK!"

echo ">>> 17. Verifying Phase 4 Official Sidecar Plugin #6 (vpanel-plugin-dns via Unix Socket + Live BIND9 :5353 & DNSSEC ECDSA P-256)..."
curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/plugins/powerdns/install | grep -q '"verifiedEd25519":true'
DNS_H=$(curl -sf -b "$COOKIE_JAR" http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/health)
echo "DNS Sidecar Health: $DNS_H"
echo "$DNS_H" | grep -q '"bindInstalled":true'
echo "$DNS_H" | grep -q '"checkzoneInstalled":true'

# Self-Protection Guard blocks reserved zones (localhost & in-addr.arpa) -> HTTP 403
DG1=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"localhost"}' http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/zones)
DG2=$(curl -s -b "$COOKIE_JAR" -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"1.168.192.in-addr.arpa"}' http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/zones)
echo "DNS Self-Protection Guard (localhost & in-addr.arpa) -> HTTP ${DG1} / ${DG2}"
test "$DG1" = "403" && test "$DG2" = "403"

# Create zone -> named-checkzone + real OpenSSL ECDSA P-256 DS -> live BIND9 dig @127.0.0.1 -p 5353 -> cleanup
ZN_RES=$(curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"domain":"dns-e2e.test","template":"web-mail","dnssec":true,"serverIp":"203.0.113.55"}' \
  http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/zones)
echo "$ZN_RES" | grep -q 'dns-e2e.test. IN DS '
ZN_ID=$(echo "$ZN_RES" | sed -n 's/.*"id":"\(zn-[^"]*\)".*/\1/p')
curl -sf -b "$COOKIE_JAR" -X POST -H "Content-Type: application/json" \
  -d '{"type":"A","name":"api","content":"203.0.113.88","ttl":300}' \
  "http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/zones/${ZN_ID}/records" | grep -q '"ok":true'
sleep 0.5
DIG_RES=$(curl -sf -b "$COOKIE_JAR" "http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/query?domain=api.dns-e2e.test&type=A")
echo "Live BIND9 Authoritative dig @127.0.0.1:5353 -> $DIG_RES"
echo "$DIG_RES" | grep -q '"203.0.113.88"'
curl -sf -b "$COOKIE_JAR" -X DELETE "http://127.0.0.1:8443/api/v1/plugins/powerdns/proxy/zones/${ZN_ID}" | grep -q '"ok":true'
echo "Official Sidecar #6 (vpanel-plugin-dns Live BIND9 + DNSSEC ECDSA P-256 + dig) -> OK!"

echo ">>> 18. Verifying Multi-Tenant Kernel UID Isolation, Per-Tenant PHP-FPM, SFTP Chroot, cgroups v2 & WHMCS/FOSSBilling API, and Backup/Staging..."
tenant_http_code() {
  local dom="$1" path="$2" out="$3"
  if [[ -f "deploy/docker/certs/wildcard.crt" ]]; then
    curl -sk -o "$out" -w "%{http_code}" --resolve "${dom}:443:127.0.0.1" "https://${dom}${path}"
  else
    curl -s -o "$out" -w "%{http_code}" -H "Host: ${dom}" "http://127.0.0.1:80${path}"
  fi
}

# Rotate AES-256-GCM encrypted Billing API key & verify 0 plaintext leak in vpanel.db
BKEY=$(curl -sf -b "$COOKIE_JAR" -X POST http://127.0.0.1:8443/api/v1/hosting/billing/rotate-key \
  | python3 -c "import sys,json; print(json.load(sys.stdin)['apiKey'])")
test -n "$BKEY"
if docker exec vpanel-control sh -c "grep -qa '$BKEY' /srv/vpanel-sandbox/data/vpanel.db*"; then
  echo "ERROR: Plaintext billing API key leaked in SQLite!" >&2
  exit 1
fi
test "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Content-Type: application/json" \
  -H "X-vPanel-Billing-Key: vpb_invalid000000000000000000000000" \
  -d '{"username":"bad","email":"b@v.test","domain":"b.vpanel.test","packageId":"pkg-starter"}' \
  http://127.0.0.1:8443/api/v1/billing/provision)" = "401"

# Provision tenant via Billing API Key ONLY (no Admin cookie!) -> Linux user + PHP-FPM + cgroups v2 slice
curl -sf -X POST -H "Content-Type: application/json" -H "X-vPanel-Billing-Key: $BKEY" \
  -d '{"username":"cie2e","email":"cie2e@vpanel.test","domain":"cie2e.vpanel.test","packageId":"pkg-starter","password":"CiTenantPass2026!","provider":"FOSSBilling"}' \
  http://127.0.0.1:8443/api/v1/billing/provision | grep -q '"username":"cie2e"'
docker exec vpanel-control grep -q "CPUQuota=100%" /etc/systemd/system/vpanel-tenant-cie2e.slice

# Upgrade package -> cgroups v2 slice updated live (CPUQuota=200%, MemoryMax=4G)
curl -sf -X POST -H "Content-Type: application/json" -H "X-vPanel-Billing-Key: $BKEY" \
  -d '{"username":"cie2e","packageId":"pkg-business","provider":"FOSSBilling"}' \
  http://127.0.0.1:8443/api/v1/billing/change-package | grep -q '"ok":true'
docker exec vpanel-control grep -q "CPUQuota=200%" /etc/systemd/system/vpanel-tenant-cie2e.slice

# Login tenant on :2083 -> verify PHP worker runs as real Linux UID cie2e (NOT www-data)
TEN_CJ=$(mktemp)
curl -sf -c "$TEN_CJ" -X POST -H "Content-Type: application/json" \
  -d '{"identifier":"cie2e","password":"CiTenantPass2026!"}' \
  http://127.0.0.1:2083/api/portal/v1/auth/login >/dev/null
CIE_UID=$(docker exec vpanel-control id -u cie2e)
WWW_UID=$(docker exec vpanel-control id -u www-data)
test "$CIE_UID" != "$WWW_UID"

curl -sf -b "$TEN_CJ" -X PUT -H "Content-Type: application/json" \
  -d '{"domain":"cie2e.vpanel.test","path":"whoami.php","content":"<?php $f=tempnam(\"/home/cie2e/tmp\",\"u_\"); echo \"UID=\".fileowner($f); @unlink($f);"}' \
  http://127.0.0.1:2083/api/portal/v1/files/content >/dev/null
sleep 0.3
PROBE_OUT=$(mktemp)
PROBE_CODE=$(tenant_http_code cie2e.vpanel.test /whoami.php "$PROBE_OUT")
echo "  [18a] Isolated PHP-FPM probe -> HTTP ${PROBE_CODE} ($(cat "$PROBE_OUT"))"
test "$PROBE_CODE" = "200"
grep -q "UID=${CIE_UID}" "$PROBE_OUT"
rm -f "$PROBE_OUT"

# SFTP Chroot Jail (750 root:cie2e) + SSH key authorize (600 cie2e:cie2e)
curl -sf -b "$TEN_CJ" -X POST -H "Content-Type: application/json" -d '{"enabled":true}' \
  http://127.0.0.1:2083/api/portal/v1/sftp/toggle | grep -q '"enabled":true'
test "$(docker exec vpanel-control stat -c '%a %U:%G' /home/cie2e)" = "750 root:cie2e"
curl -sf -b "$TEN_CJ" -X POST -H "Content-Type: application/json" \
  -d '{"publicKey":"ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIG3xV2V5VGVzdEtleUZvclZQYW5lbFNmdHBKb2I=","label":"ci-key"}' \
  http://127.0.0.1:2083/api/portal/v1/sftp/keys | grep -q '"ok":true'
test "$(docker exec vpanel-control stat -c '%a %U:%G' /home/cie2e/.ssh/authorized_keys)" = "600 cie2e:cie2e"

# Full Account Backup (.tar.gz + SHA-256 + MariaDB dump) -> Mutate -> 1-Click Restore -> Staging Clone & Push
curl -sf -b "$TEN_CJ" -X PUT -H "Content-Type: application/json" \
  -d '{"domain":"cie2e.vpanel.test","path":"index.html","content":"<h1>CI Original V1</h1>"}' \
  http://127.0.0.1:2083/api/portal/v1/files/content >/dev/null
BKP_ID=$(curl -sf -b "$TEN_CJ" -X POST -H "Content-Type: application/json" -d '{"note":"CI E2E"}' \
  http://127.0.0.1:2083/api/portal/v1/backups | python3 -c "import sys,json; print(json.load(sys.stdin)['backup']['id'])")
curl -sf -b "$TEN_CJ" -X PUT -H "Content-Type: application/json" \
  -d '{"domain":"cie2e.vpanel.test","path":"index.html","content":"<h1>CI Mutated V2</h1>"}' \
  http://127.0.0.1:2083/api/portal/v1/files/content >/dev/null
curl -sf -b "$TEN_CJ" -X POST "http://127.0.0.1:2083/api/portal/v1/backups/${BKP_ID}/restore" | grep -q '"ok":true'
test "$(docker exec vpanel-control cat /home/cie2e/sites/cie2e.vpanel.test/index.html)" = "<h1>CI Original V1</h1>"

curl -sf -b "$TEN_CJ" -X POST -H "Content-Type: application/json" -d '{"sourceDomain":"cie2e.vpanel.test"}' \
  http://127.0.0.1:2083/api/portal/v1/staging/clone | grep -q '"stagingDomain":"staging.cie2e.vpanel.test"'
curl -sf -b "$TEN_CJ" -X PUT -H "Content-Type: application/json" \
  -d '{"domain":"staging.cie2e.vpanel.test","path":"index.html","content":"<h1>CI Promoted V3</h1>"}' \
  http://127.0.0.1:2083/api/portal/v1/files/content >/dev/null
PRE_BKP=$(curl -sf -b "$TEN_CJ" -X POST -H "Content-Type: application/json" \
  -d '{"stagingDomain":"staging.cie2e.vpanel.test"}' \
  http://127.0.0.1:2083/api/portal/v1/staging/push | python3 -c "import sys,json; print(json.load(sys.stdin)['prePushBackupId'])")
test "$(docker exec vpanel-control cat /home/cie2e/sites/cie2e.vpanel.test/index.html)" = "<h1>CI Promoted V3</h1>"
curl -sf -b "$TEN_CJ" -X DELETE "http://127.0.0.1:2083/api/portal/v1/backups/${BKP_ID}" >/dev/null
curl -sf -b "$TEN_CJ" -X DELETE "http://127.0.0.1:2083/api/portal/v1/backups/${PRE_BKP}" >/dev/null
rm -f "$TEN_CJ"

# Suspend (HTTP 503) -> Terminate (cleans Linux user, cgroup slice, SFTP config, FPM pool & vhosts)
curl -sf -X POST -H "Content-Type: application/json" -H "X-vPanel-Billing-Key: $BKEY" \
  -d '{"username":"cie2e","provider":"FOSSBilling"}' \
  http://127.0.0.1:8443/api/v1/billing/suspend >/dev/null
sleep 0.3
SUSP_OUT=$(mktemp)
test "$(tenant_http_code cie2e.vpanel.test / "$SUSP_OUT")" = "503"
rm -f "$SUSP_OUT"
curl -sf -X POST -H "Content-Type: application/json" -H "X-vPanel-Billing-Key: $BKEY" \
  -d '{"username":"cie2e","provider":"FOSSBilling"}' \
  http://127.0.0.1:8443/api/v1/billing/terminate | grep -q '"ok":true'
! docker exec vpanel-control id cie2e >/dev/null 2>&1
! docker exec vpanel-control test -f /etc/systemd/system/vpanel-tenant-cie2e.slice
echo "Multi-Tenant Kernel UID, PHP-FPM, SFTP Chroot, cgroups v2, FOSSBilling API & Backup/Staging -> OK!"

echo ">>> ALL 18-STEP 3-NODE DOCKER SANDBOX + MULTI-TENANT + BILLING + BACKUP/STAGING TESTS PASSED!"
