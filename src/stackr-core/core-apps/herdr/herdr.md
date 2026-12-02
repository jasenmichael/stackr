---
schema: 1
label: herdr
enabled: false
description: Terminal workspace manager for AI coding agents
category: ai
tags: [agents, terminal]
repo: https://github.com/herdrdev/herdr
website: https://herdr.dev
docs: [https://herdr.dev/docs/, https://www.nixhub.io/packages/herdr]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: herdr }
source: { type: nix, package: herdr }
---
# herdr

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#herdr`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

The project lists Nix as an official install channel, alongside its `herdr.dev/install.sh`.
