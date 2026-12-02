---
schema: 1
label: direnv
enabled: false
description: Load and unload environment variables per directory
category: cli
tags: [shell]
repo: https://github.com/direnv/direnv
website: https://direnv.net
docs: [https://direnv.net/docs/hook.html, https://www.nixhub.io/packages/direnv]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: direnv }
source: { type: nix, package: direnv }
version: direnv version
---
# direnv

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#direnv`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

direnv only works once hooked into your shell: add `eval "$(direnv hook bash)"` to
`~/.bashrc` (or the zsh/fish equivalent). stackr doesn't edit your rc for this.
