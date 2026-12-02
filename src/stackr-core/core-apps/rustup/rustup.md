---
schema: 1
label: rustup
enabled: false
description: Rust toolchain installer and manager
category: runtime
tags: [rust]
repo: https://github.com/rust-lang/rustup
website: https://rustup.rs
docs: [https://rust-lang.github.io/rustup/, https://www.nixhub.io/packages/rustup]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: rustup }
source: { type: devbox, package: rustup }
version: rustup --version
version_regex: 'rustup (\d+\.\d+\.\d+)'
# nixpkgs' rustup brings a Devbox plugin that sets RUSTUP_HOME to Devbox's virtenv in
# shells only. stackr's own steps use the default ~/.rustup, so pin that in every shell.
# Binaries from `cargo install` land in ~/.cargo/bin (appended, after Devbox's profile).
env:
  - export RUSTUP_HOME="$HOME/.rustup"
  - case ":$PATH:" in *":$HOME/.cargo/bin:"*) ;; *) export PATH="$PATH:$HOME/.cargo/bin" ;; esac
purge: rm -rf "$HOME/.rustup" "$HOME/.cargo"
---
# rustup

Installed from nixpkgs into your Devbox global profile (`devbox global add rustup`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Installs only the rustup binary (with its `cargo`/`rustc` proxies). Toolchains live in
`~/.rustup` (stackr sets `RUSTUP_HOME`, overriding the Devbox plugin's virtenv path), so
they persist with `$HOME`. Commands from `cargo install` go to `~/.cargo/bin`, which stackr
adds to the end of PATH. Enable `cargo` for the stable toolchain.

`rustup self update` / `self uninstall` don't apply to a Nix install; stackr uses
`devbox global update/rm`. `--purge` deletes `~/.rustup` and `~/.cargo` (every toolchain,
and binaries from `cargo install`).
