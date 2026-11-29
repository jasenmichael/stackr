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

Linux (x86_64, aarch64) and macOS (Intel, Apple silicon). It verifies the sha256 and puts
`stackr` in `~/.local/bin`, with no sudo. Set `STACKR_VERSION=v0.1.0` to pin a release, or
`STACKR_INSTALL_DIR` to install elsewhere.

Other ways:

```sh
npm i -g @jasenmichael/stackr
cargo install --git https://github.com/jasenmichael/stackr stackr --locked
```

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
| `app new/validate/path/edit/pin`, `schema`, `skills install` | authoring |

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

`stackr-gui` is a Linux window that runs this CLI. It lists apps, shows the plan
before a change, streams command output, and runs doctor. It does not install
anything itself.

```sh
cargo run -p stackr-gui
# cargo run -p stackr-gui -- --dir /path/to/stackr-dir
```

It needs `WAYLAND_DISPLAY` or `DISPLAY`, and uses Wayland when `WAYLAND_DISPLAY`
is set. There is no published GUI installer yet.

## Where things live

`$STACKR_DIR` (default `~/.stackr`, or `--dir`, or `STACKR_DIR=` in a `.env` next to the
binary): `apps/`, `stackr.yml` (optional settings), `state.json`, `stacks.json`, `cache/`,
`logs/`, `.lock`, `env.sh`. Keep `apps/` in git if you like. Apart from the one line that
sources `env.sh`, stackr leaves your dotfiles alone.

## Docs

- [SPEC.md](SPEC.md) and [docs/spec-stacks.md](docs/spec-stacks.md): the specification
- [docs/docker.md](docs/docker.md): containers, VMs and persistence
- [docs/decisions.md](docs/decisions.md): choices the spec left open, and the core-app list
- [docs/testing.md](docs/testing.md): test tiers and what each one needs
- [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md)
- [AGENTS.md](AGENTS.md): working on stackr
- `stackr skills install`: agent skills for adding and improving apps

## License

MIT OR Apache-2.0
