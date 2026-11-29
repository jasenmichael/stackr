# stackr

A declarative, user-level tool manager. Each tool ("app") is one Markdown file
with YAML frontmatter, `~/.stackr/apps/<id>/<id>.md`. The file holds the install
recipe, your choices (`enabled`, `pin`) and the app's docs. stackr installs,
updates, checks, diagnoses and removes apps based on those files.

- **Installed is probed, never stored.** An app is installed when its `exposes`
  commands are on the PATH a fresh terminal would have. stackr reads that PATH from a
  login shell after every step, so `rust` → `ripgrep` works in one run.
- **Small app files.** `npm`, `cargo` and `github-release` sources need no shell commands.
- **Every prompt has a flag.** `--yes`, `--dry-run` and `--json` make it scriptable for CI and agents.
- **Stacks.** Add app collections from a directory or git repo (`stackr stack add`), and ship
  one inside your project or Docker image.

## Install

```sh
# shell installer (Linux/macOS, from GitHub Releases)
curl -fsSL https://github.com/jasenmichael/stackr/releases/latest/download/stackr-cli-installer.sh | sh
# npm
npm i -g stackr-cli
# cargo
cargo install stackr-cli --locked
```

The binary is called `stackr` in every case.

## Quick start

```sh
stackr list                     # core apps are copied in on first run, all disabled
stackr info ripgrep
stackr install ripgrep --yes    # enables ripgrep + its dependency rust, installs both
stackr check                    # latest vs installed (cached; --refresh to bypass)
stackr update --yes
stackr doctor                   # read-only diagnosis; --fix [--yes] to repair
stackr setup                    # interactive picker (or: setup --apps a,b --yes)
```

## App files

```markdown
---
schema: 1
label: Claude Code
enabled: false
description: Anthropic's agentic coding CLI
depends: [node]
exposes: [claude]
source: { type: npm, package: "@anthropic-ai/claude-code" }
---
# Claude Code
Notes…
```

`stackr app new <id>` scaffolds one. `stackr app validate` checks it, and `stackr schema`
prints the JSON Schema. stackr only ever edits the `enabled:` and `pin:` lines of
your files.

## Commands

| | |
|---|---|
| `list [--enabled\|--disabled\|--installed]`, `info <id>` | inspect |
| `enable`, `disable [--uninstall] [--purge] [--cascade]` | intent |
| `install [<id>…] [--force]`, `uninstall <id>… [--purge] [--cascade] [--force]` | act |
| `check [--refresh] [--exit-code]`, `update [--ignore-pin]` | versions (`check stackr` / `update stackr` for stackr itself) |
| `doctor [--fix]`, `setup` | maintain |
| `core sync [--replace-all\|--keep-all]`, `app diff/reset <id>` | core apps |
| `stack add/list/sync/remove` | external stacks ([docs/spec-stacks.md](docs/spec-stacks.md)) |
| `app new/validate/path/edit/pin`, `schema`, `skills install` | authoring |

Global flags: `--dir`, `-y/--yes`, `--dry-run`, `--json`, `-v`, `-q`, `--no-color`.
Exit codes: 0 ok, 1 error, 2 usage, 3 partial failure, 10 `check --exit-code` found updates.

## Where things live

`$STACKR_DIR` (default `~/.stackr`, or `--dir`, or `STACKR_DIR=` in a `.env` next to the
binary): `apps/`, `stackr.yml` (optional settings), `state.json`, `stacks.json`, `cache/`,
`logs/`, `.lock`. Keep `apps/` in git if you like; stackr leaves your dotfiles alone. See
[docs/spec-stacks.md §17.6](docs/spec-stacks.md).

The `.env` lookup uses the real (canonicalized) executable path, so it's unreliable for
npm installs, where the `stackr` on PATH is a shim. Use `STACKR_DIR` or `--dir` there.

## Docs

- [SPEC.md](SPEC.md) and [docs/spec-stacks.md](docs/spec-stacks.md): the specification
- [docs/docker.md](docs/docker.md): using stackr in container images
- [docs/decisions.md](docs/decisions.md): choices the spec left open
- [docs/testing.md](docs/testing.md): test tiers and what each one needs
- [AGENTS.md](AGENTS.md): working on stackr
- `stackr skills install`: agent skills for adding and improving apps

## License

MIT OR Apache-2.0
