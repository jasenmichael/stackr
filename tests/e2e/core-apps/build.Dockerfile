# Toolchain for the `build` service: a static musl stackr, like the release ships.
FROM rust:1-bookworm
RUN rustup target add "$(uname -m)-unknown-linux-musl" \
    && apt-get update && apt-get install -y --no-install-recommends musl-tools \
    && rm -rf /var/lib/apt/lists/*
