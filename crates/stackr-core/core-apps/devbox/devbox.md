---
schema: 1
label: Devbox
enabled: false
description: Isolated dev shells powered by Nix
category: cli
tags: [nix]
repo: https://github.com/jetify-com/devbox
website: https://www.jetify.com/devbox
docs: [https://www.jetify.com/docs/devbox/installing-devbox/]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes: [devbox]
# User-level install, no sudo: the official release binary goes into ~/.local/bin.
# (The get.jetify.com script hard-codes /usr/local/bin and calls sudo internally.)
source:
  type: github-release
  repo: jetify-com/devbox
  asset:
    linux-x86_64: "devbox_*_linux_amd64.tar.gz"
    linux-aarch64: "devbox_*_linux_arm64.tar.gz"
    macos-x86_64: "devbox_*_darwin_amd64.tar.gz"
    macos-aarch64: "devbox_*_darwin_arm64.tar.gz"
  bin: devbox
version: devbox version
purge: rm -rf "$HOME/.cache/devbox" "$HOME/.local/share/devbox"
---
# Devbox

Installed from Devbox's official GitHub release into `~/.local/bin/devbox`, as
your user, with no sudo. `~/.local/bin` has to be on your PATH. If it isn't,
`stackr doctor` reports devbox as not installed.

Jetify's documented script (`curl -fsSL https://get.jetify.com/devbox | bash`)
also works when run as a non-root user, but it writes to `/usr/local/bin` and
asks for sudo partway through. stackr avoids that.

Every `source: devbox` app (and `node`) depends on this app and on `nix`. Install
`nix` first, so Devbox uses that single-user Nix instead of running its own
multi-user nix-installer (see the `nix` app).

Uninstalling Devbox doesn't remove Nix or your global profile
(`~/.local/share/devbox/global`).
