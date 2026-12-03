---
schema: 1
label: ripgrep
enabled: false
description: Fast recursive search (rg)
category: cli
tags: [search]
repo: https://github.com/BurntSushi/ripgrep
website: https://github.com/BurntSushi/ripgrep
docs: [https://github.com/BurntSushi/ripgrep/blob/master/GUIDE.md, https://www.nixhub.io/packages/ripgrep]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: rg }
source: { type: nix, package: ripgrep }
---
# ripgrep

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#ripgrep`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.
