# Core-apps E2E image: the base OS and a `dev` user, nothing else. stackr and every app
# live in the bind-mounted /home/dev and /nix (see compose.yml), so rebuilding this image
# keeps them. Driven by run.sh.
ARG BASE=debian:bookworm
FROM ${BASE}
ARG E2E_UID=1000
ARG E2E_GID=1000
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git unzip xz-utils sudo \
    && rm -rf /var/lib/apt/lists/*
# Same uid/gid as the host user, so the bind-mounted dirs stay writable on both sides.
# Ubuntu images ship a `ubuntu` user with uid 1000.
RUN (userdel -r ubuntu 2>/dev/null || true) \
    && groupadd -g "$E2E_GID" dev \
    && useradd -m -u "$E2E_UID" -g "$E2E_GID" -s /bin/bash dev \
    && echo 'dev ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/dev
USER dev
# $USER stays unset, like most images: the nix app's env.sh line sets it.
ENV HOME=/home/dev SHELL=/bin/bash
WORKDIR /home/dev
CMD ["sleep", "infinity"]
