---
schema: 1
label: Pi
enabled: false
description: Minimal, extensible terminal coding agent
category: ai
tags: [agents]
repo: https://github.com/earendil-works/pi
website: https://github.com/earendil-works/pi
docs: [https://github.com/earendil-works/pi/tree/main/packages/coding-agent#readme]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: pi }
source: { type: npm, package: "@earendil-works/pi-coding-agent" }
install: npm i -g --ignore-scripts "@earendil-works/pi-coding-agent${STACKR_PIN:+@$STACKR_PIN}"
purge: rm -rf "$HOME/.pi"
---
# Pi

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

The package moved from `@mariozechner/pi-coding-agent` (now deprecated) to
`@earendil-works/pi-coding-agent`. Installed with `--ignore-scripts`, as the
project's README recommends. Needs Node.js 22.19 or newer.

`--purge` deletes `~/.pi` (settings, sessions and extensions).
