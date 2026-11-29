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
exposes: [rustup]
source: { type: devbox, package: rustup }
version: rustup --version
version_regex: 'rustup (\d+\.\d+\.\d+)'
purge: rm -rf "$HOME/.rustup" "$HOME/.cargo"
---
# rustup

Installed from nixpkgs into your Devbox global profile (`devbox global add rustup`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Installs only the rustup binary (with its `cargo`/`rustc` proxies). Toolchains live in
`~/.rustup`, so they persist with `$HOME`. Enable `cargo` for the stable toolchain.

`rustup self update` / `self uninstall` don't apply to a Nix install; stackr uses
`devbox global update/rm`. `--purge` deletes `~/.rustup` and `~/.cargo` (every toolchain,
and binaries from `cargo install`).
