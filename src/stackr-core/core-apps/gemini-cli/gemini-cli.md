---
schema: 1
label: Gemini CLI
enabled: false
description: Google's Gemini coding agent CLI
category: ai
tags: [agents]
repo: https://github.com/google-gemini/gemini-cli
website: https://geminicli.com
docs: [https://github.com/google-gemini/gemini-cli#-installation]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: gemini }
source: { type: npm, package: "@google/gemini-cli" }
purge: rm -rf "$HOME/.gemini"
---
# Gemini CLI

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

`--purge` deletes `~/.gemini` (settings, auth and history).
