---
schema: 1
label: Bun
enabled: false
description: Fast all-in-one JavaScript runtime, bundler and package manager
category: runtime
tags: [javascript]
repo: https://github.com/oven-sh/bun
website: https://bun.sh
docs: [https://bun.sh/docs/installation, https://www.nixhub.io/packages/bun]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: bun }
  - { kind: cli, name: bunx }
source: { type: nix, package: bun }
purge: rm -rf "$HOME/.bun" "$HOME/.cache/.bun"
---
# Bun

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#bun`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

nixpkgs trails Bun's own releases by a little. `bun upgrade` doesn't work on the
read-only Nix store; use `stackr update bun`.
