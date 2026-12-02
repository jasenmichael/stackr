---
schema: 1
label: GitHub CLI
enabled: false
description: GitHub on the command line
category: cli
tags: [git, github]
repo: https://github.com/cli/cli
website: https://cli.github.com
docs: [https://cli.github.com/manual/, https://www.nixhub.io/packages/gh]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: gh }
source: { type: nix, package: gh }
purge: rm -rf "$HOME/.config/gh"
---
# GitHub CLI

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#gh`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Run `gh auth login` afterwards.
