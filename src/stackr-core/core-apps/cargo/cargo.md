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
# No `exposes`: rustup always installs a `cargo` proxy, even with no toolchain.
# Installed = `cargo --version` succeeds, i.e. a default toolchain exists.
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

Installs the stable Rust toolchain (cargo, rustc, clippy, rustfmt) with rustup
and makes it the default. Depends on `rustup`.

This app has no `exposes` list on purpose. rustup puts a `cargo` proxy in
`~/.cargo/bin` even when no toolchain is installed, so "cargo is on PATH" would
be true too early. Instead, stackr counts cargo as installed when
`cargo --version` succeeds.

Uninstalling removes the stable toolchain only. Crates installed with
`cargo install` stay in `~/.cargo/bin` until you uninstall `rustup`.
