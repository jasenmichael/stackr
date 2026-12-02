---
schema: 1
label: Neovim
enabled: false
description: Hyperextensible Vim-based text editor
category: cli
tags: [editor]
repo: https://github.com/neovim/neovim
website: https://neovim.io
docs: [https://neovim.io/doc/, https://www.nixhub.io/packages/neovim]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: nvim }
source: { type: devbox, package: neovim }
version_regex: 'NVIM v(\d+\.\d+\.\d+)'
---
# Neovim

Installed from nixpkgs into your Devbox global profile (`devbox global add neovim`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Your config in `~/.config/nvim` is untouched.
