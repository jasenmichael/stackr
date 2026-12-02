---
schema: 1
label: tmux
enabled: false
description: Terminal multiplexer
category: cli
tags: [terminal]
repo: https://github.com/tmux/tmux
website: https://github.com/tmux/tmux/wiki
docs: [https://github.com/tmux/tmux/wiki, https://www.nixhub.io/packages/tmux]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: tmux }
source: { type: devbox, package: tmux }
version: tmux -V
---
# tmux

Installed from nixpkgs into your Devbox global profile (`devbox global add tmux`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.
