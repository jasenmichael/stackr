---
schema: 1
label: Rust
enabled: false
description: Rust toolchain via rustup (stable)
category: runtime
tags: [rust, rustup]
repo: https://github.com/rust-lang/rustup
website: https://www.rust-lang.org
docs: [https://rust-lang.github.io/rustup/installation/index.html]
exposes: [rustup, cargo, rustc]
source: { type: script }
version: rustc --version
check: github:rust-lang/rust
install: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
update: rustup update stable
uninstall: rustup self uninstall -y
---
# Rust

Installs rustup and the stable toolchain into `~/.rustup` and `~/.cargo`. rustup
adds `. "$HOME/.cargo/env"` to your shell profile, which is how `cargo` reaches
PATH — stackr's fresh-shell PATH refresh picks it up in the same run, so
`ripgrep` (a cargo app) can install right after.

`rustup self uninstall` removes the toolchains, `~/.cargo` (including binaries
installed with `cargo install`) and the profile lines.
