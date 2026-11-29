---
schema: 1
label: Bun
enabled: false
description: Fast all-in-one JavaScript runtime and toolkit
category: runtime
tags: [javascript]
repo: https://github.com/oven-sh/bun
website: https://bun.sh
docs: [https://bun.sh/docs/installation]
exposes: [bun]
source: { type: script }
version: bun --version
check: github:oven-sh/bun
install: curl -fsSL https://bun.sh/install | bash
update: bun upgrade
uninstall: rm -rf "$HOME/.bun"
purge: rm -rf "$HOME/.cache/.bun"
---
# Bun

The official installer puts Bun in `~/.bun/bin` and adds it to your shell rc.
It needs `unzip`. Uninstalling leaves the rc lines in place.
