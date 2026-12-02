---
schema: 1
label: SOPS
enabled: false
description: Editor for encrypted secrets files (YAML, JSON, ENV, INI)
category: cli
tags: [security, secrets]
repo: https://github.com/getsops/sops
website: https://getsops.io
docs: [https://getsops.io/docs/, https://www.nixhub.io/packages/sops]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: sops }
source: { type: devbox, package: sops }
---
# SOPS

Installed from nixpkgs into your Devbox global profile (`devbox global add sops`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Pairs well with `age` for keys.
