#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# vPanel Local Wildcard TLD Setup (`*.test` -> 127.0.0.1)
# Mengkonfigurasi split-DNS lokal (dnsmasq + systemd-resolved + dummy link
# `vpanel0`) yang persisten lintas reboot TANPA mengganggu DNS internet host.
#
# Penggunaan:
#   sudo ./scripts/setup-local-tld.sh install [tld]    # default: test
#   ./scripts/setup-local-tld.sh status [tld]
#   sudo ./scripts/setup-local-tld.sh uninstall [tld]
# ==============================================================================

ACTION="${1:-help}"
TLD="${2:-test}"
TLD="${TLD#.}" # hilangkan titik di awal jika ada (mis. ".test" -> "test")

IFACE="vpanel0"
LINK_IP="169.254.254.1/32"
DNSMASQ_IP="127.0.0.2"
DNSMASQ_DROPIN="/etc/dnsmasq.d/vpanel-${TLD}.conf"
SYSTEMD_UNIT="/etc/systemd/system/vpanel-local-tld.service"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
CERTS_DIR="$ROOT_DIR/deploy/docker/certs"

usage() {
  cat <<'EOF'
vPanel Local Wildcard TLD & TLS Helper (Linux systemd-resolved + dnsmasq + mkcert)

Penggunaan:
  sudo ./scripts/setup-local-tld.sh install [tld]     Pasang split-DNS *.tld -> 127.0.0.1 (persisten saat reboot)
  ./scripts/setup-local-tld.sh tls [tld]              Buat sertifikat TLS wildcard terpercaya via mkcert untuk HTTPS lokal
  ./scripts/setup-local-tld.sh status [tld]           Cek status dnsmasq, vpanel0, sertifikat TLS, & uji resolve
  sudo ./scripts/setup-local-tld.sh uninstall [tld]   Hapus bersih seluruh konfigurasi split-DNS lokal

Contoh:
  sudo ./scripts/setup-local-tld.sh install           # Mengaktifkan *.test -> 127.0.0.1
  ./scripts/setup-local-tld.sh tls                    # Membuat wildcard TLS *.test & *.vpanel.test (gembok hijau!)
  ./scripts/setup-local-tld.sh status
EOF
}

require_root() {
  if [[ "${EUID}" -ne 0 ]]; then
    echo "Error: perintah '${ACTION}' memerlukan hak root. Jalankan dengan sudo." >&2
    exit 1
  fi
}

validate_tld() {
  if [[ ! "$TLD" =~ ^[a-z0-9-]+$ ]]; then
    echo "Error: TLD tidak valid: '${TLD}' (gunakan huruf kecil/angka, mis. 'test')." >&2
    exit 1
  fi
  if [[ "$TLD" == "local" || "$TLD" == "dev" ]]; then
    echo "Peringatan: TLD '.${TLD}' tidak disarankan (.local bentrok mDNS, .dev wajib HSTS di browser). Disarankan '.test'." >&2
  fi
}

cmd_install() {
  require_root
  validate_tld

  if ! command -v dnsmasq >/dev/null 2>&1; then
    echo "Error: 'dnsmasq' belum terpasang. Pasang terlebih dahulu (pacman -S dnsmasq / apt install dnsmasq)." >&2
    exit 1
  fi
  if ! systemctl is-active --quiet systemd-resolved; then
    echo "Error: 'systemd-resolved' tidak aktif pada host ini." >&2
    exit 1
  fi

  echo ">>> 1. Menyiapkan drop-in dnsmasq khusus *.${TLD} pada ${DNSMASQ_IP}:53..."
  mkdir -p /etc/dnsmasq.d
  cat > "$DNSMASQ_DROPIN" <<EOF
# Managed by vPanel scripts/setup-local-tld.sh
listen-address=${DNSMASQ_IP}
bind-interfaces
no-resolv
address=/.${TLD}/127.0.0.1
EOF

  # Pastikan /etc/dnsmasq.conf memuat /etc/dnsmasq.d/*.conf
  if [[ -f /etc/dnsmasq.conf ]]; then
    if grep -qE '^#conf-dir=/etc/dnsmasq\.d/,\*\.conf' /etc/dnsmasq.conf; then
      sed -i 's|^#conf-dir=/etc/dnsmasq\.d/,\*\.conf|conf-dir=/etc/dnsmasq.d/,*.conf|' /etc/dnsmasq.conf
    elif ! grep -qE '^conf-dir=/etc/dnsmasq\.d' /etc/dnsmasq.conf; then
      echo 'conf-dir=/etc/dnsmasq.d/,*.conf' >> /etc/dnsmasq.conf
    fi
  fi

  # Hapus drop-in global lama jika sempat dibuat agar DNS internet utama tetap bersih
  if [[ -f /etc/systemd/resolved.conf.d/vpanel-test.conf ]]; then
    rm -f /etc/systemd/resolved.conf.d/vpanel-test.conf
    systemctl restart systemd-resolved
  fi

  echo ">>> 2. Mengaktifkan & me-restart dnsmasq..."
  systemctl enable --now dnsmasq
  systemctl restart dnsmasq

  echo ">>> 3. Memasang unit systemd persisten (${SYSTEMD_UNIT}) untuk split-DNS ${IFACE}..."
  cat > "$SYSTEMD_UNIT" <<EOF
[Unit]
Description=vPanel Local Wildcard TLD Split-DNS (*.${TLD} -> 127.0.0.1)
After=network.target systemd-resolved.service dnsmasq.service
Wants=systemd-resolved.service dnsmasq.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/bin/env bash -c 'ip link show ${IFACE} >/dev/null 2>&1 || ip link add ${IFACE} type dummy; ip addr replace ${LINK_IP} dev ${IFACE}; ip link set ${IFACE} up; resolvectl dns ${IFACE} ${DNSMASQ_IP}; resolvectl domain ${IFACE} "~${TLD}"; resolvectl default-route ${IFACE} false; resolvectl dnsovertls ${IFACE} no; resolvectl flush-caches'
ExecStop=/usr/bin/env bash -c 'resolvectl revert ${IFACE} 2>/dev/null || true; ip link delete ${IFACE} 2>/dev/null || true'

[Install]
WantedBy=multi-user.target
EOF

  systemctl daemon-reload
  systemctl enable --now vpanel-local-tld.service
  systemctl restart vpanel-local-tld.service

  echo ">>> 4. Verifikasi resolusi wildcard *.${TLD}..."
  getent hosts "panel.vpanel.${TLD}" "portal.vpanel.${TLD}" "tokobagus.${TLD}"
  echo
  echo "SUKSES! Semua domain *.${TLD} sekarang otomatis mengarah ke 127.0.0.1 (persisten saat reboot)."
  echo "  - Admin Control Plane : http://panel.vpanel.${TLD}:8443"
  echo "  - Customer Portal     : http://portal.vpanel.${TLD}:2083"
}

cmd_tls() {
  validate_tld
  if ! command -v mkcert >/dev/null 2>&1; then
    echo "Error: 'mkcert' belum terpasang. Pasang terlebih dahulu (pacman -S mkcert / apt install mkcert)." >&2
    exit 1
  fi

  local caroot
  caroot="$(mkcert -CAROOT)"
  if [[ ! -f "${caroot}/rootCA.pem" ]]; then
    echo ">>> Memasang root CA lokal mkcert ke trust store browser/sistem..."
    mkcert -install
  fi

  mkdir -p "$CERTS_DIR"
  echo ">>> Membuat sertifikat wildcard TLS terpercaya (*.vpanel.${TLD}, vpanel.${TLD}, tokobagus.${TLD}, kopikita.${TLD}, *.${TLD}, localhost)..."
  mkcert \
    -cert-file "${CERTS_DIR}/wildcard.crt" \
    -key-file "${CERTS_DIR}/wildcard.key" \
    "*.vpanel.${TLD}" "vpanel.${TLD}" "tokobagus.${TLD}" "kopikita.${TLD}" "*.${TLD}" "localhost" "127.0.0.1" "::1" "${@:3}"

  # Pastikan container Docker Nginx bisa membaca sertifikat (bind mount :ro)
  chmod 0644 "${CERTS_DIR}/wildcard.crt" "${CERTS_DIR}/wildcard.key"

  echo
  echo "SUKSES! Sertifikat TLS lokal siap di:"
  echo "  - ${CERTS_DIR}/wildcard.crt"
  echo "  - ${CERTS_DIR}/wildcard.key"
  echo "Jalankan './scripts/demo-docker.sh up' untuk mengaktifkan HTTPS TLS 1.3 di:"
  echo "  - https://panel.vpanel.${TLD}   (Admin Control Plane)"
  echo "  - https://portal.vpanel.${TLD}  (Customer Hosting Portal)"
  echo "  - https://tokobagus.${TLD}      (Situs dengan Auto-SSL di Nginx Plugin)"
}

cmd_status() {
  validate_tld
  echo "=== Service Status ==="
  printf "dnsmasq            : %s\n" "$(systemctl is-active dnsmasq 2>/dev/null || true)"
  printf "vpanel-local-tld   : %s\n" "$(systemctl is-active vpanel-local-tld.service 2>/dev/null || true)"
  printf "systemd-resolved   : %s\n" "$(systemctl is-active systemd-resolved 2>/dev/null || true)"
  if [[ -f "${CERTS_DIR}/wildcard.crt" && -f "${CERTS_DIR}/wildcard.key" ]]; then
    printf "local-tls-cert     : ready (%s/wildcard.crt)\n" "$CERTS_DIR"
  else
    printf "local-tls-cert     : not generated (jalankan: ./scripts/setup-local-tld.sh tls %s)\n" "$TLD"
  fi
  echo
  echo "=== Split-DNS Interface (${IFACE}) ==="
  resolvectl status "$IFACE" 2>&1 || echo "Interface ${IFACE} belum aktif."
  echo
  echo "=== Test Resolve (*.${TLD}) ==="
  getent hosts "panel.vpanel.${TLD}" "portal.vpanel.${TLD}" "tokobagus.${TLD}" || echo "Belum ter-resolve (jalankan: sudo ./scripts/setup-local-tld.sh install ${TLD})"
}

cmd_uninstall() {
  require_root
  validate_tld

  echo ">>> Menghapus unit systemd & interface ${IFACE}..."
  systemctl disable --now vpanel-local-tld.service 2>/dev/null || true
  rm -f "$SYSTEMD_UNIT"
  systemctl daemon-reload
  resolvectl revert "$IFACE" 2>/dev/null || true
  ip link delete "$IFACE" 2>/dev/null || true

  echo ">>> Menghapus konfigurasi dnsmasq (${DNSMASQ_DROPIN})..."
  rm -f "$DNSMASQ_DROPIN"
  if systemctl is-active --quiet dnsmasq; then
    systemctl restart dnsmasq || true
  fi
  resolvectl flush-caches 2>/dev/null || true

  echo ">>> Selesai. Konfigurasi wildcard *.${TLD} telah dihapus bersih."
}

case "$ACTION" in
  install) cmd_install ;;
  tls) cmd_tls "$@" ;;
  status) cmd_status ;;
  uninstall) cmd_uninstall ;;
  *) usage ;;
esac
