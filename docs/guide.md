# Using stackr

Install the CLI and the window from the [README](../README.md). This page is the day-to-day reference.

## Quick start

```sh
stackr list                     # core apps are copied in on first run, all disabled
stackr info jq
stackr install jq --yes         # enables jq + its dependencies (nix, devbox), installs them
stackr check                    # latest vs installed (cached; --refresh to bypass)
stackr update --yes
stackr doctor                   # read-only diagnosis; --fix [--yes] to repair
stackr setup                    # interactive picker (or: setup --apps a,b --yes)
stackr gui                      # Linux: download the window from the release, then open it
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

Global flags: `--dir`, `-y/--yes`, `--dry-run`, `--json`, `-v`, `-q`, `--no-color`.
Exit codes: 0 ok, 1 error, 2 usage, 3 partial failure, 10 `check --exit-code` found updates.

## Stacks

A stack is a directory of app files, local or in a git repo, with an optional manifest of
default apps:

```sh
stackr stack add https://github.com/me/dotstack#v1.2:stacks/dev --enable default --install --yes
stackr stack sync
```

See [spec-stacks.md](spec-stacks.md).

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

What the pages do is specified in [spec-gui.md](spec-gui.md).

## Where things live

The stackr directory, highest precedence first: `--dir`, then `STACKR_DIR`,
then `STACKR_DIR=` in a `.env` next to the canonicalized executable, then `~/.stackr`.
It holds `apps/`, `stackr.yml` (optional settings), `state.json`, `stacks.json`, `cache/`,
`logs/`, `.lock`, `env.sh`. Keep `apps/` in git if you like. Apart from the one line that
sources `env.sh`, stackr leaves your dotfiles alone.
