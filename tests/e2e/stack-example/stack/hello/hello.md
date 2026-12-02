---
schema: 1
label: hello
enabled: false
description: Fixture tool that installs into ~/.local/bin
exposes:
  - { kind: cli, name: hello-stackr }
source: { type: script }
version: hello-stackr --version
install: ./install.sh
uninstall: rm -f "$HOME/.local/bin/hello-stackr"
---
# hello

Fixture app for the Docker example. Its install script writes a tiny script to
`~/.local/bin`, a user-level location that persists with `$HOME`.
