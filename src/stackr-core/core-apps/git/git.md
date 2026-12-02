---
schema: 1
label: Git
enabled: false
description: Distributed version control
category: cli
tags: [vcs]
repo: https://github.com/git/git
website: https://git-scm.com
docs: [https://git-scm.com/doc, https://www.nixhub.io/packages/git]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: git }
source: { type: nix, package: git }
---
# Git

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#git`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Most systems already have git; then stackr sees it as installed and skips this.
nixhub tracks git's latest release, so `check` works even though git has no GitHub releases.
