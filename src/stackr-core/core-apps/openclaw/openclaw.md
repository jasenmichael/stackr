---
schema: 1
label: OpenClaw
enabled: false
description: Open-source personal AI assistant with messaging integrations
category: ai
tags: [agents, assistant]
repo: https://github.com/openclaw/openclaw
website: https://openclaw.ai
docs: [https://docs.openclaw.ai/install/index.html]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: openclaw }
  - { kind: webui, service: gateway }
source: { type: npm, package: "openclaw" }
purge: rm -rf "$HOME/.openclaw"
services:
  - id: gateway
    label: OpenClaw Gateway
    type: webui
    start: openclaw gateway run --port 18789
    port: 18789
    url: http://127.0.0.1:18789/
---
# OpenClaw

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

This is the npm route from the official docs (`npm install -g openclaw@latest`). Needs
Node.js 24.16+ (or 26.1+). Afterwards run `openclaw onboard`; its
`--install-daemon` option sets up a background user service, which stackr doesn't do.

Only install from npm or github.com/openclaw/openclaw: look-alike domains exist.
`--purge` deletes `~/.openclaw`.
