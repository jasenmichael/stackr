# Building stackr from this repo

Users install the published CLI and then run `stackr gui`. This page is for working on the source.

```sh
git clone https://github.com/jasenmichael/stackr.git
cd stackr
```

Rust 1.89 or newer. <https://rustup.rs>

## CLI

```sh
cargo build --release -p stackr
./target/release/stackr --version
./target/release/stackr list
install -m 755 target/release/stackr ~/.local/bin/stackr
```

`cargo build -p stackr-cli` writes `target/debug/stackr`. `cargo run -p stackr-cli -- list` builds that and runs it. `~/.local/bin` must be on `PATH`.

## Desktop window

The published window is a normal dynamically linked Linux binary. Building it needs the desktop libraries and their headers. Users who run `stackr gui` do not install these. A desktop already has the runtime libraries.

Debian or Ubuntu, to compile:

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev
```

A window also needs a Vulkan driver and `WAYLAND_DISPLAY` or `DISPLAY`. On Debian or Ubuntu the software driver is `sudo apt install mesa-vulkan-drivers`.

```sh
cargo build --release -p stackr-cli -p stackr-gui
./target/release/stackr-gui
```

`scripts/install-gui.sh` compiles this checkout and copies both binaries to `~/.local/bin` (or `STACKR_INSTALL_DIR`). That is the from-source install. It is not what `stackr gui` does. `stackr gui` downloads the release archive.

A debug window is `cargo run -p stackr-gui`. That binary uses `target/debug/stackr` when that file exists, otherwise `stackr` on `PATH`. Set `STACKR_BIN` to pick a different CLI. `cargo run -p stackr-gui -- --dir /path/to/stackr-dir` passes the directory through.

The release workflow builds `stackr-gui-x86_64-unknown-linux-gnu.tar.gz` and `stackr-gui-aarch64-unknown-linux-gnu.tar.gz` and uploads them next to the CLI archives. The CLI archives stay musl. The window does not, because it links Wayland, XKB, and Vulkan.
