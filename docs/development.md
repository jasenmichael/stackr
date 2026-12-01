# Developing stackr

Users install the published CLI and then run `stackr gui`. This page is for working on the source: build it, test it, and write a local copy of the release files.

```sh
git clone https://github.com/jasenmichael/stackr.git
cd stackr
```

Rust 1.89 or newer. <https://rustup.rs>

## CLI

```sh
cargo build --release -p stackr-cli
./build/stackr/release/stackr --version
./build/stackr/release/stackr list
install -m 755 build/stackr/release/stackr ~/.local/bin/stackr
```

`cargo build -p stackr-cli` writes `build/stackr/debug/stackr`. `cargo run -p stackr-cli -- list` builds that and runs it. `~/.local/bin` must be on `PATH`.

## Desktop window

The published window is a normal dynamically linked Linux binary. Building it needs the desktop libraries and their headers. Users who run `stackr gui` do not install these. A desktop already has the runtime libraries.

Debian or Ubuntu, to compile:

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev
```

A window also needs a Vulkan driver and `WAYLAND_DISPLAY` or `DISPLAY`. On Debian or Ubuntu the software driver is `sudo apt install mesa-vulkan-drivers`.

```sh
cargo build --release -p stackr-cli -p stackr-gui
./build/stackr/release/stackr-gui
```

`scripts/install-gui.sh` compiles this checkout and copies both binaries to `~/.local/bin` (or `STACKR_INSTALL_DIR`). That is the from-source install. It is not what `stackr gui` does. `stackr gui` downloads the release archive.

A debug window is `cargo run -p stackr-gui`. That binary uses `build/stackr/debug/stackr` when that file exists, otherwise `stackr` on `PATH`. Set `STACKR_BIN` to pick a different CLI. `cargo run -p stackr-gui -- --dir /path/to/stackr-dir` passes the directory through.

The release workflow builds `stackr-gui-x86_64-unknown-linux-gnu.tar.gz` and `stackr-gui-aarch64-unknown-linux-gnu.tar.gz` and uploads them next to the CLI archives. The CLI archives stay musl. The window does not, because it links Wayland, XKB, and Vulkan. The mock release section below builds this machine's copies of those files.

Work on the `development` branch and open the pull request into `main`. Merge with a merge commit or a rebase. A squash turns the pull request into one commit, the version workflow does not see the `feat:` commits, and nothing is published.

## Test

From the repo, these are the checks a pull request runs. They use fixture apps in a temporary home directory. They do not install real tools.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -q -p stackr-cli -- --dir "$(mktemp -d)" app validate
```

`cargo test -p stackr-gui` checks the window code and does not open a window.

Leave the Docker suites alone while working. Each one takes many minutes. `tests/e2e/core-apps/run.sh` installs real apps (compose under `docker/core-apps/`). `docker build -f docker/stack-example/Dockerfile -t stackr-stack-example .` rebuilds stackr inside Docker. Those run after a merge to `main`.

## Mock release

This writes the release files for this computer into `build/distrib`. It does not tag, push, or publish. Do not run `dist host`. That command uploads the files to GitHub.

A normal `cargo build` on Linux produces a glibc binary. That is the binary you run while developing. The published Linux CLI is musl (`x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`). Musl is linked into the file, so one archive runs on different distros and in containers. `dist` is the program that builds that archive. The window stays a glibc build because it links Wayland, XKB, and Vulkan.

Install `dist` 0.34.0 once. That is the version in `dist-workspace.toml`. The installer puts `dist` in `~/.cargo/bin`, which has to be on `PATH`. Open a new shell if `dist` is not found.

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/axodotdev/cargo-dist/releases/download/v0.34.0/cargo-dist-installer.sh | sh
```

On Linux, install the musl linker and the matching Rust target. `uname -m` prints `x86_64` or `aarch64`.

```sh
sudo apt install musl-tools
rustup target add "$(uname -m)-unknown-linux-musl"
```

On macOS, skip those two lines. `dist build` there builds the macOS CLI archive. There is no macOS window.

`dist plan` prints the full release file list and does not compile. The build does compile, and it takes several minutes:

```sh
cd ~/dev/stackr
dist build
rm -rf build/distrib && mv target/distrib build/distrib && rmdir target
ls -l build/distrib
```

`dist` always writes to `target/distrib` and has no setting for another place, so the second line moves its files under `build/` with the other build outputs. On Linux `build/distrib` then contains this machine's CLI archive:

```text
stackr-cli-<arch>-unknown-linux-musl.tar.gz
stackr-cli-<arch>-unknown-linux-musl.tar.gz.sha256
```

`<arch>` is `x86_64` or `aarch64`. On macOS the name is `stackr-cli-<arch>-apple-darwin.tar.gz`. dist names the archive after the crate, `stackr-cli`. The tarball contains `stackr-cli-<target>/stackr`, and the command is `stackr`. `dist` may also write a manifest JSON file in the same directory.

Companions are further archives (glibc on Linux). With the desktop libraries from above:

```sh
arch="$(uname -m)"
triple="${arch}-unknown-linux-gnu"
mkdir -p build/distrib
for bin in stackr-gui stackr-mcp stackr-mcp-server stackr-services; do
  cargo build --release --locked --target-dir "build/${bin}" -p "$bin"
  tar -C "build/${bin}/release" -czf "build/distrib/${bin}-${triple}.tar.gz" "$bin"
  (cd build/distrib && sha256sum "${bin}-${triple}.tar.gz" > "${bin}-${triple}.tar.gz.sha256")
done
scripts/pack-webui-release.sh "$triple" build/distrib
```

Each Rust companion tarball contains one file named like the binary. The webui
archive is either a Bun-compiled binary or a launcher plus `stackr-webui.d`.

Stamp `install.sh` into the same directory. This fills the public key into a copy of `scripts/install.sh`. It does not publish.

```sh
sh scripts/build-install-sh.sh build/distrib/install.sh
ls -l build/distrib
```

On Linux, list the CLI archive with `tar -tzf build/distrib/stackr-cli-$(uname -m)-unknown-linux-musl.tar.gz`. The first entry is `stackr-cli-<target>/stackr`.

A GitHub Release also has the other architectures, `SHA256SUMS`, and `SHA256SUMS.minisig`. This mock has this machine's CLI archive, this machine's Linux window archive, and `install.sh`. The version inside the binary is the version in `VERSION` (copied into `Cargo.toml`), which stays `0.0.1` until a merge to `main` writes `0.1.0`. The archive names do not include the version.

## Docs website

The site is a [Docus](https://docus.dev) app in `src/website`. It needs Node.js 22 or newer.

```sh
cd src/website
npm install
npm run dev
```

The site runs at `http://localhost:3000`. `npm run dev` first writes `src/website/content/docs` from the pages in `docs/` and from every core app in `src/stackr-core/core-apps`. That folder is generated and ignored by git, so edit `docs/` or the app file and rerun the command. The landing page is `src/website/content/index.md`. Static agent docs still ship as `llms.txt` and `/raw/...` pages. There is no MCP server on the docs site.

`npm run generate` builds the static site into `build/website/public`. A merge to `main` builds it the same way and publishes it to GitHub Pages with the stamped `install.sh` at the site root.

## Build outputs

Everything a build writes goes under `build/`, which git ignores. Folders match `src/`:

| Source | Output |
| --- | --- |
| `src/stackr` (+ other Rust via workspace) | `build/stackr` (`.cargo/config.toml` target-dir) |
| `src/stackr-gui` etc. (release CI) | `build/<pkg>` (`cargo --target-dir`) |
| `src/website` | `build/website` |
| `src/webui` | `build/webui` |
| mock release archives | `build/distrib` |

`src/website/node_modules` and `src/website/.nuxt` stay next to the site. They are caches, and Nuxt Content expects `.nuxt` there.
