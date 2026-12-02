---
schema: 1
label: Deno
enabled: false
description: Secure JavaScript and TypeScript runtime
category: runtime
tags: [javascript, typescript]
repo: https://github.com/denoland/deno
website: https://deno.com
docs: [https://docs.deno.com/runtime/getting_started/installation/, https://www.nixhub.io/packages/deno]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: deno }
source: { type: nix, package: deno }
purge: rm -rf "$HOME/.cache/deno" "$HOME/.deno"
---
# Deno

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#deno`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

`deno upgrade` doesn't work on the read-only Nix store; use `stackr update deno`.
