# syntax=docker/dockerfile:1

# Build the Rust V2 single binary, then run it on a minimal runtime image.
FROM rust:1-slim-bookworm AS build
WORKDIR /app

RUN apt-get update \
  && apt-get install -y --no-install-recommends pkg-config \
  && rm -rf /var/lib/apt/lists/*

COPY rust-v2/Cargo.toml rust-v2/Cargo.lock ./
COPY rust-v2/crates ./crates
RUN cargo build --locked --release -p aquapilot-cli \
  && strip target/release/aquapilot-v2

# --- runtime ---------------------------------------------------------------
FROM debian:bookworm-slim
WORKDIR /app
ENV RUST_LOG=info

RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 10001 --home-dir /app aquapilot \
  && mkdir -p /data \
  && chown -R aquapilot:aquapilot /data

COPY --from=build /app/target/release/aquapilot-v2 /usr/local/bin/aquapilot-v2
VOLUME ["/data"]
USER aquapilot
EXPOSE 5173

HEALTHCHECK --interval=30s --timeout=3s --start-period=20s --retries=3 \
  CMD curl -fsS http://127.0.0.1:5173/api/health | grep -q '"ok":true' || exit 1

CMD ["aquapilot-v2", "serve", "--bind", "0.0.0.0:5173", "--db", "/data/aquapilot.sqlite", "--queue-capacity", "32"]