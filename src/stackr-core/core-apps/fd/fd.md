---
schema: 1
label: fd
enabled: false
description: Simple, fast alternative to find
category: cli
tags: [search]
repo: https://github.com/sharkdp/fd
website: https://github.com/sharkdp/fd
docs: [https://github.com/sharkdp/fd#how-to-use, https://www.nixhub.io/packages/fd]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: fd }
source: { type: nix, package: fd }
---
# fd

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#fd`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.
