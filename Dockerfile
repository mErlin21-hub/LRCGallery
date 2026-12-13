# Stage 1: Build static React 19 PWA
FROM node:22-alpine AS web-builder
WORKDIR /build/web
COPY web/package.json web/package-lock.json* ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# Stage 2: Rust dependency caching with cargo-chef
FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /build/server

FROM chef AS planner
COPY server/Cargo.toml server/Cargo.lock* ./
COPY server/src ./src
COPY server/migrations ./migrations
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS rust-builder
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
COPY --from=planner /build/server/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY server/Cargo.toml server/Cargo.lock* ./
COPY server/migrations ./migrations
COPY server/src ./src
RUN cargo build --release --bin lrcgallery-server

# Stage 3: Minimal runtime image (~45-60 MB)
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=rust-builder /build/server/target/release/lrcgallery-server /app/lrcgallery-server
COPY --from=web-builder /build/web/dist /app/web-dist

ENV LISTEN_ADDR=0.0.0.0:8090 \
    DB_PATH=/data/db/gallery.db \
    BACKUP_DIR=/data/db/backups \
    MEDIA_ROOT=/data/media \
    WEB_DIST_DIR=/app/web-dist \
    INGEST_WORKERS=2 \
    BACKUP_RETENTION_DAYS=14 \
    BACK_SYNC_ENABLED=false \
    RUST_LOG=lrcgallery_server=info,tower_http=info

EXPOSE 8090
VOLUME ["/data/db", "/data/media"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8090/api/v1/health || exit 1

ENTRYPOINT ["/app/lrcgallery-server"]
