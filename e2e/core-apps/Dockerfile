# E2E with the REAL core apps (needs network). Not run automatically.
#   e2e/core-apps/run.sh debian:bookworm
#   e2e/core-apps/run.sh ubuntu:24.04
ARG BASE=debian:bookworm
FROM rust:1-bookworm AS build
RUN rustup target add "$(uname -m)-unknown-linux-musl" && apt-get update && apt-get install -y musl-tools
WORKDIR /src
COPY . .
# Static musl build: the same kind of binary the release ships.
RUN t="$(uname -m)-unknown-linux-musl" && cargo build --release --locked -p stackr-cli --target "$t" \
    && cp "target/$t/release/stackr" /stackr

FROM ${BASE}
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git unzip xz-utils build-essential sudo \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /stackr /usr/local/bin/stackr
RUN useradd -m -s /bin/bash dev && echo 'dev ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/dev
USER dev
ENV HOME=/home/dev SHELL=/bin/bash
RUN echo 'export PATH="$HOME/.local/bin:$PATH"' >> /home/dev/.profile
COPY --chown=dev:dev e2e/core-apps/e2e.sh /home/dev/e2e.sh
CMD ["bash", "/home/dev/e2e.sh"]
