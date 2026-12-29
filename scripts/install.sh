#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# vPanel One-Line Production Linux Installer (Control Plane & Headless Agent)
# Repository: https://github.com/supardi-net/vpanel
#
# Usage:
#   # Install Control Plane (vpaneld + embedded WebUI + official sidecars):
#   curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh
#
#   # Install Headless Target VPS Agent (0 KB WebUI, :9443):
#   curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/install.sh | sudo sh -s -- --agent --token "<64-char-token>"
#
# Options:
#   --agent              Install headless vpanel-agent (0 KB WebUI) instead of vpaneld
#   --version <vX.Y.Z>   Install a specific GitHub Release tag (default: latest)
#   --token <TOKEN>      Bearer token for --agent mode (auto-generated if omitted)
#   --bind <ADDR>        Bind address (default: 0.0.0.0:8443 for control, 0.0.0.0:9443 for agent)
#   --region <LABEL>     Human-readable node region label (default: hostname)
#   --headless           Run vpaneld Control Plane without serving embedded WebUI
#   --uninstall          Stop & remove vPanel binaries and systemd service (keeps /var/lib/vpanel)
#   --purge              Used with --uninstall to also delete /etc/vpanel and /var/lib/vpanel
#   -h, --help           Show this help message
# ==============================================================================

REPO="${VPANEL_GITHUB_REPO:-supardi-net/vpanel}"
MODE="control"
VERSION="latest"
AGENT_TOKEN=""
BIND_ADDR=""
REGION=""
HEADLESS="false"
UNINSTALL="false"
PURGE="false"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --agent)      MODE="agent"; shift ;;
    --version)    VERSION="${2:?Missing value for --version}"; shift 2 ;;
    --token)      AGENT_TOKEN="${2:?Missing value for --token}"; shift 2 ;;
    --bind)       BIND_ADDR="${2:?Missing value for --bind}"; shift 2 ;;
    --region)     REGION="${2:?Missing value for --region}"; shift 2 ;;
    --headless)   HEADLESS="true"; shift ;;
    --uninstall)  UNINSTALL="true"; shift ;;
    --purge)      PURGE="true"; shift ;;
    -h|--help)
      sed -n '3,26p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "Unknown option: $1 (use --help for usage)" >&2
      exit 1
      ;;
  esac
done

log()  { printf '\033[1;34m[vpanel]\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m[  ok  ]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[ warn ]\033[0m %s\n' "$*"; }
err()  { printf '\033[1;31m[error ]\033[0m %s\n' "$*" >&2; exit 1; }

if [[ "${EUID:-$(id -u)}" -ne 0 ]]; then
  err "Please run as root (e.g., via sudo)."
fi

if [[ "$(uname -s)" != "Linux" ]]; then
  err "vPanel daemon supports Linux servers only (detected: $(uname -s))."
fi

detect_arch() {
  case "$(uname -m)" in
    x86_64|amd64)   echo "amd64" ;;
    aarch64|arm64)  echo "arm64" ;;
    *)              err "Unsupported CPU architecture: $(uname -m) (supported: amd64, arm64)" ;;
  esac
}

gen_secret() {
  local bytes="${1:-24}"
  if command -v openssl >/dev/null 2>&1; then
    openssl rand -hex "$bytes"
  else
    head -c "$bytes" /dev/urandom | od -An -tx1 | tr -d ' \n'
  fi
}

do_uninstall() {
  log "Stopping and removing vPanel services..."
  for svc in vpaneld vpanel-agent; do
    if command -v systemctl >/dev/null 2>&1 && systemctl list-unit-files | grep -q "^${svc}\.service"; then
      systemctl disable --now "${svc}.service" >/dev/null 2>&1 || true
    fi
    rm -f "/etc/systemd/system/${svc}.service"
  done
  if command -v systemctl >/dev/null 2>&1; then
    systemctl daemon-reload || true
  fi
  rm -f /usr/local/bin/vpaneld /usr/local/bin/vpanel-agent \
        /usr/local/bin/vpanel-plugin-nginx /usr/local/bin/vpanel-plugin-docker \
        /usr/local/bin/vpanel-plugin-postgres /usr/local/bin/vpanel-plugin-backup \
        /usr/local/bin/vpanel-plugin-mail /usr/local/bin/vpanel-plugin-dns \
        /usr/local/bin/vpanel-plugin-redis /usr/local/bin/vpanel-plugin-fail2ban \
        /usr/local/bin/vpanel-plugin-mariadb /usr/local/bin/vpanel-plugin-php
  if [[ "$PURGE" == "true" ]]; then
    warn "Purging /etc/vpanel and /var/lib/vpanel..."
    rm -rf /etc/vpanel /var/lib/vpanel
  else
    log "Preserved /etc/vpanel and /var/lib/vpanel (pass --purge to delete data)."
  fi
  ok "vPanel uninstalled cleanly."
  exit 0
}

if [[ "$UNINSTALL" == "true" ]]; then
  do_uninstall
fi

for bin in curl tar sha256sum; do
  command -v "$bin" >/dev/null 2>&1 || err "Required tool '$bin' is missing. Please install it first."
done

ARCH="$(detect_arch)"
if [[ "$MODE" == "agent" ]]; then
  TARBALL="vpanel-agent-linux-${ARCH}.tar.gz"
  SERVICE_NAME="vpanel-agent"
else
  TARBALL="vpaneld-linux-${ARCH}.tar.gz"
  SERVICE_NAME="vpaneld"
fi

if [[ "$VERSION" == "latest" ]]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

log "Downloading ${TARBALL} from ${BASE_URL}..."
if ! curl -fsSL "${BASE_URL}/${TARBALL}" -o "${TMP_DIR}/${TARBALL}"; then
  err "Failed to download ${BASE_URL}/${TARBALL}. Check that a release exists at https://github.com/${REPO}/releases or pass --version <tag>."
fi

log "Verifying SHA-256 checksum..."
if curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"; then
  (cd "$TMP_DIR" && grep " ${TARBALL}\$" SHA256SUMS.txt | sha256sum -c -)
  ok "SHA-256 checksum verified."
else
  warn "SHA256SUMS.txt not found for this release; skipping checksum verification."
fi

tar -xzf "${TMP_DIR}/${TARBALL}" -C "$TMP_DIR"

mkdir -p /usr/local/bin /etc/vpanel /var/lib/vpanel/data /var/lib/vpanel/plugins
chmod 750 /etc/vpanel /var/lib/vpanel

NODE_REGION="${REGION:-$(hostname -s 2>/dev/null || echo 'vPanel Node')}"

if [[ "$MODE" == "agent" ]]; then
  install -m 0755 "${TMP_DIR}/vpanel-agent" /usr/local/bin/vpanel-agent
  if [[ -f "${TMP_DIR}/vpanel-agent.service" ]]; then
    install -m 0644 "${TMP_DIR}/vpanel-agent.service" /etc/systemd/system/vpanel-agent.service
  fi

  ENV_FILE="/etc/vpanel/vpanel-agent.env"
  GENERATED_TOKEN=""
  if [[ ! -f "$ENV_FILE" ]]; then
    AGENT_BIND="${BIND_ADDR:-0.0.0.0:9443}"
    if [[ -z "$AGENT_TOKEN" ]]; then
      AGENT_TOKEN="$(gen_secret 32)"
      GENERATED_TOKEN="$AGENT_TOKEN"
    fi
    cat >"$ENV_FILE" <<EOF
RUST_LOG=info
VPANEL_AGENT_ADDR=${AGENT_BIND}
VPANEL_AGENT_TOKEN=${AGENT_TOKEN}
VPANEL_REGION=${NODE_REGION}
VPANEL_FILES_ROOT=/
VPANEL_DATA_DIR=/var/lib/vpanel/data
VPANEL_PLUGINS_DIR=/var/lib/vpanel/plugins
EOF
    chmod 600 "$ENV_FILE"
    ok "Created ${ENV_FILE} (mode 0600)."
  else
    log "Existing ${ENV_FILE} found; keeping current configuration."
  fi
else
  install -m 0755 "${TMP_DIR}/vpaneld" /usr/local/bin/vpaneld
  for sidecar in vpanel-plugin-nginx vpanel-plugin-docker vpanel-plugin-postgres vpanel-plugin-backup vpanel-plugin-mail vpanel-plugin-dns vpanel-plugin-redis vpanel-plugin-fail2ban vpanel-plugin-mariadb vpanel-plugin-php; do
    if [[ -f "${TMP_DIR}/${sidecar}" ]]; then
      install -m 0755 "${TMP_DIR}/${sidecar}" "/usr/local/bin/${sidecar}"
    fi
  done
  if [[ -f "${TMP_DIR}/vpaneld.service" ]]; then
    install -m 0644 "${TMP_DIR}/vpaneld.service" /etc/systemd/system/vpaneld.service
  fi

  ENV_FILE="/etc/vpanel/vpaneld.env"
  GENERATED_PASS=""
  if [[ ! -f "$ENV_FILE" ]]; then
    CONTROL_BIND="${BIND_ADDR:-0.0.0.0:8443}"
    GENERATED_PASS="$(gen_secret 12)"
    cat >"$ENV_FILE" <<EOF
RUST_LOG=info
VPANEL_ADMIN_ADDR=${CONTROL_BIND}
VPANEL_PORTAL_ADDR=0.0.0.0:2083
VPANEL_HEADLESS=${HEADLESS}
VPANEL_REGION=${NODE_REGION}
VPANEL_REQUIRE_AUTH=true
VPANEL_ADMIN_USER=admin
VPANEL_ADMIN_PASSWORD=${GENERATED_PASS}
VPANEL_FILES_ROOT=/
VPANEL_DATA_DIR=/var/lib/vpanel/data
VPANEL_PLUGINS_DIR=/var/lib/vpanel/plugins
EOF
    chmod 600 "$ENV_FILE"
    ok "Created ${ENV_FILE} (mode 0600)."
  else
    log "Existing ${ENV_FILE} found; keeping current credentials & configuration."
  fi
fi

if command -v systemctl >/dev/null 2>&1 && [[ -d /run/systemd/system ]]; then
  systemctl daemon-reload
  systemctl enable --now "${SERVICE_NAME}.service"
  sleep 1
  if systemctl is-active --quiet "${SERVICE_NAME}.service"; then
    ok "${SERVICE_NAME}.service is active and enabled on boot."
  else
    warn "${SERVICE_NAME}.service failed to start. Check: journalctl -u ${SERVICE_NAME} -n 50"
  fi
else
  warn "systemd not detected — start manually with: /usr/local/bin/${SERVICE_NAME}"
fi

HOST_IP="$(hostname -I 2>/dev/null | awk '{print $1}' || echo '127.0.0.1')"
echo ""
echo "=============================================================================="
if [[ "$MODE" == "agent" ]]; then
  ok "vPanel Headless Target Agent installed (0 KB WebUI)!"
  echo "  Endpoint : http://${HOST_IP}:9443"
  if [[ -n "$GENERATED_TOKEN" ]]; then
    echo "  Token    : ${GENERATED_TOKEN}"
  else
    echo "  Config   : /etc/vpanel/vpanel-agent.env"
  fi
  echo "  Next     : Register this node in your Control Plane under /servers"
  echo "  Security : Restrict port 9443 to your WireGuard/Tailscale/Control Plane IP!"
else
  ok "vPanel Control Plane installed!"
  echo "  Admin UI        : http://${HOST_IP}:8443"
  echo "  Customer Portal : http://${HOST_IP}:2083"
  if [[ -n "$GENERATED_PASS" ]]; then
    echo "  Username        : admin"
    echo "  Password        : ${GENERATED_PASS}"
    echo "  (Saved in /etc/vpanel/vpaneld.env — rotate & enable TLS reverse proxy!)"
  else
    echo "  Config          : /etc/vpanel/vpaneld.env"
  fi
fi
echo "=============================================================================="
