---
schema: 1
label: uv
enabled: false
description: Fast Python package and project manager
category: runtime
tags: [python]
repo: https://github.com/astral-sh/uv
website: https://docs.astral.sh/uv/
docs: [https://docs.astral.sh/uv/getting-started/installation/, https://www.nixhub.io/packages/uv]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: uv }
  - { kind: cli, name: uvx }
source: { type: nix, package: uv }
purge: rm -rf "$HOME/.cache/uv" "$HOME/.local/share/uv"
---
# uv

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#uv`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Tools installed with `uv tool install` land in `~/.local/bin`; interpreters uv downloads
live in `~/.local/share/uv`. `uv self update` doesn't apply to a Nix install.
