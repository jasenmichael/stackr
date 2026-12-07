---
schema: 1
label: Claude Code
enabled: false
description: Anthropic's agentic coding CLI
category: ai
tags: [agents]
repo: https://github.com/anthropics/claude-code
website: https://claude.com/claude-code
docs: [https://docs.claude.com/en/docs/claude-code/setup]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: claude }
source: { type: npm, package: "@anthropic-ai/claude-code" }
purge: rm -rf "$HOME/.claude" "$HOME/.claude.json"
---
# Claude Code

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

Anthropic also offers a native installer (`curl -fsSL https://claude.ai/install.sh | bash`).
This app uses npm so stackr can version-check and update it like the other npm apps.

`--purge` deletes `~/.claude` and `~/.claude.json`, including settings, skills and
session history.
