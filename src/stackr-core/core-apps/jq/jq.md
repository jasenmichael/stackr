---
schema: 1
label: jq
enabled: false
description: Command-line JSON processor
category: cli
tags: [json]
repo: https://github.com/jqlang/jq
website: https://jqlang.org
docs: [https://jqlang.org/manual/, https://www.nixhub.io/packages/jq]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: jq }
source: { type: devbox, package: jq }
---
# jq

Installed from nixpkgs into your Devbox global profile (`devbox global add jq`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.
