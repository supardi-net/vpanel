# ==============================================================================
# vPanel Multi-Stage Dockerfile (Control Plane `vpaneld` + Headless `vpanel-agent`)
# Builds 100% reproducibly on Debian Bookworm with zero host glibc dependency.
# ==============================================================================

# ---------- Stage 1: Build SvelteKit Static SPA (only needed for Control Plane) ----------
FROM node:22-bookworm-slim AS web-builder
WORKDIR /src/web
RUN corepack enable && corepack prepare pnpm@10 --activate
COPY web/package.json ./
RUN pnpm install
COPY web/ ./
RUN pnpm build

# ---------- Stage 2A: Build Headless Target Agent (`vpanel-agent`, 0 KB WebUI) ----------
FROM rust:1-bookworm AS agent-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN --mount=type=cache,id=vpanel-cargo-reg,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=vpanel-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=vpanel-target-agent,target=/src/target,sharing=locked \
    cargo build --release --bin vpanel-agent && \
    cp /src/target/release/vpanel-agent /usr/local/bin/vpanel-agent

# ---------- Stage 2B: Build Control Plane (`vpaneld` + Embedded WebUI) ----------
FROM rust:1-bookworm AS control-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY --from=web-builder /src/web/build ./web/build
RUN --mount=type=cache,id=vpanel-cargo-reg,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=vpanel-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=vpanel-target-control,target=/src/target,sharing=locked \
    cargo build --release --bin vpaneld && \
    cp /src/target/release/vpaneld /usr/local/bin/vpaneld

# ---------- Stage 3A: Control Plane Sandbox Image (`vpaneld` + Embedded WebUI) ----------
FROM debian:bookworm-slim AS control-plane
RUN apt-get update && apt-get install -y --no-install-recommends \
    bash \
    ca-certificates \
    cron \
    curl \
    iproute2 \
    nano \
    procps \
    ufw \
    && rm -rf /var/lib/apt/lists/*

COPY --from=control-builder /usr/local/bin/vpaneld /usr/local/bin/vpaneld
COPY deploy/docker/seed-sandbox.sh /usr/local/bin/seed-sandbox.sh
RUN chmod +x /usr/local/bin/seed-sandbox.sh && /usr/local/bin/seed-sandbox.sh control-plane

EXPOSE 8443 2083
HEALTHCHECK --interval=5s --timeout=3s --start-period=5s --retries=6 \
    CMD curl -sf http://127.0.0.1:8443/api/v1/health || exit 1

ENTRYPOINT ["/usr/local/bin/vpaneld"]

# ---------- Stage 3B: Headless Target VPS Agent Image (`vpanel-agent`, 0 KB WebUI) ----------
FROM debian:bookworm-slim AS headless-agent
RUN apt-get update && apt-get install -y --no-install-recommends \
    bash \
    ca-certificates \
    cron \
    curl \
    iproute2 \
    procps \
    ufw \
    && rm -rf /var/lib/apt/lists/*

COPY --from=agent-builder /usr/local/bin/vpanel-agent /usr/local/bin/vpanel-agent
COPY deploy/docker/seed-sandbox.sh /usr/local/bin/seed-sandbox.sh
RUN chmod +x /usr/local/bin/seed-sandbox.sh && /usr/local/bin/seed-sandbox.sh headless-agent

EXPOSE 9443
HEALTHCHECK --interval=5s --timeout=3s --start-period=5s --retries=6 \
    CMD curl -sf http://127.0.0.1:9443/api/v1/health || exit 1

ENTRYPOINT ["/usr/local/bin/vpanel-agent"]
