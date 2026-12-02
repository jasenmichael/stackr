---
schema: 1
label: Node.js
enabled: false
description: Node.js via nix profile, with a user-level npm prefix
category: runtime
tags: [javascript]
repo: https://github.com/nodejs/node
website: https://nodejs.org
docs: [https://nodejs.org/en/about/previous-releases, https://docs.npmjs.com/cli/configuring-npm/folders, https://www.nixhub.io/packages/nodejs]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: node }
  - { kind: cli, name: npm }
source: { type: nix, package: nodejs }
version: node --version
# A pin (`stackr app pin node 24`) wins over STACKR_NODE_VERSION. The default is the
# current LTS major. Attr is nodejs_<major> (not nodejs@latest / floating alpha).
install: |
  v="${STACKR_PIN:-${STACKR_NODE_VERSION:-26}}"
  nix --extra-experimental-features "nix-command flakes" profile remove --regex "nodejs" || true
  nix --extra-experimental-features "nix-command flakes" profile install "nixpkgs#nodejs_$v"
update: |
  v="${STACKR_PIN:-${STACKR_NODE_VERSION:-26}}"
  nix --extra-experimental-features "nix-command flakes" profile remove --regex "nodejs" || true
  nix --extra-experimental-features "nix-command flakes" profile install "nixpkgs#nodejs_$v"
# Nix's default npm prefix is the read-only store. Global packages go to ~/.npm-global
# instead (kept if you already set a prefix outside /nix).
post_install: |
  case "$(npm config get prefix)" in /nix/*) npm config set prefix "$HOME/.npm-global" ;; esac
env:
  - export PATH="$HOME/.npm-global/bin:$PATH"
purge: rm -rf "$HOME/.npm"
---
# Node.js (via nix profile)

Installs Node.js from nixpkgs into your user Nix profile
(`nix profile install nixpkgs#nodejs_<major>`). It depends on `nix`, which needs
sudo once to create `/nix`.

**Version:** the default is Node 26, the current LTS line (`nodejs_26`, the newest 26.x in
nixpkgs; this default moves to the next LTS when it starts). Set `STACKR_NODE_VERSION`
(for example `STACKR_NODE_VERSION=22 stackr install node`) to install `nodejs_22` instead.
`stackr app pin node 24` does the same and takes precedence over the variable.

**Global npm packages:** the Nix store is read-only, so after installing, stackr sets
npm's prefix to `~/.npm-global` when it still points at `/nix`, and puts that bin dir on
PATH via `env:`.
