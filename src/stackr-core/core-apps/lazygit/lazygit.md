---
schema: 1
label: lazygit
enabled: false
description: Terminal UI for git
category: cli
tags: [git]
repo: https://github.com/jesseduffield/lazygit
website: https://github.com/jesseduffield/lazygit
docs: [https://github.com/jesseduffield/lazygit/tree/master/docs, https://www.nixhub.io/packages/lazygit]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: lazygit }
source: { type: nix, package: lazygit }
version_regex: 'version=(\d+\.\d+\.\d+)'
---
# lazygit

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#lazygit`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Needs `git` on PATH at runtime.
