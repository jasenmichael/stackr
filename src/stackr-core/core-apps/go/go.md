---
schema: 1
label: Go
enabled: false
description: Go toolchain
category: runtime
tags: [go]
repo: https://github.com/golang/go
website: https://go.dev
docs: [https://go.dev/doc/install, https://www.nixhub.io/packages/go]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: go }
  - { kind: cli, name: gofmt }
source: { type: nix, package: go }
version: go version
purge: if [ -d "$HOME/go/pkg/mod" ]; then chmod -R u+w "$HOME/go/pkg/mod"; rm -rf "$HOME/go/pkg/mod"; fi; rm -rf "$HOME/.cache/go-build"
---
# Go

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#go`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

`go install` puts binaries in `~/go/bin` (add it to PATH yourself). `--purge` removes the
module and build caches, not your `~/go` sources.
