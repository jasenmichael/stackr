---
schema: 1
label: Hermes Agent
enabled: false
description: Nous Research's self-improving AI agent (CLI)
category: ai
tags: [agents]
repo: https://github.com/NousResearch/hermes-agent
website: https://hermes-agent.nousresearch.com
docs: [https://hermes-agent.nousresearch.com/docs/getting-started/installation, https://hermes-agent.nousresearch.com/docs]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: hermes }
source: { type: script }
version: hermes --version
check: github:NousResearch/hermes-agent
install: |
  # Download first, then run (a cut-off download never runs half a script).
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/i.sh" https://hermes-agent.nousresearch.com/install.sh && bash "$tmp/i.sh" --non-interactive
update: hermes update
uninstall: hermes uninstall --yes
purge: rm -rf "$HOME/.hermes"
---
# Hermes Agent

Hermes isn't in nixpkgs, and the npm package named `hermes-agent` is an
unofficial bridge, so this uses Nous Research's official installer with
`--non-interactive`. It installs into `~/.hermes/hermes-agent` (with its own uv and
Python) and puts `hermes`, `hermes-agent` and `hermes-acp` in `~/.local/bin`.

No sudo in normal use. On Linux, if `libatomic1` is missing and a terminal is
attached, the installer may ask for sudo once to install it. Install `libatomic1`
beforehand to avoid that.

Afterwards run `hermes setup`. `hermes uninstall --yes` keeps your config and data;
`--purge` deletes `~/.hermes`.
