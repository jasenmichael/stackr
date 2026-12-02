---
schema: 1
label: Docker
enabled: false
description: Docker Engine, CLI and Compose plugin (system service)
category: runtime
tags: [containers, system]
repo: https://github.com/moby/moby
website: https://www.docker.com
docs: [https://docs.docker.com/engine/install/, https://docs.docker.com/engine/install/linux-postinstall/]
platforms: [linux-x86_64, linux-aarch64]
exposes:
  - { kind: cli, name: docker }
source: { type: script }
version: docker --version
check: github:moby/moby
install: |
  # Download first, then run (a cut-off download never runs half a script).
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/i.sh" https://get.docker.com && sh "$tmp/i.sh"
update: |
  # Download first, then run (a cut-off download never runs half a script).
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/i.sh" https://get.docker.com && sh "$tmp/i.sh"
uninstall: |
  pkgs="docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin docker-ce-rootless-extras"
  if command -v apt-get >/dev/null; then sudo apt-get purge -y $pkgs
  elif command -v dnf >/dev/null; then sudo dnf remove -y $pkgs
  else echo "unsupported package manager; see https://docs.docker.com/engine/install/" >&2; exit 1; fi
purge: sudo rm -rf /var/lib/docker /var/lib/containerd
sudo: true
---
# Docker

**Needs sudo.** Docker Engine is a system daemon (`dockerd`, a systemd service), so it
can't be a user-level Nix package. This runs Docker's official convenience script
(`get.docker.com`), which adds Docker's apt/dnf repository and installs Engine,
the CLI, Buildx and the Compose plugin (`docker compose`). Linux only; on macOS
use Docker Desktop.

To run `docker` without sudo, add yourself to the `docker` group
(`sudo usermod -aG docker $USER`, then log in again). stackr doesn't do this for you:
membership in `docker` is equivalent to root.

`--purge` deletes `/var/lib/docker` and `/var/lib/containerd`: every image, container
and volume.
