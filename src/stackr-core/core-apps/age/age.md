---
schema: 1
label: age
enabled: false
description: Simple, modern file encryption
category: cli
tags: [security, encryption]
repo: https://github.com/FiloSottile/age
website: https://age-encryption.org
docs: [https://github.com/FiloSottile/age#readme, https://www.nixhub.io/packages/age]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: age }
  - { kind: cli, name: age-keygen }
source: { type: nix, package: age }
---
# age

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#age`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.
