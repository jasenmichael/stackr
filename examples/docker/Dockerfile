# Sample image: install stackr, then a local stack. See docs/docker.md.
# Build from the repo root:
#   docker build -f examples/docker/Dockerfile -t stackr-example .
# For a fuller fixture (no network beyond the build), see tests/e2e/stack-example/.

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git unzip xz-utils sudo \
    && rm -rf /var/lib/apt/lists/*

# Normal user with a real HOME. Pre-create /nix so single-user Nix needs no sudo.
RUN useradd -m -s /bin/bash dev && mkdir -m 0755 /nix && chown dev /nix
USER dev
ENV HOME=/home/dev STACKR_DIR=/home/dev/.stackr SHELL=/bin/bash

ARG STACKR_VERSION=latest
RUN curl -fsSL https://jasenmichael.github.io/stackr/install.sh \
    | STACKR_VERSION="$STACKR_VERSION" sh \
 && echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.profile
ENV PATH=/home/dev/.local/bin:$PATH

# Optional: COPY a stack dir and run:
#   stackr stack add /home/dev/stack --enable default --install --yes
WORKDIR /home/dev
CMD ["bash", "-l"]
