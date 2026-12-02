---
schema: 1
label: just
enabled: false
description: Command runner for project-specific tasks
category: cli
tags: [build]
repo: https://github.com/casey/just
website: https://just.systems
docs: [https://just.systems/man/en/, https://www.nixhub.io/packages/just]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: just }
source: { type: devbox, package: just }
---
# just

Installed from nixpkgs into your Devbox global profile (`devbox global add just`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.
