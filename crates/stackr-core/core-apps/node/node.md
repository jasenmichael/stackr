---
schema: 1
label: Node.js
enabled: false
description: Node.js LTS via fnm (user-level, so `npm -g` stays in $HOME)
category: runtime
tags: [javascript, fnm]
repo: https://github.com/Schniz/fnm
website: https://nodejs.org
docs: [https://github.com/Schniz/fnm#installation]
exposes: [fnm, node, npm]
source: { type: script }
version: node --version
install: |
  # Official fnm installer (needs curl + unzip). It adds fnm to your shell rc.
  FNM_DIR="$HOME/.local/share/fnm"
  curl -fsSL https://fnm.vercel.app/install | bash -s -- --install-dir "$FNM_DIR"
  "$FNM_DIR/fnm" install --lts
  "$FNM_DIR/fnm" default "$("$FNM_DIR/fnm" list | grep -o 'v[0-9][0-9.]*' | tail -n 1)"
update: |
  fnm install --lts
  fnm default "$(fnm list | grep -o 'v[0-9][0-9.]*' | tail -n 1)"
uninstall: rm -rf "$HOME/.local/share/fnm"
purge: rm -rf "$HOME/.npm" "$HOME/.local/state/fnm_multishells"
---
# Node.js (via fnm)

Installs [fnm](https://github.com/Schniz/fnm) into `~/.local/share/fnm`, then the
current Node.js LTS, and makes it fnm's default. Global npm packages
(`npm i -g …`) live inside the fnm node version directory, so they stay in `$HOME`.

The fnm installer appends an `fnm env` block to your shell rc. Uninstalling removes
fnm and every Node version it installed, but leaves that rc block in place — delete
it by hand.
