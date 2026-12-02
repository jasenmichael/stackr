---
schema: 1
label: OpenCode
enabled: false
description: Open-source terminal coding agent
category: ai
tags: [agents]
repo: https://github.com/anomalyco/opencode
website: https://opencode.ai
docs: [https://opencode.ai/docs/]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: opencode }
  - { kind: webui, service: default }
source: { type: npm, package: opencode-ai }
purge: rm -rf "$HOME/.local/share/opencode" "$HOME/.cache/opencode"
services:
  - id: default
    label: OpenCode Web UI
    type: webui
    start: opencode serve --hostname 127.0.0.1 --port 4096
    port: 4096
    url: http://127.0.0.1:4096/
---
# OpenCode

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

`opencode-ai` is the project's official npm package. It ships the native binary for your
platform, so Node.js is only used to install it.
