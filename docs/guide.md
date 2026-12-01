# Using stackr

Install `stackr`, then use it. The window is a separate download: `stackr gui`.

## Install

Four ways. Each one installs the `stackr` command. Pick one.

### Shell

Linux or macOS, x86_64 or aarch64. Needs `curl` or `wget`, `tar`, and `sha256sum` (macOS: `shasum`). No compiler. `minisign` is optional. With it, the installer checks the release signature. Without it, the installer checks the sha256 only. On Linux this also installs `stackr-gui` from that same release.

```sh
curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh
```

The binary goes to `~/.local/bin`. That directory has to be on `PATH`.

### npm

Linux or macOS. Needs Node.js 18 or newer, npm, and `tar`. No compiler. The package downloads the GitHub release binary for the same version number. On Linux it also installs `stackr-gui` from that release.

```sh
npm i -g @jasenmichael/stackr
```

### Cargo

Linux or macOS. Needs Rust 1.89 or newer and a C linker (`cc`). On Debian or Ubuntu that linker is in `build-essential`. On macOS it is the Xcode command line tools. Cargo compiles stackr from crates.io. It does not download a release binary.

```sh
cargo install stackr-cli
```

The crate is `stackr-cli`. The command it installs is `stackr`, in `~/.cargo/bin`. `cargo install stackr` is a different crate on crates.io. Do not use it.

The Linux window is the `stackr-gui` crate, at the same version. `stackr gui` runs `cargo install stackr-gui --locked --version <this stackr's version>` the first time, or install it yourself. Compiling it needs the desktop headers. On Debian or Ubuntu:

```sh
sudo apt install pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev
cargo install stackr-gui
```

`stackr update stackr` on a cargo install updates both crates to the same new version.

### From source

Needs git, Rust 1.89 or newer, and a C linker.

```sh
git clone https://github.com/jasenmichael/stackr.git
cd stackr
cargo install --path src/crates/stackr
```

Compiling the Linux window as well needs the desktop headers. Users who only run `stackr gui` do not install these.

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev
cargo build --release -p stackr-cli -p stackr-gui
install -m 755 build/target/release/stackr build/target/release/stackr-gui ~/.local/bin/
```

`stackr gui` on a normal Linux desktop needs no compiler. It downloads the window from the same release as the CLI.

## Quick start

```sh
stackr list                     # core apps are copied in on first run, all disabled
stackr info jq
stackr install jq --yes         # enables jq + its dependencies (nix, devbox), installs them
stackr check                    # latest vs installed (cached; --refresh to bypass)
stackr update --yes
stackr doctor                   # read-only diagnosis; --fix [--yes] to repair
stackr setup                    # interactive picker (or: setup --apps a,b --yes)
stackr gui                      # Linux: open the window. Downloads it if this install did not.
stackr webui                    # Web UI: release binary, else bun, else pnpm
stackr mcp                      # stdio MCP (agents). Downloads matching release if needed.
stackr mcp-server               # HTTP MCP on loopback
stackr services                 # service manager (manager exit does not kill services)
```

## App files

```markdown
---
schema: 1
label: jq
enabled: false
description: Command-line JSON processor
exposes: [jq]
source: { type: devbox, package: jq }
---
# jq
Notes…
```

| `source` | Installs with |
|---|---|
| `devbox` | `devbox global add <package>` (any nixpkgs package) |
| `npm` | `npm i -g <package>` on the `node` app |
| `cargo` | `cargo install <package>` |
| `github-release` | a release asset, checksum-verified, into `~/.local/bin` |
| `script` | your own `install` / `uninstall` / `version` commands |

`stackr app new <id>` scaffolds an app, `stackr app validate` checks it, and `stackr schema`
prints the JSON Schema. stackr only ever edits the `enabled:` and `pin:` lines of your files.

## Commands

| | |
|---|---|
| `list [--enabled\|--disabled\|--installed]`, `info <id>` | inspect |
| `enable`, `disable [--uninstall] [--purge] [--cascade]` | intent |
| `install [<id>…] [--force]`, `uninstall <id>… [--purge] [--cascade] [--force]` | act |
| `check [--refresh] [--exit-code]`, `update [--ignore-pin]` | versions (`check stackr` / `update stackr` for stackr itself) |
| `doctor [--fix]`, `setup` | maintain |
| `core sync [--replace-all\|--keep-all]`, `app diff/reset <id>` | core apps |
| `stack add/list/sync/remove` | external stacks |
| `app new/validate/path/edit/pin`, `schema`, `dir`, `skills install` | authoring |
| `gui` | download the Linux window from the release if needed, then open it |

`skills install` copies the bundled agent skills. See [skills.md](skills.md).

Global flags: `--dir`, `-y/--yes`, `--dry-run`, `--json`, `-v`, `-q`, `--no-color`.
Exit codes: 0 ok, 1 error, 2 usage, 3 partial failure, 10 `check --exit-code` found updates.

## Stacks

A stack is a directory of app files, local or in a git repo, with an optional manifest of
default apps:

```sh
stackr stack add https://github.com/me/dotstack#v1.2:stacks/dev --enable default --install --yes
stackr stack sync
```

## Docker and VMs

Mount **`/nix` and `$HOME`** and a fresh container sees every tool as installed. With
only `$HOME`, Nix-backed apps show up as "enabled, not installed", and
`stackr install --yes` brings them back. [docker.md](docker.md) has a Dockerfile
pattern and the details.

## Core apps

All ship disabled. Enable what you want.

- **Bootstrap:** nix, devbox
- **Runtimes:** node, bun, deno, go, python, uv, mise, rustup, cargo
- **CLI tools:** git, gh, ripgrep, fd, fzf, jq, yq, just, direnv, tmux, lazygit, neovim,
  cloudflared, age, sops, ffmpeg, herdr
- **AI agents:** claude-code, codex, gemini-cli, opencode, openclaw, pi, pi-pocket, cursor
  (CLI), hermes, omniroute, paperclip, orca; plus pnpm
- **System services (sudo):** docker, ollama, tailscale

## Desktop

`stackr gui` downloads `stackr-gui` from the same GitHub release as the CLI and opens it.
The window runs the `stackr` binary next to it. It does not link `stackr-core` and it does
not run `sudo` itself. `stackr update stackr` replaces the CLI. Run `stackr gui` again to
replace the window from that same version's release.

It needs `WAYLAND_DISPLAY` or `DISPLAY`, and uses Wayland when `WAYLAND_DISPLAY`
is set. The editor setting is `$XDG_CONFIG_HOME/stackr-gui/settings.json`, or
`~/.config/stackr-gui/settings.json`. A blank editor uses `$VISUAL`, then
`$EDITOR`, then the first of `cursor`, `code`, `cosmic-edit`, and `xdg-open`, then `vi`.

What the pages do is specified in [spec-gui.md](../.agents/docs/spec-gui.md).

## Where things live

The stackr directory, highest precedence first: `--dir`, then `STACKR_DIR`,
then `STACKR_DIR=` in a `.env` next to the canonicalized executable, then `~/.stackr`.
It holds `apps/`, `stackr.yml` (optional settings), `state.json`, `stacks.json`, `cache/`,
`logs/`, `.lock`, `env.sh`. Keep `apps/` in git if you like. Apart from the one line that
sources `env.sh`, stackr leaves your dotfiles alone.
