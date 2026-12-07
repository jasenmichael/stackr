---
schema: 1
label: Codex CLI
enabled: false
description: OpenAI's coding agent CLI
category: ai
tags: [agents]
repo: https://github.com/openai/codex
website: https://developers.openai.com/codex/cli
docs: [https://developers.openai.com/codex/cli, https://github.com/openai/codex#installing-and-running-codex-cli]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: codex }
source: { type: npm, package: "@openai/codex" }
purge: rm -rf "$HOME/.codex"
---
# Codex CLI

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

The npm package ships the native Codex binary for your platform. `--purge` deletes
`~/.codex` (config, auth and sessions).
