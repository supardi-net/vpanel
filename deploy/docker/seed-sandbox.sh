#!/usr/bin/env bash
set -euo pipefail

ROLE="${1:-control-plane}"
ROOT="/srv/vpanel-sandbox"

mkdir -p "$ROOT/etc/vpanel" "$ROOT/sites/acme.example.com" "$ROOT/backups" "$ROOT/logs"

cat > "$ROOT/etc/vpanel/node.toml" <<EOF
# vPanel Docker Sandbox Node
role = "${ROLE}"
environment = "docker-sandbox"
managed_by = "vpanel-0.2.0"
EOF

cat > "$ROOT/sites/acme.example.com/index.html" <<'EOF'
<!doctype html>
<html lang="en">
  <head><meta charset="utf-8"><title>vPanel Sandbox Site</title></head>
  <body><h1>Hello from vPanel Docker Sandbox!</h1></body>
</html>
EOF

chmod 0644 "$ROOT/etc/vpanel/node.toml" "$ROOT/sites/acme.example.com/index.html"

# Pre-seed a safe example crontab inside the sandbox container
cat <<'EOF' | crontab -
# vpanel: Sandbox Health Heartbeat
*/15 * * * * /bin/date >> /srv/vpanel-sandbox/logs/heartbeat.log
# vpanel: Nightly Sandbox Cleanup
0 3 * * * /usr/bin/find /srv/vpanel-sandbox/logs -type f -mtime +7 -delete
EOF
