---
schema: 1
label: Python
enabled: false
description: Python 3 interpreter
category: runtime
tags: [python]
repo: https://github.com/python/cpython
website: https://www.python.org
docs: [https://docs.python.org/3/, https://www.nixhub.io/packages/python313]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: python3 }
  - { kind: cli, name: python }
source: { type: nix, package: python313 }
version: python3 --version
---
# Python

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#python313`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

The package is `python313` (Python 3.13). To change it, edit `source.package` (e.g.
`python314`). `exposes` includes `python` as well as `python3`, so a system
`/usr/bin/python3` alone doesn't count as installed.

For per-project interpreters and virtualenvs, use `uv` (`uv venv`, `uv python install`).
`pip install --user` into the Nix interpreter isn't supported; use `uv tool install` or a venv.
