FROM node:24-bookworm-slim AS console

WORKDIR /ui

COPY ui/package.json ui/package-lock.json ./
RUN npm ci --no-fund --no-audit

COPY ui/ ./
RUN npm run build

FROM rust:1.98-slim-bookworm AS build

WORKDIR /src

COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
COPY src ./src
COPY tests ./tests
COPY migrations ./migrations

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release \
    && install -Dm755 target/release/blackbox_trage /out/blackbox_trage

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --system --uid 10001 --home-dir /app --shell /usr/sbin/nologin blackbox

COPY --from=build /out/blackbox_trage /usr/local/bin/blackbox_trage
COPY --from=console /ui/dist /app/ui/dist

ENV BLACKBOX_HOME=/app \
    TZ=Asia/Kolkata

WORKDIR /app
RUN mkdir -p /app/data && chown -R blackbox:blackbox /app

USER blackbox

ENTRYPOINT ["/usr/local/bin/blackbox_trage"]
