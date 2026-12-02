# App files

An **app** is one Markdown file: YAML frontmatter (the recipe) plus optional notes.
Core apps ship inside the binary and copy into `$STACKR_DIR/apps/<id>/<id>.md` on first
run, all with `enabled: false`.

## Minimal example

```markdown
---
schema: 1
label: jq
enabled: false
description: Command-line JSON processor
exposes:
  - { kind: cli, name: jq }
source: { type: nix, package: jq }
---
# jq
Notes for humans…
```

Bare `exposes: [jq]` still parses (shorthand for `{ kind: cli, name: jq }`). Prefer
structured entries in new recipes.

CLI + webui example (process under `services:`, linked from `exposes`):

```yaml
exposes:
  - { kind: cli, name: myapp }
  - { kind: webui, service: default }
services:
  - id: default
    type: webui
    start: myapp ui --port 4096
    port: 4096
    url: http://127.0.0.1:4096/
    health: http://127.0.0.1:4096/health
```

Desktop + CLI (structured PATH kinds):

```yaml
exposes:
  - { name: cursor, kind: gui }
  - { name: agent, kind: cli }
```

Validate:

```sh
stackr app validate jq
stackr schema          # full JSON Schema
```

stackr only auto-edits the `enabled:` and `pin:` lines. It never re-serializes the YAML.

## Terms

| Term | Meaning |
| --- | --- |
| **`exposes`** | Catalog of what the app offers (often several entries). Agents/skills/MCP/UIs read this. |
| **PATH expose** | `cli` / `gui` (or bare string). Also used for the installed probe. |
| **Service-kind expose** | `webui` / `api` / `openapi` / `mcp` with `service: <id>`. Link-only to `services:`. |
| **Installed** | Probe: no PATH exposes → `version`; with PATH exposes → names on fresh-shell PATH **and** `version` when a version probe exists. Not `state.json`. |
| **Enabled** | Intent (`enabled: true`) — should be installed on `install` / `setup`. |

## Important fields

| Field | Role |
| --- | --- |
| `id` | Directory and file name; kebab-case. Reserved: `stackr`, `gui`, `webui`, `mcp`, `mcp-server`, `services`. |
| `enabled` | Intent: should this app be installed when you `install` / `setup` |
| `pin` | Optional version pin; `update` skips unless `--ignore-pin` |
| `exposes` | **Catalog:** prefer `{ kind: cli\|gui, name }` (bare names still parse as `cli`); `{ kind: webui\|api\|openapi\|mcp, service }` links `services:` (link-only; start/stop via `stackr-services`). PATH kinds feed the installed probe with `version`. |
| `version` | Shell that prints the **installed** version (used by list/check/update and the installed probe) |
| `version_regex` | Optional regex with one capture group when default version extraction picks the wrong number |
| `check` | How to learn the **latest** version for `stackr check` / update — shorthand or shell (see below). Not the installed probe. |
| `source` | How to install: `nix`, `npm`, `cargo`, `github-release`, `appimage`, `deb`, `flatpak`, `apt`, `repo`, `script` |
| `depends` | Other app ids enabled/installed first |
| `pre_install` | Optional shell before `install` (Install only) |
| `setup` | Optional shell after install/update (e.g. `npm install` in a clone) |
| `post_install` | Optional shell after PATH refresh on Install |
| `services` | **Process defs** for `stackr-services` (`webui` / `api` / `openapi` / `mcp`): `id`, `type`, `start`, optional `label` / `port` / `url` / hooks / `cwd`. Linked from service-kind `exposes` (required in core apps; load synthesizes + validate warns for old recipes). See [services.md](services.md) |
| `sudo` | Needs root for install (rare; core apps that do) |
| `env` | Lines appended for shell rc via `env.sh` (not process env for services) |

## Sources

| `source.type` | Installs with |
| --- | --- |
| `nix` | `nix profile install nixpkgs#<package>` |
| `npm` | `npm i -g <package>` on the `node` app’s prefix |
| `cargo` | `cargo install <package>` |
| `github-release` | Release asset into `~/.local/bin` (checksum when published) |
| `appimage` | AppImage URL → cache beside the app md, link `bin` in `~/.local/bin`; optional `checksum` |
| `deb` | `.deb` URL → `dpkg-deb -x` into the app dir (no sudo / no `dpkg -i`), link `bin`; optional `checksum` |
| `flatpak` | Flathub/`--user` install + `~/.local/bin` shim (`depends: [flatpak]`) |
| `apt` | `apt-get` system package — requires `sudo: true` (not for user-level; use `deb` extract) |
| `repo` | `git clone` into `path` or `$STACKR_DIR/repos/<id>` (`url` or frontmatter `repo:`; optional `ref` / `pin`) |
| `script` | Your `install` / `update` / `uninstall` / `version` / `check` (no defaults) |

Typed `appimage` / `deb` use the same download cache as `stackr download`. For a custom
`script`, call `stackr download <url>` inside `install` / `update` so large assets sit
next to the app markdown and are not re-fetched until the resolved name changes (or
`--force`). See [cli.md](cli.md).

### `check` (latest version)

`version` = what is on the machine. `check` = what is newest upstream. Agents and
`stackr check` / `stackr update` use `check` for the “latest” column.

| Form | Example | Behavior |
| --- | --- | --- |
| Shorthand (one token, no spaces) | `github:owner/repo`, `npm:pkg`, `crates:pkg`, `nixhub:pkg` | stackr calls that registry / GitHub releases API |
| Shell command | `curl -fsSL https://example.com/latest.txt` | run in the app dir; stdout/stderr must yield a version (same extraction as `version` / `version_regex`) |

Some `source` types supply a default `check` (`npm`, `cargo`, `nix`,
`github-release`, GitHub `repo`). **`script` does not** — set `check` yourself
(e.g. core `cargo` uses `check: github:rust-lang/rust`).

`check` is **not** “is the app installed.” Installed stays the PATH/`version`
probe above.

### Lifecycle hooks

Order on **Install:** `pre_install` → `install` → `setup` → PATH/`env.sh` → `post_install`.

On **Update:** `update` (or install) → `setup` → PATH/`env.sh`.

Example repo app:

```yaml
repo: https://github.com/acme/demo
source:
  type: repo
  ref: main
depends: [node]
setup: |
  cd "$STACKR_DIR/repos/$STACKR_APP_ID" && npm install && npm link
exposes:
  - { kind: cli, name: demo }
```

## User overrides

Optional `$STACKR_DIR/config/apps/<id>.yml` — machine-local only. Core sync never
overwrites it. Typical fields: `cwd`, `service_env`, per-service `port` / `url`.

```yaml
# ~/.stackr/config/apps/opencode.yml
cwd: ~/.local/share/opencode
service_env:
  OPENCODE_THEME: dark
services:
  - id: default
    port: 4100
```

Recipe markdown stays the source of truth for `source`, service `type` / `start`, etc.

### In the UIs

| Action | Desktop (`stackr gui`) | Web UI (`stackr webui`) |
| --- | --- | --- |
| Search + Refresh; status chips; Refresh versions / Update all | yes | yes |
| Category / Sort / Stack filters | yes | yes |
| Always-visible card actions (Config / Enable / Install / …) | yes | yes |
| View resolved recipe / commands | Apps → Config (`info --json`) | Apps → expand (human source labels) |
| Open recipe `.md` | Open recipe (preferred editor) | path + copy |
| Edit user overrides | Config form (cwd / env / service port·url·cwd) + Save; Open in editor optional | same structured form → Save |
| Pin / unpin / pin version | yes | yes (pin field prefills installed version) |
| Validate / Enable+install / Diff / Reset / Purge | yes | yes |

Contract: [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md). Settings: [desktop.md](desktop.md), [webui.md](webui.md).

## Authoring

```sh
stackr app new mytool
stackr app edit mytool
stackr app validate mytool
stackr enable mytool --install --yes
```

Bundled agent skills can draft and improve apps: [skills.md](skills.md).

## Core sync

Embedded core apps update when you upgrade stackr. `stackr core sync` copies new apps
(disabled), leaves unchanged files alone, and prompts on changed recipes (keeps your
`enabled` / `pin`, writes `.bak` on replace). Non-interactive: `--keep-all` or
`--replace-all`.
