---
schema: 1
label: Cursor CLI
enabled: false
description: Cursor's coding agent in the terminal (cursor-agent)
category: ai
tags: [agents, editor]
website: https://cursor.com
docs: [https://cursor.com/docs/cli/overview, https://www.nixhub.io/packages/cursor-cli]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes: [cursor-agent]
source: { type: devbox, package: cursor-cli }
version: cursor-agent --version
---
# Cursor CLI

Installed from nixpkgs into your Devbox global profile (`devbox global add cursor-cli`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

This is Cursor's terminal agent, not the desktop editor. The editor ships as an AppImage/.deb
from cursor.com/download; installing the .deb needs sudo, so it isn't a core app.

The nixpkgs package is unfree (Devbox allows unfree packages). Its version is date-based,
so `check` compares nixhub dates. Settings live in `~/.cursor`.
