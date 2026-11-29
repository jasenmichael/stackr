---
schema: 1
label: Pi Pocket
enabled: false
description: Durable, multiplayer, mobile-first web app for Pi agents
category: ai
tags: [agents, pi]
repo: https://github.com/TannerMidd/pi-pocket
website: https://tannermidd.github.io/pi-pocket/
docs: [https://github.com/TannerMidd/pi-pocket#readme]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [node]
exposes: [pi-pocket]
source: { type: npm, package: "pi-pocket" }
---
# Pi Pocket

Installed as a global npm package with the `node` app's Node.js. The `node` app
sets npm's prefix to `~/.npm-global`, so the command lands in `~/.npm-global/bin` and no
sudo is needed.

An independent project (not by Earendil) built on Pi Durable; this is its documented
`npm install -g pi-pocket` route. Needs Node.js 22.19+. Desktop installers are on the
project's GitHub releases page.
