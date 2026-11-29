# E2E with the REAL core apps (needs network). Not run automatically.
#   e2e/core-apps/run.sh debian:bookworm
#   e2e/core-apps/run.sh ubuntu:24.04
ARG BASE=debian:bookworm
FROM rust:1-bookworm AS build
RUN rustup target add "$(uname -m)-unknown-linux-musl" && apt-get update && apt-get install -y musl-tools
WORKDIR /src
COPY . .
# Static musl build: the same kind of binary the release ships.
# Cache mounts keep crates and build output between runs: a code change recompiles stackr only.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    t="$(uname -m)-unknown-linux-musl" && cargo build --release --locked -p stackr --target "$t" \
    && cp "target/$t/release/stackr" /stackr

FROM ${BASE}
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git unzip xz-utils sudo \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /stackr /usr/local/bin/stackr
RUN useradd -m -s /bin/bash dev && echo 'dev ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/dev
USER dev
# $USER stays unset, like most images: the nix app's env.sh line sets it.
ENV HOME=/home/dev SHELL=/bin/bash
RUN echo 'export PATH="$HOME/.local/bin:$PATH"' >> /home/dev/.profile
COPY e2e/core-apps/e2e.sh /opt/e2e.sh
CMD ["bash", "/opt/e2e.sh", "install"]
