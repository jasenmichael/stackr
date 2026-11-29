# stackr

A declarative, user-level tool manager. Each tool ("app") is one Markdown file
with YAML frontmatter, `~/.stackr/apps/<id>/<id>.md`. The file holds the install
recipe, your choices (`enabled`, `pin`) and the app's docs. stackr installs,
updates, checks, diagnoses and removes apps based on those files.

- **Installed is probed, never stored.** An app is installed when its `exposes`
  commands are on the PATH a fresh terminal would have. stackr reads that PATH from a
  login shell after every step, so `nix` → `devbox` → `node` → `claude-code` works in one run.
- **Small app files.** `devbox` (nixpkgs), `npm`, `cargo` and `github-release` sources need
  no shell commands.
- **No sudo.** Tools install into your home directory and the Nix store. Only four core
  apps need sudo, and they say so up front: `nix` (once, to create `/nix`), plus the system
  services `docker`, `ollama` and `tailscale`.
- **One line in your shell config.** Apps never edit rc files. stackr keeps their shell
  setup in `~/.stackr/env.sh` and adds one line that sources it.
- **Every prompt has a flag.** `--yes`, `--dry-run` and `--json` make it scriptable for CI and agents.
- **Stacks.** Add app collections from a directory or git repo (`stackr stack add`), and ship
  one inside your project or Docker image.

## Install

```sh
curl -fsSL https://github.com/jasenmichael/stackr/releases/latest/download/install.sh | sh
```

Linux (x86_64, aarch64) and macOS (Intel, Apple silicon). It verifies the release's minisign
signature when `minisign` is installed (otherwise just the sha256, with a warning) and puts
`stackr` in `~/.local/bin`, with no sudo. Set `STACKR_VERSION=v0.0.1` to pin a release, or
`STACKR_INSTALL_DIR` to install elsewhere.

Other ways, still the CLI only:

```sh
npm i -g @jasenmichael/stackr
cargo install --git https://github.com/jasenmichael/stackr stackr --locked
```

## Install from this repo

```sh
git clone https://github.com/jasenmichael/stackr.git
cd stackr
```

Rust **1.89** or newer (`rustc --version`). <https://rustup.rs>

### CLI

```sh
cargo build --release -p stackr
./target/release/stackr --version
./target/release/stackr list
install -m 755 target/release/stackr ~/.local/bin/stackr
```

`cargo build -p stackr` (no `--release`) writes `target/debug/stackr`. `cargo run -p stackr -- list` builds that and runs it. `~/.local/bin` must be on `PATH`.

### Desktop window (Linux)

`stackr-gui` is not in the release archives. `scripts/install-gui.sh` compiles this checkout and copies **both** `stackr` and `stackr-gui` to `~/.local/bin` (or `STACKR_INSTALL_DIR`). The window runs the `stackr` binary sitting next to it. No sudo inside the script. It replaces a `stackr` already in that directory.

Debian or Ubuntu packages the build needs:

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev
```

A window also needs a Vulkan driver and a display (`WAYLAND_DISPLAY` or `DISPLAY`). On Debian or Ubuntu, `sudo apt install mesa-vulkan-drivers` is the software driver. Other distros need the same libraries: a C compiler, `pkg-config`, `wayland-client`, `libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, and `libvulkan.so.1`.

```sh
./scripts/install-gui.sh
stackr-gui
stackr gui
stackr-gui --dir /path/to/stackr-dir
```

On Linux, any `stackr` command installs `stackr-gui` when that binary is missing, then runs the command. A failed install prints a warning and the command continues. The next command does not retry until `stackr gui`. `STACKR_SKIP_GUI_INSTALL=1` skips the check.

`stackr gui` opens the window. If `stackr-gui` is not next to this `stackr`, not in `STACKR_INSTALL_DIR` (default `~/.local/bin`), and not on `PATH`, it runs `scripts/install-gui.sh` from this checkout, then opens the window. A `stackr` that is not inside a checkout clones tag `v` plus its own version and runs that script. `stackr gui --dry-run` prints the binary or the install and does not build or open a window.

Use the build without copying it:

```sh
cargo build --release -p stackr -p stackr-gui
./target/release/stackr list
./target/release/stackr-gui
```

A debug window is `cargo run -p stackr-gui`. That binary uses `target/debug/stackr` when that file exists, otherwise `stackr` on `PATH`. Build the CLI in the same profile, or set `STACKR_BIN` to the `stackr` you want. `cargo run -p stackr-gui -- --dir /path/to/stackr-dir` passes the directory through.

## Quick start

```sh
stackr list                     # core apps are copied in on first run, all disabled
stackr info jq
stackr install jq --yes         # enables jq + its dependencies (nix, devbox), installs them
stackr check                    # latest vs installed (cached; --refresh to bypass)
stackr update --yes
stackr doctor                   # read-only diagnosis; --fix [--yes] to repair
stackr setup                    # interactive picker (or: setup --apps a,b --yes)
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
| `gui` | open the desktop window; install `stackr-gui` first when it is missing |

Global flags: `--dir`, `-y/--yes`, `--dry-run`, `--json`, `-v`, `-q`, `--no-color`.
Exit codes: 0 ok, 1 error, 2 usage, 3 partial failure, 10 `check --exit-code` found updates.

## Stacks

A stack is a directory of app files, local or in a git repo, with an optional manifest of
default apps:

```sh
stackr stack add https://github.com/me/dotstack#v1.2:stacks/dev --enable default --install --yes
stackr stack sync
```

See [docs/spec-stacks.md](docs/spec-stacks.md).

## Docker and VMs

Mount **`/nix` and `$HOME`** and a fresh container sees every tool as installed. With
only `$HOME`, Nix-backed apps show up as "enabled, not installed", and
`stackr install --yes` brings them back. [docs/docker.md](docs/docker.md) has a Dockerfile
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

`stackr-gui` is a Linux window that runs this CLI. It does not install apps
itself, and it does not link `stackr-core`. `stackr gui` launches it and installs
that binary first when it is missing (see above). `stackr update stackr` replaces the
CLI only. There is no published GUI binary yet.

It needs `WAYLAND_DISPLAY` or `DISPLAY`, and uses Wayland when `WAYLAND_DISPLAY`
is set. The editor setting is `$XDG_CONFIG_HOME/stackr-gui/settings.json`, or
`~/.config/stackr-gui/settings.json`. A blank editor uses `$VISUAL`, then
`$EDITOR`, then the first of `cursor`, `code`, `cosmic-edit`, and `xdg-open`, then `vi`.

- **Dashboard** counts apps, enabled, installed, and cached updates. A count opens
  Apps with that filter. Updates also clears search and category. **Refresh
  versions** runs `stackr check --refresh` and does not install. **Update all** runs `stackr update --refresh` after the plan.
  **Install missing** runs `stackr install` for every enabled app that is not
  installed. Each of those rows has its own Install button. An invalid file
  does not.
- **Apps** keeps the filters on screen and scrolls the cards. Filters are All,
  Installed, Enabled, Off, Updates, Pinned, category, and stack (core, each
  stack, or yours). A card
  shows the description, the first validation error, a platform mismatch, and
  only the actions that apply. **Reinstall** runs `stackr install <id> --force`
  after the plan. A pin that matches the installed version is
  labeled and is not counted as an update. **Pin current** writes that version.
  **Unpin** clears it. Config also has a version field. All three wait for
  confirm. **Open file** uses the Settings editor.
- **Plan.** Enable, disable, install, uninstall, and update show the dry-run plan
  on the main page. Enter runs it. Escape cancels. While a command runs, the page
  is its output: the current step out of the plan's steps, a progress bar, and
  the elapsed time. When it exits, the page says Done or Failed with the summary
  and the failed steps. **Stop** ends stackr and every process it started; the run
  then says which step was interrupted. **Open log** opens the run's log. Done or Escape goes
  back, and **Show output** reopens it.
- **Setup** is the setup wizard on one page: check the apps that should be
  enabled (grouped by category), pick purges for apps that will be uninstalled,
  then **Review plan** shows `stackr setup`'s plan before it runs.
- **Stacks** lists core and each external stack with its source, last sync, and
  apps. **Add a stack** takes a directory or git URL (ref, subdir, name optional),
  can enable the stack default or all of its apps and install them, and picks
  what to do about ids that already exist. Sync, Sync all, and Remove (with or
  without deleting app files) show the dry run first.
- **Doctor** lists issues, shows the `stackr` command a fix will run, and can open
  that app's card.
- **Settings** shows the directory and the editor. **Check stackr** runs
  `stackr check stackr`. **Update stackr** runs `stackr update stackr` after the
  plan. That release replaces the CLI only, not `stackr-gui`.
- **Sudo.** The window sets `STACKR_SUDO_PASSWORD_STDIN=1`. When a step needs
  sudo, the CLI prints `sudo needed: <id>` on stderr. The window asks for the
  password and writes one line to that process. The password is not stored and
  not logged.
- **Keys.** Ctrl+1 … 6 switch pages, Ctrl+F searches apps, Ctrl+R reloads,
  Tab moves between fields. Settings lists them all. Ctrl+V pastes one line into the focused field. Ctrl+W deletes a word.
  Ctrl+U clears it. The sidebar and Settings show the resolved directory
  (`stackr dir`). The Apps count opens the Updates filter and clears search
  and category, so the list matches the count. The Doctor count is the issue
  total.

## Where things live

The stackr directory (§2.2), highest precedence first: `--dir`, then `STACKR_DIR`,
then `STACKR_DIR=` in a `.env` next to the canonicalized executable, then `~/.stackr`.
It holds `apps/`, `stackr.yml` (optional settings), `state.json`, `stacks.json`, `cache/`,
`logs/`, `.lock`, `env.sh`. Keep `apps/` in git if you like. Apart from the one line that
sources `env.sh`, stackr leaves your dotfiles alone.

## Docs

- [SPEC.md](SPEC.md), [docs/spec-stacks.md](docs/spec-stacks.md), and [docs/spec-gui.md](docs/spec-gui.md): the specification
- [docs/docker.md](docs/docker.md): containers, VMs and persistence
- [docs/decisions.md](docs/decisions.md): choices the spec left open, and the core-app list
- [docs/testing.md](docs/testing.md): test tiers and what each one needs
- [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md)
- [AGENTS.md](AGENTS.md): working on stackr
- `stackr skills install`: agent skills for adding and improving apps

## License

MIT OR Apache-2.0
