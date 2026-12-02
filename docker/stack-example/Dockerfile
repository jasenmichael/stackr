# Docker E2E example: a project ships its own stack and installs it at build time.
# Build from the repo root:
#   docker build -f docker/stack-example/Dockerfile --ignorefile docker/.dockerignore -t stackr-stack-example .
#   docker run --rm stackr-stack-example
#
# Stage 1 builds stackr from this checkout. A real project would install a
# release binary instead (see docs/docker.md).
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/build/stackr \
    cargo build --release --locked --manifest-path src/Cargo.toml -p stackr-cli \
    && cp build/stackr/release/stackr /stackr

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /stackr /usr/local/bin/stackr

# stackr is user-level: run as a normal user with a real $HOME.
RUN useradd -m -s /bin/bash dev
USER dev
ENV HOME=/home/dev \
    STACKR_DIR=/home/dev/.stackr \
    SHELL=/bin/bash
# ~/.local/bin must be on PATH in a *login* shell, because that's what stackr's
# PATH refresh sees (and what users get in `docker run -it … bash -l`).
RUN echo 'export PATH="$HOME/.local/bin:$PATH"' >> /home/dev/.profile
ENV PATH=/home/dev/.local/bin:$PATH

# 1. The stack in its own layer: later layers rebuild only when the stack changes.
# Fixture data stays under tests/e2e/; only the Dockerfile lives in docker/.
COPY --chown=dev:dev tests/e2e/stack-example/stack /home/dev/stack

# 2. Add, enable (manifest default + deps) and install, non-interactively.
#    Cached until the stack layer above changes.
RUN stackr stack add /home/dev/stack --enable default --install --yes

# 3. Verify at build time: doctor reports nothing, both tools run.
RUN stackr doctor && stackr list && hello-stackr && greeter-stackr

CMD ["bash", "-lc", "stackr list && greeter-stackr"]
