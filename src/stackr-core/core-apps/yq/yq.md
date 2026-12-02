---
schema: 1
label: yq
enabled: false
description: YAML, JSON, XML and TOML processor (mikefarah/yq)
category: cli
tags: [yaml, json]
repo: https://github.com/mikefarah/yq
website: https://mikefarah.gitbook.io/yq
docs: [https://mikefarah.gitbook.io/yq, https://www.nixhub.io/packages/yq-go]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: yq }
source: { type: nix, package: yq-go }
---
# yq

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#yq-go`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

The nixpkgs package is `yq-go`, the Go yq by Mike Farah (not the Python `yq` jq wrapper).
