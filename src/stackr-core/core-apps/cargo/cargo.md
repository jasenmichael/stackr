---
schema: 1
label: Cargo
enabled: false
description: Rust package manager and build tool (stable toolchain via rustup)
category: runtime
tags: [rust]
repo: https://github.com/rust-lang/cargo
website: https://www.rust-lang.org
docs: [https://doc.rust-lang.org/cargo/getting-started/installation.html, https://rust-lang.github.io/rustup/concepts/toolchains.html]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
depends: [rustup]
exposes:
  - { kind: cli, name: cargo }
  - { kind: cli, name: rustc }
  - { kind: cli, name: rustdoc }
  - { kind: cli, name: rustfmt }
  - { kind: cli, name: cargo-fmt }
  - { kind: cli, name: cargo-clippy }
  - { kind: cli, name: clippy-driver }
source: { type: script }
version: cargo --version
check: github:rust-lang/rust
install: |
  rustup toolchain install stable --profile default
  rustup default stable
update: rustup update stable
uninstall: rustup toolchain uninstall stable
---
# Cargo

Installs the stable Rust toolchain (default profile: cargo, rustc, rustdoc,
rustfmt, clippy) with rustup and makes it the default. Depends on `rustup`.

`exposes` lists those CLIs. rustup also drops **proxies** for them on PATH before
any toolchain exists, so the installed probe still requires PATH **and** a
successful `cargo --version` (proxy alone is not enough).

Uninstalling removes the stable toolchain only. Crates installed with
`cargo install` stay in `~/.cargo/bin` until you uninstall `rustup`.
