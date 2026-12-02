---
schema: 1
label: Paperclip
enabled: false
description: Open-source control plane for teams of AI agents
category: ai
tags: [agents]
repo: https://github.com/paperclipai/paperclip
website: https://paperclip.ing
docs: [https://github.com/paperclipai/paperclip#quickstart]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: paperclipai }
  - { kind: webui, service: default }
source: { type: npm, package: "paperclipai" }
services:
  - id: default
    label: Paperclip
    type: webui
    start: paperclipai run
    port: 3100
    url: http://127.0.0.1:3100/
---
# Paperclip

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

The official quickstart is `npx paperclipai onboard --yes`. This app installs the same
`paperclipai` CLI globally, so run `paperclipai onboard --yes`. It starts a local server
with an embedded PostgreSQL on `http://127.0.0.1:3100`. Needs Node.js 24.11+.

No `purge`: the data directory depends on `PAPERCLIP_HOME` and the onboarding choices,
so remove it by hand.
