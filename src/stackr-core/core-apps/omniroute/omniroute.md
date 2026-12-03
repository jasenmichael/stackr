---
schema: 1
label: OmniRoute
enabled: false
description: Local OpenAI-compatible AI gateway with provider fallback
category: ai
tags: [agents, gateway]
repo: https://github.com/cheaper-inference/OmniRoute
website: https://omniroute.online
docs: [https://github.com/cheaper-inference/OmniRoute#readme]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes:
  - { kind: cli, name: omniroute }
  - { kind: webui, service: default }
source: { type: npm, package: "omniroute" }
purge: rm -rf "$HOME/.omniroute"
services:
  - id: default
    label: OmniRoute Dashboard
    type: webui
    start: omniroute serve
    port: 20128
    url: http://127.0.0.1:20128/
---
# OmniRoute

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

The npm package is published from github.com/cheaper-inference/OmniRoute (formerly
`diegosouzapw/OmniRoute`). Run `omniroute`; the dashboard and API listen on
`http://localhost:20128`. Needs Node.js 22.22+ or 24+.

It's a server that holds provider API keys. Keep it on localhost unless you've read
the project's security notes. `--purge` deletes `~/.omniroute`.
