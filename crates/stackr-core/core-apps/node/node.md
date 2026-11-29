---
schema: 1
label: Node.js
enabled: false
description: Node.js via devbox global, with a user-level npm prefix
category: runtime
tags: [javascript, devbox]
repo: https://github.com/nodejs/node
website: https://nodejs.org
docs: [https://www.jetify.com/docs/devbox/devbox-global/, https://nodejs.org/en/about/previous-releases, https://docs.npmjs.com/cli/configuring-npm/folders]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes: [node, npm]
source: { type: devbox, package: nodejs }
version: node --version
# Nix's default npm prefix is the read-only store. Global packages go to ~/.npm-global
# instead (kept if you already set a prefix outside /nix).
post_install: |
  case "$(npm config get prefix)" in /nix/*) npm config set prefix "$HOME/.npm-global" ;; esac
env:
  - export PATH="$HOME/.npm-global/bin:$PATH"
purge: rm -rf "$HOME/.npm"
---
# Node.js (via devbox global)

Installs Node.js from nixpkgs into your Devbox global profile (`devbox global add nodejs`).
It depends on `nix`, which needs sudo once to create `/nix`. Pin a version with
`stackr app pin node 24` (installs `nodejs@24`).

**Global npm packages:** the Nix store is read-only, so after installing, stackr sets
`npm config set prefix ~/.npm-global` (in `~/.npmrc`) unless you already use a prefix
outside `/nix`. `npm i -g` then needs no sudo, and its commands land in
`~/.npm-global/bin`, which stackr puts on PATH. The `claude-code`, `codex`, `gemini-cli`,
`pi`, `pnpm` and other npm apps rely on this. Uninstalling node leaves `~/.npmrc` and
your global packages alone.
