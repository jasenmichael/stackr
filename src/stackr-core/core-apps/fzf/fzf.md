---
schema: 1
label: fzf
enabled: false
description: Command-line fuzzy finder
category: cli
tags: [search]
repo: https://github.com/junegunn/fzf
website: https://junegunn.github.io/fzf/
docs: [https://junegunn.github.io/fzf/, https://www.nixhub.io/packages/fzf]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: fzf }
source: { type: nix, package: fzf }
---
# fzf

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#fzf`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Shell key bindings are opt-in: add `eval "$(fzf --bash)"` to `~/.bashrc`
(or `source <(fzf --zsh)` to `~/.zshrc`).
