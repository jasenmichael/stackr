---
schema: 1
label: pnpm
enabled: false
description: Fast, disk-efficient Node.js package manager
category: runtime
tags: [javascript]
repo: https://github.com/pnpm/pnpm
website: https://pnpm.io
docs: [https://pnpm.io/installation#using-npm]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: pnpm }
source: { type: npm, package: "pnpm" }
purge: rm -rf "$HOME/.local/share/pnpm" "$HOME/.cache/pnpm"
---
# pnpm

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

`pnpm add -g` needs a global bin dir: run `pnpm setup` once, which adds `PNPM_HOME`
to your shell rc.
