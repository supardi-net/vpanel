# ==============================================================================
# vPanel Multi-Stage Dockerfile (Control Plane `vpaneld` + Headless `vpanel-agent`
# + 10 Official Sidecar Plugin Binaries)
# Builds 100% reproducibly on Debian Bookworm with zero host glibc dependency.
#
# trivy:ignore:DS-0002 Sandbox VPS simulator stages manage system daemons
# (nginx, postfix, dovecot, mariadb, postgresql, php-fpm, bind9, useradd) that
# require root startup and drop privileges per-daemon and per-tenant Linux UID.
# ==============================================================================

# ---------- Stage 1: Build SvelteKit Static SPA (only needed for Control Plane) ----------
FROM node:22-bookworm-slim AS web-builder
WORKDIR /src/web
RUN corepack enable && corepack prepare pnpm@10 --activate
COPY web/package.json ./
RUN pnpm install
COPY web/ ./
RUN pnpm build

# ---------- Stage 2A: Build Headless Target Agent (`vpanel-agent`, 0 KB WebUI) + Official Sidecars ----------
FROM rust:1-bookworm AS agent-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN --mount=type=cache,id=vpanel-cargo-reg,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=vpanel-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=vpanel-target-agent,target=/src/target,sharing=locked \
    cargo build --release --bin vpanel-agent --bin vpanel-plugin-nginx --bin vpanel-plugin-docker --bin vpanel-plugin-postgres --bin vpanel-plugin-backup --bin vpanel-plugin-mail --bin vpanel-plugin-dns --bin vpanel-plugin-redis --bin vpanel-plugin-fail2ban --bin vpanel-plugin-mariadb --bin vpanel-plugin-php --bin vpanel-plugin-uptime --bin vpanel-plugin-git-apps && \
    cp /src/target/release/vpanel-agent /usr/local/bin/vpanel-agent && \
    cp /src/target/release/vpanel-plugin-nginx /usr/local/bin/vpanel-plugin-nginx && \
    cp /src/target/release/vpanel-plugin-docker /usr/local/bin/vpanel-plugin-docker && \
    cp /src/target/release/vpanel-plugin-postgres /usr/local/bin/vpanel-plugin-postgres && \
    cp /src/target/release/vpanel-plugin-backup /usr/local/bin/vpanel-plugin-backup && \
    cp /src/target/release/vpanel-plugin-mail /usr/local/bin/vpanel-plugin-mail && \
    cp /src/target/release/vpanel-plugin-dns /usr/local/bin/vpanel-plugin-dns && \
    cp /src/target/release/vpanel-plugin-redis /usr/local/bin/vpanel-plugin-redis && \
    cp /src/target/release/vpanel-plugin-fail2ban /usr/local/bin/vpanel-plugin-fail2ban && \
    cp /src/target/release/vpanel-plugin-mariadb /usr/local/bin/vpanel-plugin-mariadb && \
    cp /src/target/release/vpanel-plugin-php /usr/local/bin/vpanel-plugin-php && \
    cp /src/target/release/vpanel-plugin-uptime /usr/local/bin/vpanel-plugin-uptime && \
    cp /src/target/release/vpanel-plugin-git-apps /usr/local/bin/vpanel-plugin-git-apps

# ---------- Stage 2B: Build Control Plane (`vpaneld` + Embedded WebUI) + Official Sidecars ----------
FROM rust:1-bookworm AS control-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY --from=web-builder /src/web/build ./web/build
RUN --mount=type=cache,id=vpanel-cargo-reg,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=vpanel-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=vpanel-target-control,target=/src/target,sharing=locked \
    cargo build --release --bin vpaneld --bin vpanel-plugin-nginx --bin vpanel-plugin-docker --bin vpanel-plugin-postgres --bin vpanel-plugin-backup --bin vpanel-plugin-mail --bin vpanel-plugin-dns --bin vpanel-plugin-redis --bin vpanel-plugin-fail2ban --bin vpanel-plugin-mariadb --bin vpanel-plugin-php --bin vpanel-plugin-uptime --bin vpanel-plugin-git-apps && \
    cp /src/target/release/vpaneld /usr/local/bin/vpaneld && \
    cp /src/target/release/vpanel-plugin-nginx /usr/local/bin/vpanel-plugin-nginx && \
    cp /src/target/release/vpanel-plugin-docker /usr/local/bin/vpanel-plugin-docker && \
    cp /src/target/release/vpanel-plugin-postgres /usr/local/bin/vpanel-plugin-postgres && \
    cp /src/target/release/vpanel-plugin-backup /usr/local/bin/vpanel-plugin-backup && \
    cp /src/target/release/vpanel-plugin-mail /usr/local/bin/vpanel-plugin-mail && \
    cp /src/target/release/vpanel-plugin-dns /usr/local/bin/vpanel-plugin-dns && \
    cp /src/target/release/vpanel-plugin-redis /usr/local/bin/vpanel-plugin-redis && \
    cp /src/target/release/vpanel-plugin-fail2ban /usr/local/bin/vpanel-plugin-fail2ban && \
    cp /src/target/release/vpanel-plugin-mariadb /usr/local/bin/vpanel-plugin-mariadb && \
    cp /src/target/release/vpanel-plugin-php /usr/local/bin/vpanel-plugin-php && \
    cp /src/target/release/vpanel-plugin-uptime /usr/local/bin/vpanel-plugin-uptime && \
    cp /src/target/release/vpanel-plugin-git-apps /usr/local/bin/vpanel-plugin-git-apps

# ---------- Stage 3A: Control Plane Sandbox Image (`vpaneld` + Embedded WebUI + Real Nginx/PG/Postfix/Dovecot) ----------
# trivy:ignore:DS-0002
FROM debian:bookworm-slim AS control-plane
RUN DEBIAN_FRONTEND=noninteractive apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    bash \
    bind9 \
    bind9-dnsutils \
    ca-certificates \
    composer \
    cron \
    curl \
    dovecot-imapd \
    dovecot-lmtpd \
    fail2ban \
    git \
    iproute2 \
    mariadb-client \
    mariadb-server \
    nano \
    nginx-light \
    opendkim \
    opendkim-tools \
    openssl \
    php-bcmath \
    php-cli \
    php-curl \
    php-fpm \
    php-gd \
    php-intl \
    php-mbstring \
    php-mysql \
    php-sqlite3 \
    php-xml \
    php-zip \
    postfix \
    postgresql \
    postgresql-contrib \
    procps \
    redis-server \
    restic \
    rspamd \
    ufw \
    unzip \
    && rm -rf /var/lib/apt/lists/* \
    && rm -f /etc/nginx/sites-enabled/default \
    && groupadd -g 5000 vmail \
    && useradd -u 5000 -g 5000 -s /usr/sbin/nologin -d /var/mail/vhosts -m vmail \
    && mkdir -p /usr/local/lib/vpanel/plugin-bins /etc/nginx/conf.d

COPY --from=control-builder /usr/local/bin/vpaneld /usr/local/bin/vpaneld
COPY --from=control-builder /usr/local/bin/vpanel-plugin-nginx /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-nginx
COPY --from=control-builder /usr/local/bin/vpanel-plugin-docker /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-docker
COPY --from=control-builder /usr/local/bin/vpanel-plugin-postgres /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-postgres
COPY --from=control-builder /usr/local/bin/vpanel-plugin-backup /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-backup
COPY --from=control-builder /usr/local/bin/vpanel-plugin-mail /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mail
COPY --from=control-builder /usr/local/bin/vpanel-plugin-dns /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-dns
COPY --from=control-builder /usr/local/bin/vpanel-plugin-redis /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-redis
COPY --from=control-builder /usr/local/bin/vpanel-plugin-fail2ban /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-fail2ban
COPY --from=control-builder /usr/local/bin/vpanel-plugin-mariadb /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mariadb
COPY --from=control-builder /usr/local/bin/vpanel-plugin-php /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-php
COPY --from=control-builder /usr/local/bin/vpanel-plugin-uptime /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-uptime
COPY --from=control-builder /usr/local/bin/vpanel-plugin-git-apps /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-git-apps
COPY deploy/docker/seed-sandbox.sh /usr/local/bin/seed-sandbox.sh
COPY deploy/docker/entrypoint-control.sh /usr/local/bin/entrypoint-control.sh
RUN chmod +x /usr/local/bin/seed-sandbox.sh /usr/local/bin/entrypoint-control.sh \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-nginx \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-docker \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-postgres \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-backup \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mail \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-dns \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-redis \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-fail2ban \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mariadb \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-php \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-uptime \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-git-apps \
    && /usr/local/bin/seed-sandbox.sh control-plane

EXPOSE 80 443 8443 2083
HEALTHCHECK --interval=5s --timeout=3s --start-period=5s --retries=6 \
    CMD curl -sf http://127.0.0.1:8443/api/v1/health || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint-control.sh"]

# ---------- Stage 3B: Headless Target VPS Agent Image (`vpanel-agent`, 0 KB WebUI) ----------
# trivy:ignore:DS-0002
FROM debian:bookworm-slim AS headless-agent
RUN apt-get update && apt-get install -y --no-install-recommends \
    bash \
    ca-certificates \
    cron \
    curl \
    iproute2 \
    nginx-light \
    openssl \
    procps \
    redis-server \
    restic \
    rspamd \
    ufw \
    && rm -rf /var/lib/apt/lists/* \
    && rm -f /etc/nginx/sites-enabled/default \
    && mkdir -p /usr/local/lib/vpanel/plugin-bins /etc/nginx/conf.d

COPY --from=agent-builder /usr/local/bin/vpanel-agent /usr/local/bin/vpanel-agent
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-nginx /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-nginx
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-docker /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-docker
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-postgres /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-postgres
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-backup /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-backup
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-mail /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mail
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-dns /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-dns
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-redis /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-redis
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-fail2ban /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-fail2ban
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-mariadb /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mariadb
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-php /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-php
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-uptime /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-uptime
COPY --from=agent-builder /usr/local/bin/vpanel-plugin-git-apps /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-git-apps
COPY deploy/docker/seed-sandbox.sh /usr/local/bin/seed-sandbox.sh
RUN chmod +x /usr/local/bin/seed-sandbox.sh \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-nginx \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-docker \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-postgres \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-backup \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mail \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-dns \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-redis \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-fail2ban \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-mariadb \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-php \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-uptime \
    /usr/local/lib/vpanel/plugin-bins/vpanel-plugin-git-apps \
    && /usr/local/bin/seed-sandbox.sh headless-agent

EXPOSE 80 9443
HEALTHCHECK --interval=5s --timeout=3s --start-period=5s --retries=6 \
    CMD curl -sf http://127.0.0.1:9443/api/v1/health || exit 1

ENTRYPOINT ["/usr/local/bin/vpanel-agent"]
