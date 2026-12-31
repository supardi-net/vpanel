#!/usr/bin/env sh
set -eu

# ==============================================================================
# vPanel 1-Line Linux Stack Provisioner (Ubuntu 22.04/24.04 & Debian 12/13)
# Repository: https://github.com/supardi-net/vpanel
#
# Installs & wires the underlying Linux daemons managed by vPanel sidecar plugins
# so you never have to copy-paste manual apt/config blocks.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sh -s -- --dns
#   curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sh -s -- --nginx --panel-domain panel.vpanel.dev --portal-domain portal.vpanel.dev --email admin@vpanel.dev
#   curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sh -s -- --all-web
#
# Stack flags (combinable):
#   --dns                       Install & harden Authoritative BIND9 (port 53) wired to vPanel DNS plugin
#   --nginx                     Install Nginx + Certbot (+ optional HTTPS reverse proxy for panel/portal)
#   --panel-domain <FQDN>       With --nginx: configure Admin Control Plane reverse proxy (:8443)
#   --portal-domain <FQDN>      With --nginx: configure Customer Portal reverse proxy (:2083)
#   --email <EMAIL>             With --nginx + domains: run Certbot Let's Encrypt automatically
#   --lock-local                With --nginx + HTTPS: bind vpaneld to 127.0.0.1:8443 & 127.0.0.1:2083
#   --mariadb                   Install & enable MariaDB Server (bound to 127.0.0.1)
#   --postgres                  Install & enable PostgreSQL Server
#   --redis                     Install & enable Redis Server (bound to 127.0.0.1)
#   --php                       Install PHP-FPM + common WordPress/Laravel extensions
#   --mail                      Install & configure Postfix (:25/:465/:587), Dovecot (:993) & OpenDKIM (:8891)
#   --mail-domain <DOMAIN>      With --mail/--caldav: primary mail domain (e.g. vpanel.dev -> hostname mail.vpanel.dev)
#   --caldav                    Install Radicale CalDAV & CardDAV server (:5232 -> Nginx HTTPS /dav/) wired to vPanel Mailboxes
#   --fail2ban                  Install & enable Fail2Ban intrusion shield
#   --backup                    Install Restic encrypted backup CLI
#   --all-web                   Shortcut: --nginx --mariadb --php --redis --fail2ban --backup
#   -h, --help                  Show this help message
# ==============================================================================

DO_DNS="false"
DO_NGINX="false"
DO_MARIADB="false"
DO_POSTGRES="false"
DO_REDIS="false"
DO_PHP="false"
DO_MAIL="false"
DO_CALDAV="false"
MAIL_DOMAIN=""
DO_FAIL2BAN="false"
DO_BACKUP="false"
LOCK_LOCAL="false"
PANEL_DOMAIN=""
PORTAL_DOMAIN=""
ACME_EMAIL=""

if [ $# -eq 0 ]; then
  sed -n '4,32p' "$0" | sed 's/^# \{0,1\}//'
  exit 0
fi

while [ $# -gt 0 ]; do
  case "$1" in
    --dns)           DO_DNS="true"; shift ;;
    --nginx)         DO_NGINX="true"; shift ;;
    --mariadb)       DO_MARIADB="true"; shift ;;
    --postgres)      DO_POSTGRES="true"; shift ;;
    --redis)         DO_REDIS="true"; shift ;;
    --php)           DO_PHP="true"; shift ;;
    --mail)          DO_MAIL="true"; shift ;;
    --caldav)        DO_CALDAV="true"; shift ;;
    --mail-domain)   MAIL_DOMAIN="${2:?Missing value for --mail-domain}"; shift 2 ;;
    --fail2ban)      DO_FAIL2BAN="true"; shift ;;
    --backup)        DO_BACKUP="true"; shift ;;
    --all-web)
      DO_NGINX="true"
      DO_MARIADB="true"
      DO_PHP="true"
      DO_REDIS="true"
      DO_FAIL2BAN="true"
      DO_BACKUP="true"
      shift
      ;;
    --panel-domain)  PANEL_DOMAIN="${2:?Missing value for --panel-domain}"; shift 2 ;;
    --portal-domain) PORTAL_DOMAIN="${2:?Missing value for --portal-domain}"; shift 2 ;;
    --email)         ACME_EMAIL="${2:?Missing value for --email}"; shift 2 ;;
    --lock-local)    LOCK_LOCAL="true"; shift ;;
    -h|--help)
      sed -n '4,32p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      printf '\033[1;31m[error ]\033[0m Unknown option: %s (use --help)\n' "$1" >&2
      exit 1
      ;;
  esac
done

log()  { printf '\033[1;34m[vpanel]\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m[  ok  ]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[ warn ]\033[0m %s\n' "$*"; }
err()  { printf '\033[1;31m[error ]\033[0m %s\n' "$*" >&2; exit 1; }

if [ "$(id -u)" -ne 0 ]; then
  err "Please run as root (e.g., via sudo)."
fi

command -v apt-get >/dev/null 2>&1 || err "Currently supports apt-based Linux (Debian 12/13 & Ubuntu 22.04/24.04)."

export DEBIAN_FRONTEND=noninteractive
APT_UPDATED="false"
apt_install() {
  if [ "$APT_UPDATED" = "false" ]; then
    log "Updating apt package index..."
    apt-get update -qq
    APT_UPDATED="true"
  fi
  apt-get install -y -qq "$@"
}

set_env_var() {
  key="$1"
  val="$2"
  env_file="/etc/vpanel/vpaneld.env"
  if [ ! -f "$env_file" ]; then
    return 0
  fi
  if grep -q "^${key}=" "$env_file"; then
    sed -i "s|^${key}=.*|${key}=${val}|" "$env_file"
  else
    printf '%s=%s\n' "$key" "$val" >> "$env_file"
  fi
}

NEED_VPANELD_RESTART="false"

# ---------- 1. Authoritative BIND9 DNS (Port 53) ----------
if [ "$DO_DNS" = "true" ]; then
  log "Installing & hardening Authoritative BIND9 (port 53)..."
  apt_install bind9 bind9-utils dnsutils

  mkdir -p /var/lib/vpanel/plugins/installed/powerdns/data/zones
  touch /var/lib/vpanel/plugins/installed/powerdns/data/named.conf.vpanel
  chmod 755 /var/lib/vpanel /var/lib/vpanel/plugins /var/lib/vpanel/plugins/installed \
            /var/lib/vpanel/plugins/installed/powerdns /var/lib/vpanel/plugins/installed/powerdns/data \
            /var/lib/vpanel/plugins/installed/powerdns/data/zones

  cat > /etc/bind/named.conf.options <<'EOF'
options {
    directory "/var/cache/bind";
    recursion no;
    allow-transfer { none; };
    listen-on port 53 { any; };
    listen-on-v6 port 53 { any; };
    dnssec-validation auto;
    version "not currently available";
};
EOF

  if ! grep -q "installed/powerdns/data/named.conf.vpanel" /etc/bind/named.conf.local 2>/dev/null; then
    echo 'include "/var/lib/vpanel/plugins/installed/powerdns/data/named.conf.vpanel";' >> /etc/bind/named.conf.local
  fi

  if [ -d /etc/apparmor.d/local ]; then
    if ! grep -q "/var/lib/vpanel/plugins/installed/powerdns/data" /etc/apparmor.d/local/usr.sbin.named 2>/dev/null; then
      echo '/var/lib/vpanel/plugins/installed/powerdns/data/** r,' >> /etc/apparmor.d/local/usr.sbin.named
    fi
    if command -v apparmor_parser >/dev/null 2>&1 && [ -f /etc/apparmor.d/usr.sbin.named ]; then
      apparmor_parser -r /etc/apparmor.d/usr.sbin.named >/dev/null 2>&1 || true
    else
      systemctl reload apparmor >/dev/null 2>&1 || true
    fi
  fi

  set_env_var "VPANEL_DNS_PORT" "53"
  NEED_VPANELD_RESTART="true"

  named-checkconf
  systemctl enable --now named
  systemctl reload named || systemctl restart named
  ok "Authoritative BIND9 active on port 53 (recursion disabled, wired to vPanel DNS)."
fi

# ---------- 2. Nginx + Certbot + Optional Panel/Portal HTTPS ----------
if [ "$DO_NGINX" = "true" ]; then
  log "Installing Nginx & Certbot..."
  apt_install nginx certbot python3-certbot-nginx
  mkdir -p /var/www/vpanel-acme
  systemctl enable --now nginx

  if [ -n "$PANEL_DOMAIN" ] || [ -n "$PORTAL_DOMAIN" ]; then
    CONF_FILE="/etc/nginx/sites-available/vpanel.conf"
    : > "$CONF_FILE"
    CERTBOT_DOMAINS=""

    if [ -n "$PANEL_DOMAIN" ]; then
      cat >> "$CONF_FILE" <<EOF
server {
    listen 80;
    server_name ${PANEL_DOMAIN};
    client_max_body_size 50M;
    location ^~ /.well-known/acme-challenge/ {
        root /var/www/vpanel-acme;
        default_type "text/plain";
    }
    location / {
        proxy_pass http://127.0.0.1:8443;
        proxy_http_version 1.1;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 300s;
    }
}
EOF
      CERTBOT_DOMAINS="${CERTBOT_DOMAINS} -d ${PANEL_DOMAIN}"
    fi

    if [ -n "$PORTAL_DOMAIN" ]; then
      cat >> "$CONF_FILE" <<EOF
server {
    listen 80;
    server_name ${PORTAL_DOMAIN};
    client_max_body_size 50M;
    location ^~ /.well-known/acme-challenge/ {
        root /var/www/vpanel-acme;
        default_type "text/plain";
    }
    location / {
        proxy_pass http://127.0.0.1:2083;
        proxy_http_version 1.1;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }
}
EOF
      CERTBOT_DOMAINS="${CERTBOT_DOMAINS} -d ${PORTAL_DOMAIN}"
    fi

    ln -sf "$CONF_FILE" /etc/nginx/sites-enabled/vpanel.conf
    rm -f /etc/nginx/sites-enabled/default
    nginx -t && systemctl reload nginx
    ok "Configured Nginx reverse proxy in ${CONF_FILE}."

    if [ -n "$ACME_EMAIL" ]; then
      log "Issuing Let's Encrypt HTTPS certificate via Certbot..."
      # shellcheck disable=SC2086
      if certbot --nginx --non-interactive --agree-tos --email "$ACME_EMAIL" --redirect $CERTBOT_DOMAINS; then
        ok "Let's Encrypt HTTPS active!"
        if [ "$LOCK_LOCAL" = "true" ]; then
          set_env_var "VPANEL_ADMIN_ADDR" "127.0.0.1:8443"
          set_env_var "VPANEL_PORTAL_ADDR" "127.0.0.1:2083"
          NEED_VPANELD_RESTART="true"
          ok "Locked vpaneld listeners strictly to 127.0.0.1 (HTTPS via Nginx only)."
        fi
      else
        warn "Certbot failed — verify DNS A records resolve to this VPS IP, then re-run certbot."
      fi
    else
      log "Tip: pass --email you@domain.com to auto-issue Let's Encrypt HTTPS via Certbot."
    fi
  fi
  ok "Nginx ready."
fi

# ---------- 3. MariaDB Server ----------
if [ "$DO_MARIADB" = "true" ]; then
  log "Installing MariaDB Server..."
  apt_install mariadb-server mariadb-client
  systemctl enable --now mariadb
  ok "MariaDB Server active."
fi

# ---------- 4. PostgreSQL Server ----------
if [ "$DO_POSTGRES" = "true" ]; then
  log "Installing PostgreSQL Server..."
  apt_install postgresql postgresql-client
  systemctl enable --now postgresql
  ok "PostgreSQL Server active."
fi

# ---------- 5. Redis Server ----------
if [ "$DO_REDIS" = "true" ]; then
  log "Installing Redis Server..."
  apt_install redis-server
  systemctl enable --now redis-server
  ok "Redis Server active."
fi

# ---------- 6. PHP-FPM ----------
if [ "$DO_PHP" = "true" ]; then
  log "Installing PHP-FPM + WordPress/Laravel extensions..."
  apt_install php-fpm php-cli php-mysql php-pgsql php-curl php-mbstring php-xml php-zip php-gd php-intl php-bcmath
  PHP_SVC="$(systemctl list-unit-files 'php*-fpm.service' --no-legend 2>/dev/null | awk 'NR==1{print $1}')"
  if [ -n "${PHP_SVC:-}" ]; then
    systemctl enable --now "$PHP_SVC"
  fi
  ok "PHP-FPM active."
fi

# ---------- 7. Fail2Ban ----------
if [ "$DO_FAIL2BAN" = "true" ]; then
  log "Installing Fail2Ban..."
  apt_install fail2ban
  systemctl enable --now fail2ban
  ok "Fail2Ban active."
fi

# ---------- 8. Restic Backup ----------
if [ "$DO_BACKUP" = "true" ]; then
  log "Installing Restic..."
  apt_install restic
  ok "Restic ready."
fi

# ---------- 9. Mail Server Stack (Postfix + Dovecot + OpenDKIM) ----------
if [ "$DO_MAIL" = "true" ]; then
  log "Installing Postfix (:25/:465/:587), Dovecot (:993) & OpenDKIM (:8891)..."
  apt_install postfix dovecot-core dovecot-imapd dovecot-lmtpd opendkim opendkim-tools

  if [ -z "$MAIL_DOMAIN" ]; then
    HOST_FQDN="$(hostname -f 2>/dev/null || cat /etc/hostname 2>/dev/null || echo 'localhost')"
    MAIL_DOMAIN="${HOST_FQDN#mail.}"
  fi
  MAIL_HOST="mail.${MAIL_DOMAIN}"
  echo "$MAIL_HOST" > /etc/mailname

  postconf -e "myhostname = ${MAIL_HOST}"
  postconf -e "mydomain = ${MAIL_DOMAIN}"
  postconf -e "myorigin = /etc/mailname"
  postconf -e "inet_interfaces = all"
  postconf -e "inet_protocols = ipv4"
  postconf -e "mynetworks = 127.0.0.0/8 [::ffff:127.0.0.0]/104 [::1]/128"
  postconf -e "disable_vrfy_command = yes"
  postconf -e "smtpd_helo_required = yes"
  postconf -e "smtpd_tls_auth_only = yes"
  postconf -e "smtpd_sasl_type = dovecot"
  postconf -e "smtpd_sasl_path = private/auth"

  MAIL_DATA="/var/lib/vpanel/plugins/installed/mail-suite/data"
  mkdir -p "${MAIL_DATA}/postfix" "${MAIL_DATA}/opendkim" "${MAIL_DATA}/dovecot" "${MAIL_DATA}/maildirs"
  touch "${MAIL_DATA}/opendkim/KeyTable" "${MAIL_DATA}/opendkim/SigningTable" "${MAIL_DATA}/opendkim/TrustedHosts"
  touch "${MAIL_DATA}/postfix/virtual_mailbox_domains" "${MAIL_DATA}/postfix/virtual_mailbox_maps" "${MAIL_DATA}/postfix/virtual_alias_maps" "${MAIL_DATA}/postfix/submission_header_checks"
  touch "${MAIL_DATA}/dovecot/users"

  # Enable Submission (:587 STARTTLS) & SMTPS (:465 implicit TLS) with Dovecot SASL auth & header privacy (Anti-RCVD_IN_PBL)
  postconf -M subcleanup/unix="subcleanup unix n - n - 0 cleanup"
  postconf -P "subcleanup/unix/header_checks=regexp:${MAIL_DATA}/postfix/submission_header_checks"
  postconf -M submission/inet="submission inet n - y - - smtpd"
  postconf -P "submission/inet/syslog_name=postfix/submission"
  postconf -P "submission/inet/smtpd_tls_security_level=may"
  postconf -P "submission/inet/smtpd_sasl_auth_enable=yes"
  postconf -P "submission/inet/smtpd_sasl_type=dovecot"
  postconf -P "submission/inet/smtpd_sasl_path=private/auth"
  postconf -P "submission/inet/cleanup_service_name=subcleanup"
  postconf -P "submission/inet/smtpd_recipient_restrictions=permit_mynetworks,permit_sasl_authenticated,reject_unauth_destination"

  # Ensure vmail (UID/GID 5000) exists for virtual Maildir ownership
  getent group vmail >/dev/null 2>&1 || groupadd -g 5000 vmail
  id -u vmail >/dev/null 2>&1 || useradd -u 5000 -g vmail -s /usr/sbin/nologin -d "${MAIL_DATA}/maildirs" -M vmail

  chmod 755 /var/lib/vpanel /var/lib/vpanel/plugins /var/lib/vpanel/plugins/installed \
            /var/lib/vpanel/plugins/installed/mail-suite "$MAIL_DATA" \
            "${MAIL_DATA}/postfix" "${MAIL_DATA}/opendkim" "${MAIL_DATA}/dovecot" "${MAIL_DATA}/maildirs"
  chmod 644 "${MAIL_DATA}/postfix/virtual_mailbox_domains" \
            "${MAIL_DATA}/postfix/virtual_mailbox_maps" \
            "${MAIL_DATA}/postfix/virtual_alias_maps" \
            "${MAIL_DATA}/postfix/submission_header_checks" \
            "${MAIL_DATA}/opendkim/KeyTable" \
            "${MAIL_DATA}/opendkim/SigningTable" \
            "${MAIL_DATA}/opendkim/TrustedHosts"
  chown -R vmail:vmail "${MAIL_DATA}/maildirs"
  if getent group dovecot >/dev/null 2>&1; then
    chown root:dovecot "${MAIL_DATA}/dovecot/users"
    chmod 640 "${MAIL_DATA}/dovecot/users"
  fi

  # Wire Postfix virtual domains, mailboxes & aliases directly to vPanel maps (texthash needs no postmap)
  postconf -e "mydestination = localhost"
  postconf -e "virtual_mailbox_domains = texthash:${MAIL_DATA}/postfix/virtual_mailbox_domains"
  postconf -e "virtual_mailbox_maps = texthash:${MAIL_DATA}/postfix/virtual_mailbox_maps"
  postconf -e "virtual_alias_maps = texthash:${MAIL_DATA}/postfix/virtual_alias_maps"
  postconf -e "virtual_mailbox_base = ${MAIL_DATA}/maildirs"
  postconf -e "virtual_minimum_uid = 5000"
  postconf -e "virtual_uid_maps = static:5000"
  postconf -e "virtual_gid_maps = static:5000"

  # Wire Dovecot virtual passwd-file & Maildir (supports both Dovecot 2.3 and Debian 13 Dovecot 2.4)
  # Disable Linux PAM lookup so virtual mailboxes don't hit 2s PAM auth-failure delay, and cache Argon2id auth in RAM
  if [ -f /etc/dovecot/conf.d/10-auth.conf ]; then
    sed -i 's|^!include auth-system.conf.ext|#!include auth-system.conf.ext|' /etc/dovecot/conf.d/10-auth.conf
  fi
  DOVECOT_VER="$(dovecot --version 2>/dev/null | cut -d. -f1-2 || echo '2.3')"
  if [ "$DOVECOT_VER" = "2.4" ]; then
    cat > /etc/dovecot/conf.d/99-vpanel.conf <<EOF
auth_allow_cleartext = yes
auth_cache_size = 10M
auth_cache_ttl = 1h
mail_driver = maildir
mail_home = ${MAIL_DATA}/maildirs/%{user | domain}/%{user | username}
mail_path = ${MAIL_DATA}/maildirs/%{user | domain}/%{user | username}/Maildir
mail_inbox_path = ${MAIL_DATA}/maildirs/%{user | domain}/%{user | username}/Maildir
mail_uid = vmail
mail_gid = vmail
namespace inbox {
  inbox = yes
  mailbox Drafts {
    auto = subscribe
    special_use = \\Drafts
  }
  mailbox Junk {
    auto = subscribe
    special_use = \\Junk
  }
  mailbox Trash {
    auto = subscribe
    special_use = \\Trash
  }
  mailbox Sent {
    auto = subscribe
    special_use = \\Sent
  }
  mailbox Archive {
    auto = subscribe
    special_use = \\Archive
  }
}
service imap-login {
  inet_listener imap {
    listen = 127.0.0.1
    port = 143
  }
  inet_listener imaps {
    port = 993
    ssl = yes
  }
}
service auth {
  unix_listener /var/spool/postfix/private/auth {
    mode = 0660
    user = postfix
    group = postfix
  }
}
passdb vpanel_users {
  driver = passwd-file
  passwd_file_path = ${MAIL_DATA}/dovecot/users
}
userdb vpanel_users {
  driver = passwd-file
  passwd_file_path = ${MAIL_DATA}/dovecot/users
}
EOF
  else
    cat > /etc/dovecot/conf.d/99-vpanel.conf <<EOF
disable_plaintext_auth = no
auth_cache_size = 10M
auth_cache_ttl = 1 hour
mail_location = maildir:${MAIL_DATA}/maildirs/%d/%n/Maildir
namespace inbox {
  inbox = yes
  mailbox Drafts {
    auto = subscribe
    special_use = \\Drafts
  }
  mailbox Junk {
    auto = subscribe
    special_use = \\Junk
  }
  mailbox Trash {
    auto = subscribe
    special_use = \\Trash
  }
  mailbox Sent {
    auto = subscribe
    special_use = \\Sent
  }
  mailbox Archive {
    auto = subscribe
    special_use = \\Archive
  }
}
service imap-login {
  inet_listener imap {
    address = 127.0.0.1
    port = 143
  }
  inet_listener imaps {
    port = 993
    ssl = yes
  }
}
service auth {
  unix_listener /var/spool/postfix/private/auth {
    mode = 0660
    user = postfix
    group = postfix
  }
}
passdb {
  driver = passwd-file
  args = scheme=ARGON2ID username_format=%u ${MAIL_DATA}/dovecot/users
}
userdb {
  driver = passwd-file
  args = username_format=%u ${MAIL_DATA}/dovecot/users
}
EOF
  fi

  cat > /etc/opendkim.conf <<EOF
Syslog                  yes
UMask                   007
Socket                  inet:8891@localhost
PidFile                 /run/opendkim/opendkim.pid
Mode                    sv
Canonicalization        relaxed/simple
KeyTable                refile:${MAIL_DATA}/opendkim/KeyTable
SigningTable            refile:${MAIL_DATA}/opendkim/SigningTable
InternalHosts           refile:${MAIL_DATA}/opendkim/TrustedHosts
ExternalIgnoreList      refile:${MAIL_DATA}/opendkim/TrustedHosts
EOF

  postconf -e "milter_default_action = accept"
  postconf -e "milter_protocol = 6"
  postconf -e "smtpd_milters = inet:127.0.0.1:8891"
  postconf -e "non_smtpd_milters = inet:127.0.0.1:8891"

  # Enable SMTPS (:465 TLS wrapper mode) in Postfix master.cf with Dovecot SASL auth
  # Use numeric port 465 (Debian 13 /etc/services uses 'submissions' instead of legacy 'smtps')
  postconf -X smtps/inet >/dev/null 2>&1 || true
  postconf -M 465/inet="465 inet n - y - - smtpd"
  postconf -P "465/inet/syslog_name=postfix/smtps"
  postconf -P "465/inet/smtpd_tls_wrappermode=yes"
  postconf -P "465/inet/smtpd_sasl_auth_enable=yes"
  postconf -P "465/inet/smtpd_sasl_type=dovecot"
  postconf -P "465/inet/smtpd_sasl_path=private/auth"
  postconf -P "465/inet/cleanup_service_name=subcleanup"
  postconf -P "465/inet/smtpd_recipient_restrictions=permit_mynetworks,permit_sasl_authenticated,reject_unauth_destination"

  # Optional Let's Encrypt TLS for mail.<domain> (Postfix :25/:465/:587 & Dovecot :993)
  MAIL_CERT="/etc/letsencrypt/live/${MAIL_HOST}/fullchain.pem"
  MAIL_KEY="/etc/letsencrypt/live/${MAIL_HOST}/privkey.pem"
  if [ -n "$ACME_EMAIL" ] && [ ! -f "$MAIL_CERT" ]; then
    log "Issuing Let's Encrypt TLS certificate for ${MAIL_HOST}..."
    apt_install certbot
    if systemctl is-active --quiet nginx 2>/dev/null; then
      apt_install python3-certbot-nginx
      mkdir -p /var/www/vpanel-acme/.well-known/acme-challenge
      chmod 755 /var/www /var/www/vpanel-acme /var/www/vpanel-acme/.well-known /var/www/vpanel-acme/.well-known/acme-challenge
      cat > "/etc/nginx/sites-available/vpanel-mail-acme.conf" <<EOF
server {
    listen 80;
    listen [::]:80;
    server_name ${MAIL_HOST};
    location ^~ /.well-known/acme-challenge/ { root /var/www/vpanel-acme; default_type text/plain; }
    location / { return 444; }
}
EOF
      ln -sf "/etc/nginx/sites-available/vpanel-mail-acme.conf" "/etc/nginx/sites-enabled/vpanel-mail-acme.conf"
      nginx -t && systemctl reload nginx
      certbot certonly --webroot -w /var/www/vpanel-acme --non-interactive --agree-tos --email "$ACME_EMAIL" -d "$MAIL_HOST" || \
        warn "Certbot webroot failed for ${MAIL_HOST} — ensure A record ${MAIL_HOST} points to this VPS."
    else
      certbot certonly --standalone --non-interactive --agree-tos --email "$ACME_EMAIL" -d "$MAIL_HOST" || \
        warn "Certbot standalone failed for ${MAIL_HOST} — ensure A record ${MAIL_HOST} points to this VPS and port 80 is free."
    fi
  fi

  if [ -f "$MAIL_CERT" ] && [ -f "$MAIL_KEY" ]; then
    log "Wiring Let's Encrypt TLS (${MAIL_HOST}) to Postfix & Dovecot..."
    postconf -e "smtpd_tls_cert_file = ${MAIL_CERT}"
    postconf -e "smtpd_tls_key_file = ${MAIL_KEY}"
    postconf -e "smtpd_tls_security_level = may"
    postconf -e "smtp_tls_security_level = may"
    if [ "$DOVECOT_VER" = "2.4" ]; then
      cat >> /etc/dovecot/conf.d/99-vpanel.conf <<EOF
ssl = yes
ssl_server_cert_file = ${MAIL_CERT}
ssl_server_key_file = ${MAIL_KEY}
EOF
    else
      cat >> /etc/dovecot/conf.d/99-vpanel.conf <<EOF
ssl = yes
ssl_cert = <${MAIL_CERT}
ssl_key = <${MAIL_KEY}
EOF
    fi
    mkdir -p /etc/letsencrypt/renewal-hooks/deploy
    cat > /etc/letsencrypt/renewal-hooks/deploy/vpanel-mail-reload.sh <<'EOF'
#!/bin/sh
systemctl reload postfix dovecot >/dev/null 2>&1 || true
EOF
    chmod 755 /etc/letsencrypt/renewal-hooks/deploy/vpanel-mail-reload.sh
    ok "Let's Encrypt TLS wired to Postfix & Dovecot with auto-reload hook."
  else
    log "Tip: pass --email you@domain.com with --mail to auto-issue Let's Encrypt TLS for ${MAIL_HOST} (Outlook/Apple Mail/Thunderbird)."
  fi

  if command -v ufw >/dev/null 2>&1; then
    ufw allow 25/tcp comment 'SMTP' >/dev/null 2>&1 || true
    ufw allow 465/tcp comment 'SMTPS' >/dev/null 2>&1 || true
    ufw allow 587/tcp comment 'SMTP Submission' >/dev/null 2>&1 || true
    ufw allow 993/tcp comment 'IMAPS' >/dev/null 2>&1 || true
  fi

  systemctl enable --now opendkim dovecot postfix
  systemctl restart opendkim dovecot postfix

  # Auto-enable Fail2Ban brute-force jails for Postfix SASL & Dovecot when Fail2Ban is installed
  if [ -d /etc/fail2ban/jail.d ]; then
    cat > /etc/fail2ban/jail.d/vpanel-mail.local <<EOF
[postfix-sasl]
enabled = true
backend = systemd
maxretry = 5
findtime = 10m
bantime = 1h

[dovecot]
enabled = true
backend = systemd
maxretry = 5
findtime = 10m
bantime = 1h
EOF
    systemctl reload fail2ban >/dev/null 2>&1 || systemctl restart fail2ban >/dev/null 2>&1 || true
    ok "Fail2Ban mail brute-force jails enabled (postfix-sasl, dovecot)."
  fi

  # Universal Multi-Domain Mozilla/Hyperbox/Thunderbird Autoconfig XML (http://autoconfig.<any-domain>/mail/config-v1.1.xml)
  if systemctl is-active --quiet nginx 2>/dev/null; then
    rm -f "/etc/nginx/sites-enabled/vpanel-autoconfig-${MAIL_DOMAIN}.conf" "/etc/nginx/sites-available/vpanel-autoconfig-${MAIL_DOMAIN}.conf"
    cat > "/etc/nginx/sites-available/vpanel-autoconfig.conf" <<EOF
server {
    listen 80;
    listen [::]:80;
    server_name ~^autoconfig\.(?<mail_domain>[a-zA-Z0-9.-]+)\$;

    location = /mail/config-v1.1.xml {
        default_type application/xml;
        add_header Access-Control-Allow-Origin *;
        return 200 '<?xml version="1.0" encoding="UTF-8"?>
<clientConfig version="1.1">
  <emailProvider id="\$mail_domain">
    <domain>\$mail_domain</domain>
    <displayName>\$mail_domain Mail</displayName>
    <displayShortName>\$mail_domain</displayShortName>
    <incomingServer type="imap">
      <hostname>${MAIL_HOST}</hostname>
      <port>993</port>
      <socketType>SSL</socketType>
      <authentication>password-cleartext</authentication>
      <username>%EMAILADDRESS%</username>
    </incomingServer>
    <outgoingServer type="smtp">
      <hostname>${MAIL_HOST}</hostname>
      <port>465</port>
      <socketType>SSL</socketType>
      <authentication>password-cleartext</authentication>
      <username>%EMAILADDRESS%</username>
    </outgoingServer>
    <outgoingServer type="smtp">
      <hostname>${MAIL_HOST}</hostname>
      <port>587</port>
      <socketType>STARTTLS</socketType>
      <authentication>password-cleartext</authentication>
      <username>%EMAILADDRESS%</username>
    </outgoingServer>
  </emailProvider>
</clientConfig>
';
    }
    location ^~ /.well-known/acme-challenge/ { root /var/www/vpanel-acme; default_type text/plain; }
    location / { return 404; }
}
EOF
    ln -sf "/etc/nginx/sites-available/vpanel-autoconfig.conf" "/etc/nginx/sites-enabled/vpanel-autoconfig.conf"
    nginx -t >/dev/null 2>&1 && systemctl reload nginx || true
    ok "Multi-Domain Mail Autoconfig XML ready at http://autoconfig.<any-domain>/mail/config-v1.1.xml (-> ${MAIL_HOST})"
  fi

  ok "Mail Stack ready (${MAIL_HOST}: Postfix :25/:465/:587, Dovecot :993, OpenDKIM :8891)."
fi

# ---------- 10. CalDAV & CardDAV Server (Radicale + Dovecot IMAP Auth + Nginx HTTPS) ----------
if [ "$DO_CALDAV" = "true" ]; then
  log "Installing Radicale CalDAV & CardDAV server (Calendar + Contacts sync)..."
  apt_install radicale

  if [ -z "$MAIL_DOMAIN" ]; then
    HOST_FQDN="$(hostname -f 2>/dev/null || cat /etc/hostname 2>/dev/null || echo 'localhost')"
    MAIL_DOMAIN="${HOST_FQDN#mail.}"
  fi
  MAIL_HOST="mail.${MAIL_DOMAIN}"

  # Zero-duplication auth bridge: authenticates Radicale directly against localhost Dovecot IMAP (127.0.0.1:143)
  # so every vPanel mailbox across all domains instantly shares Argon2id passwords & suspension state.
  mkdir -p /usr/local/lib/vpanel-radicale /var/lib/radicale/collections /etc/systemd/system/radicale.service.d
  cat > /usr/local/lib/vpanel-radicale/vpanel_imap_auth.py <<'PYEOF'
"""vPanel Radicale Auth Plugin — validates mailbox credentials against local Dovecot IMAP (127.0.0.1:143)."""
import imaplib
from radicale.auth import BaseAuth


class Auth(BaseAuth):
    def _login(self, login: str, password: str) -> str:
        user = (login or "").strip().lower()
        if not user or not password or "@" not in user:
            return ""
        try:
            with imaplib.IMAP4("127.0.0.1", 143, timeout=5) as client:
                status, _ = client.login(user, password)
                if status == "OK":
                    return user
        except Exception:
            return ""
        return ""
PYEOF
  chmod 755 /usr/local/lib/vpanel-radicale
  chmod 644 /usr/local/lib/vpanel-radicale/vpanel_imap_auth.py

  cat > /etc/radicale/config <<EOF
# Managed by vPanel — CalDAV & CardDAV Server
[server]
hosts = 127.0.0.1:5232
max_connections = 64
max_content_length = 26214400

[auth]
type = vpanel_imap_auth

[rights]
type = owner_only

[storage]
filesystem_folder = /var/lib/radicale/collections

[web]
type = internal
EOF

  cat > /etc/systemd/system/radicale.service.d/vpanel.conf <<EOF
[Service]
Environment=PYTHONPATH=/usr/local/lib/vpanel-radicale
ReadWritePaths=/var/lib/radicale/collections
EOF

  if id -u radicale >/dev/null 2>&1; then
    chown -R radicale:radicale /var/lib/radicale/collections
  fi
  chmod 750 /var/lib/radicale/collections

  systemctl daemon-reload
  systemctl enable --now radicale
  systemctl restart radicale

  # Wire Nginx HTTPS reverse proxy on mail.<domain>:443 (/.well-known/caldav, /.well-known/carddav, /dav/)
  if systemctl is-active --quiet nginx 2>/dev/null; then
    MAIL_CERT="/etc/letsencrypt/live/${MAIL_HOST}/fullchain.pem"
    MAIL_KEY="/etc/letsencrypt/live/${MAIL_HOST}/privkey.pem"
    if [ -f "$MAIL_CERT" ] && [ -f "$MAIL_KEY" ]; then
      rm -f /etc/nginx/sites-enabled/vpanel-mail-acme.conf /etc/nginx/sites-available/vpanel-mail-acme.conf
      cat > /etc/nginx/sites-available/vpanel-caldav.conf <<EOF
server {
    listen 80;
    listen [::]:80;
    server_name ${MAIL_HOST};
    location ^~ /.well-known/acme-challenge/ {
        root /var/www/vpanel-acme;
        default_type text/plain;
    }
    location / {
        return 301 https://\$host\$request_uri;
    }
}

server {
    listen 443 ssl;
    listen [::]:443 ssl;
    http2 on;
    server_name ${MAIL_HOST};

    ssl_certificate ${MAIL_CERT};
    ssl_certificate_key ${MAIL_KEY};
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_prefer_server_ciphers on;

    add_header Strict-Transport-Security "max-age=31536000; includeSubDomains" always;
    add_header X-Content-Type-Options "nosniff" always;
    client_max_body_size 25M;

    location = /.well-known/caldav {
        return 301 https://\$host/dav/;
    }
    location = /.well-known/carddav {
        return 301 https://\$host/dav/;
    }

    location /dav/ {
        proxy_pass http://127.0.0.1:5232;
        proxy_set_header X-Script-Name /dav;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header Host \$http_host;
        proxy_pass_header Authorization;
    }

    location / {
        return 301 https://\$host/dav/;
    }
}
EOF
      ln -sf /etc/nginx/sites-available/vpanel-caldav.conf /etc/nginx/sites-enabled/vpanel-caldav.conf
      nginx -t >/dev/null 2>&1 && systemctl restart nginx || warn "Nginx restart failed for vpanel-caldav.conf"
      ok "CalDAV & CardDAV HTTPS ready at https://${MAIL_HOST}/dav/ (auto-discovery: /.well-known/caldav & /.well-known/carddav)"
    else
      warn "Let's Encrypt cert for ${MAIL_HOST} not found yet — run with --mail --mail-domain ${MAIL_DOMAIN} --email you@${MAIL_DOMAIN} first."
    fi
  fi
fi

if [ "$NEED_VPANELD_RESTART" = "true" ] && systemctl list-unit-files vpaneld.service >/dev/null 2>&1; then
  systemctl restart vpaneld
  ok "Restarted vpaneld.service with updated environment."
fi

echo ""
ok "vPanel stack provisioning complete!"
