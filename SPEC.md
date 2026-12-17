# stackr — Specification v1.1

> Source of truth for product behavior today (CLI + packages: gui, webui, mcp, services).
> Lines marked **[verify]** are assumptions to check against current docs or crates.io before relying on them.

---

## 1. What stackr is

stackr is a declarative, user-level tool manager written in Rust. It manages software in two complementary ways:

1. **Desired-state packages** — package names listed in `stackr.yml` `packages:` (default empty). `stackr search` / `install-package` / `apply` resolve them through preferred package managers (host PMs when present; portable PMs such as nix/brew/npm/cargo/flatpak even when not yet installed). No Markdown recipe is required for ordinary PM packages.
2. **App recipes** — Markdown files with YAML frontmatter under `apps/<id>/<id>.md`. Required for custom packages that are not in PM search indexes, and still used for core apps, services, and richer lifecycle. Recipes hold `enabled` / `pin` and docs.

stackr ships with **core apps**, which are optional and disabled by default. They're copied into the user's apps directory, and from then on they're ordinary app files the user owns.

**Design principles**
1. **One file per app.** Everything about an app, including whether it's enabled and pinned, lives in `apps/<id>/<id>.md`. stackr reads only `apps/`.
2. **`exposes` is the catalog; "installed" is probed.** `exposes` lists what the app offers (PATH commands and/or links to long-running services). "Installed" is never stored in `state.json`: it is probed (§6.4) — PATH names when present, plus successful `version` when a version probe exists; or `version` alone when there are no PATH exposes. stackr never hard-codes binary locations. Making a command reachable is the job of the app's install (or the user).
3. **Core logic is a library.** All install/update/doctor behavior lives in `stackr-core`. The CLI is a thin frontend. `stackr-gui` and `stackr-webui` run the CLI (they do not link `stackr-core`). Core never prompts. It returns *plans*, and frontends decide how to confirm them.
4. **Small app files.** The common cases (npm, cargo crate installs) need no shell commands at all. A typed `source` provides the defaults.
5. **Every prompt has a flag.** Everything works non-interactively (`--yes`, `--json`) so it can be scripted, run in CI and driven by agents.

### 1.1 Glossary (terms used in this spec)

| Term | Meaning |
|---|---|
| **App** | One Markdown recipe (`apps/<id>/<id>.md`) stackr can enable, install, update, uninstall. |
| **`exposes`** | Catalog of what the app offers: zero or more entries. Used by humans, agents, MCP/skills, UIs, and (for PATH kinds) the installed probe. An app often exposes several things. |
| **PATH expose** | `exposes` entry with `kind: cli` or `kind: gui` (or a bare string = `cli`). Names a binary expected on a fresh-shell PATH. |
| **Service-kind expose** | `exposes` entry with `kind: webui\|api\|openapi\|mcp` and `service: <id>`. Link-only: points at a `services:` row; does not define start/port. |
| **`services:`** | Process definitions for `stackr-services` (`start`, optional `port`/`url`/hooks/`cwd`/`label`/`health`). Only place a long-running process is defined. List id `app/svc`. |
| **Installed** | Probe result (§6.4): no PATH exposes → `version`; with PATH exposes → names resolve **and** `version` succeeds when a version probe exists. Not read from `state.json`. |
| **Enabled** | User intent in the recipe (`enabled: true`). Should be installed when you `install` / `setup`. |
| **`state.json` / provenance** | Ownership only: which apps stackr itself installed (and heuristics for `adopt` / doctor). Never the installed probe. |

---

## 2. Directory layout

```
$STACKR_DIR (default ~/.stackr)
├── stackr.yml             # global settings (CLI: surgical skills:/providers:/packages:; UIs may save)
├── mcp-server.yml         # optional HTTP MCP bind (both UIs edit/save)
├── webui.yml              # reserved name (not consumed yet)
├── env.sh                 # shell env lines (rewritten by installs)
├── apps/                  # ALL app definitions stackr uses (core copies + user apps)
│   └── <id>/
│       ├── <id>.md        #   definition + enabled/pin + docs
│       ├── <id>.md.bak    #   backup made when a core update replaced a modified file
│       └── …              #   helper scripts/files referenced by relative path
├── config/apps/<id>.yml   # optional user overrides (cwd, service_env, ports)
├── services/<id>/         # standalone services (service.yml; not a stackr app)
├── run/                   # runtime status (pids; run/mcp-server.yml)
├── .core-version          # stackr version whose core apps were last synced into apps/
├── state.json             # which apps stackr itself installed (§5)
├── cache/                 # version-check results (TTL), downloads
├── logs/                  # one log file per mutating run
└── .lock                  # advisory lock held by mutating commands
```

### 2.1 Core apps
- Core apps are **embedded in the binary** (`include_dir!` or similar). Installs via crates.io and npm have no separate data directory, so the binary has to carry them. The binary lives wherever its installer put it. Packages and app recipes may see `STACKR_BIN` (absolute path to this `stackr`) when a frontend or `execute` sets it; nothing else depends on the install location.
- Core apps are copied into `apps/` by **core sync** (§9.2), which runs on first run, after `stackr update stackr`, and whenever `.core-version` differs from the running binary.
- Once a core app is copied in, it's a normal app file. stackr reads only `apps/`, never the embedded copies, except to compare during sync (`stackr app diff`, `stackr app reset`).

### 2.2 Resolving STACKR_DIR (highest precedence first)
1. `--dir <path>` CLI flag
2. `STACKR_DIR` environment variable
3. `STACKR_DIR=` in a `.env` file next to the real (canonicalized) executable. Kept for portable installs. It's unreliable for npm shims, which the docs should say.
4. `~/.stackr`

stackr must expand `~` and `$HOME` itself, because `.env` files and quoted shell values don't expand them.

---

## 3. Global settings: `stackr.yml`

Optional. Plain YAML. The CLI does **not** auto-write this file except surgical
`skills:` (ADR 0005), `providers:` from `stackr init` / `providers prefer` (ADR 0006),
and `packages:` from `stackr packages add|remove`. The desktop and web UIs may create
or save intentional full-file edits.

```yaml
shell: bash                    # shell used to run app commands (default: bash)
jobs: 8                        # parallelism for checks/probes (installs are sequential, §6.6)
check_ttl: 6h                  # cache lifetime for latest-version lookups
github_token_env: GITHUB_TOKEN # env var to read for GitHub API auth (optional)
path_refresh_timeout: 10s      # §6.3
skills:                        # packages for npx skills (optional; empty = none managed)
  - jasenmichael/stackr
packages:                      # desired-state package names (optional; empty = none)
  - ripgrep
  - jq
providers:                     # package-manager policy
  enabled: [npm, cargo, nix]
  prefer: [nix, npm, cargo]    # ordered: first that can provide wins
  allow_sudo: []
  min_trust: community
```

---

## 4. App definition: `apps/<id>/<id>.md`

### 4.1 Rules
- `id`: lowercase kebab-case, `^[a-z0-9][a-z0-9-]*$`. The directory name and file name must both equal the id. The ids `stackr`, `webui` and `gui` are reserved (§9.1, §13.3).
- File = YAML frontmatter between `---` lines, then a Markdown body. The body is free-form docs (HTML allowed) and is shown by `stackr info` and the docs site.
- **cwd for every command is the app's directory**, so helper scripts next to the `.md` can use relative paths. For a different cwd, `cd` inside the command.
- Multi-line commands use YAML block scalars (`|`).
- **stackr writes only the `enabled` and `pin` lines** of an app file, using targeted line edits inside the frontmatter. If a line is missing, it's inserted after `label:`. stackr never re-serializes the YAML, so comments, ordering, formatting and the body are preserved byte-for-byte.

### 4.2 Frontmatter schema

| Field | Type | Req | Meaning |
|---|---|---|---|
| `schema` | int | yes | Schema version, currently `1`. Allows future migrations. |
| `label` | string | yes | Display name. |
| `enabled` | bool | yes | User intent. `true` = should be installed, `false` = should not. Core apps arrive as `false`. |
| `pin` | string | no | Pinned version. `check`/`update` skip while current == pin. `install` uses pin if the source supports it. |
| `description` | string | yes | One line, used in `list` and setup. |
| `category` | string | no | Grouping for setup and the web UI (e.g. `runtime`, `cli`, `ai`). |
| `tags` | string[] | no | Free-form. |
| `repo` | url | no | Source repository. |
| `website` | url | no | Homepage. |
| `docs` | (url \| path)[] | no | Docs for humans and agents. Paths are relative to the app dir. |
| `platforms` | string[] | no | e.g. `linux-x86_64`, `linux-aarch64`, `macos-aarch64`. Omit for "any". stackr refuses to install on other platforms. |
| `depends` | id[] | no | Other stackr apps needed first (e.g. `node` for npm apps). |
| `exposes` | (string \| object)[] | cond. | Catalog of what the app offers (§4.2.1). Bare string or `{ kind: cli\|gui, name }` = PATH command; `{ kind: webui\|api\|openapi\|mcp, service }` = link to `services:` (§12b). Required unless the app has nothing to catalog and uses `version` for the installed probe (rare; e.g. toolchain apps where a PATH name would false-positive). |
| `services` | object[] | no | Long-running processes for `stackr-services` (§12b). Each needs a matching service-kind `exposes` link (core apps declare both; load may synthesize + validate warns). |
| `source` | object | yes | See §4.3. Determines default commands. |
| `version` | shell | cond. | Prints the installed version. Required unless `source` supplies it. Also the installed probe when there are no PATH exposes (§6.4). |
| `version_regex` | regex | no | Overrides version extraction (§8.1). Must contain one capture group. |
| `check` | shell \| shorthand | cond. | Gets the latest version. Shorthands: `github:owner/repo`, `npm:pkg`, `crates:pkg`, `nixhub:pkg`. |
| `install` | shell | cond. | e.g. explicit shell when `source: script` |
| `pre_install` | shell | no | Runs before `install` on an Install step only (prepare host, fetch keys, etc.). |
| `setup` | shell | no | Runs after a successful install/update command, before PATH refresh — e.g. `npm install` in a cloned repo. |
| `update` | shell | no | If omitted, re-runs `install`. |
| `uninstall` | shell | cond. | Removes the app. |
| `post_install` | shell | no | Runs after a successful install, once PATH is refreshed (e.g. `npm config set prefix …`). |
| `env` | string[] | no | Lines the app needs in new shells. stackr keeps them in `$STACKR_DIR/env.sh` while the app is installed (§6.3). |
| `purge` | shell | no | Removes leftover config, data and caches. Runs only with `--purge`, after `uninstall`. |
| `sudo` | bool | no | Declares that commands call `sudo`. stackr warns up front and never runs as root itself. |

"cond." = required unless `source` provides a default (or as noted). `stackr app validate` enforces this.

### 4.2.1 `exposes` (catalog)

`exposes` is the **typed catalog** of what an app offers. Apps often expose more than one entry (several CLIs, or CLI + webui, etc.). Agents, skills, MCP, and UIs should read this list to know what the app provides.

| Form | Meaning |
|---|---|
| `"jq"` (bare string) | Shorthand for `{ kind: cli, name: jq }`. Quote YAML-ambiguous names (`"n"`, `"y"`, `"on"`, `"off"`, bare numbers) — unquoted boolish/numeric entries are **parse errors**. |
| `{ kind: cli, name: <cmd> }` | PATH CLI binary. Counts toward the installed probe (§6.4). |
| `{ kind: gui, name: <cmd> }` | PATH desktop/GUI binary. Same probe rules as `cli`. |
| `{ kind: webui\|api\|openapi\|mcp, service: <id> }` | Link to `services[].id`. **Link-only** — does not carry `start`/port. `stackr-services` starts/stops the linked process. Not part of the PATH installed probe. |

Object field names in recipes today are **`kind`** and **`name`** (PATH) or **`service`** (service kinds). Optional human `label` lives on `services:` rows, not on PATH expose objects.

Example (CLI + two services):

```yaml
exposes:
  - myapp
  - { kind: webui, service: default }
  - { kind: api, service: api }
services:
  - id: default
    type: webui
    start: myapp ui --port 4096
    port: 4096
  - id: api
    type: api
    start: myapp api --port 4097
    port: 4097
```

Desktop + CLI:

```yaml
exposes:
  - { kind: gui, name: cursor }
  - { kind: cli, name: agent }
```

If a recipe declares only `services:` and omits matching service-kind exposes, load **synthesizes** the links and `stackr app validate` **warns**. Core apps must declare both sides explicitly.

Core `cargo` declares `{ kind: cli, name: cargo }` for the catalog; installed still requires `cargo --version` as well as PATH (§6.4), so rustup’s proxy alone does not count.

### 4.3 `source` types

| `type` | Extra keys | Default `install` / `update` / `uninstall` | Default `version` | Default `check` |
|---|---|---|---|---|
| `script` | — | none (all explicit) | none | none |
| `npm` | `package` | `npm i -g {package}[@pin]` / `npm i -g {package}@latest` / `npm rm -g {package}` | native: `npm ls -g {package} --depth=0 --json` | native: npm registry `/{package}/latest` |
| `cargo` | `package`, `locked` (default true) | `cargo install [--locked] {package}[ --version pin]` / same `--force` / `cargo uninstall {package}` | native: parse `cargo install --list` | native: crates.io API (send a User-Agent) |
| `github-release` *(M2b)* | `repo`, `asset` (glob per platform), `bin` | download, extract, place `bin` in `~/.local/bin` / same / remove placed files | `{bin} --version` | `github:{repo}` |
| `nix` | `package` (nixpkgs attr) | `nix … profile add "nixpkgs#{package}"` / remove-by-regex then reinstall / `nix … profile remove --regex {package}` (flakes + nix-command). No implicit env (nix.sh from the `nix` app puts `~/.nix-profile` on PATH). Implicitly depends on the `nix` app. Pin skips update when current == pin; install always takes current nixpkgs. | `{first exposes} --version` | `nixhub:{package}` |
| `repo` | `url` (optional if frontmatter `repo:` set), `ref`, `path`, optional `runtime` (`npm`) | `git clone` into `path` or `$STACKR_DIR/repos/$STACKR_APP_ID` (+ `npm ci --ignore-scripts` when `runtime: npm`) / fetch+checkout+pull / `rm -rf` dest. `ref` defaults to `pin` when set. | `git -C <dest> describe --tags --always` | `github:owner/repo` when URL is GitHub |
| `dir` | `path`, optional `link_bins` | probe `path` exists; optional symlinks into `~/.local/bin` / re-check path / remove links only (never `rm -rf` the dir) | `test -d` → `present` | none |
| `compose` | `file`, `project` | `docker compose -f … -p … up -d` / `up -d --pull always` / `down`. Validate **hard-fails** privileged, `docker.sock`, host net/pid/ipc. | `compose config` | none |
| `appimage` | `url` (string or per-platform map), `bin`, optional `checksum` | download into app dir cache, verify digest when set, `chmod +x`, link `bin` in `~/.local/bin` / same with force / remove links | `{bin} --version` | none (set `check:` yourself) |
| `deb` | `url` (string or per-platform map), `bin`, optional `checksum` | download `.deb`, verify digest when set, `dpkg-deb -x` into `$STACKR_APP_DIR/root` (no `dpkg -i` / no sudo), link bins / force refresh / remove links + extract tree | `{bin} --version` | none |
| `flatpak` | `id`, optional `remote` (default `flathub`), `branch`, `bin` | ensure remote; `flatpak install -y --user`; PATH shim(s) in `~/.local/bin` / `flatpak update --user` / uninstall + remove shims | `flatpak info --user` Version | none |
| `apt` | `package`, optional `repo` + `keyring` (HTTPS uris, fingerprint pin, `/etc/apt/keyrings` + `signed-by`; reject `trusted=yes` / http) | `sudo /usr/bin/apt-get install -y` / `--only-upgrade` / `remove -y` (recipe **must** set `sudo: true`) | `/usr/bin/dpkg-query -W` | none |
| `dnf` | `package` | `sudo /usr/bin/dnf install/upgrade/remove -y` (recipe **must** set `sudo: true`) | `rpm -q` | none |
| `pacman` | `package` | `sudo /usr/bin/pacman -S --noconfirm --needed` (install **and** update; single package, never `-Syu`) / `-R --noconfirm` (recipe **must** set `sudo: true`) | `pacman -Q` | none |
| `apk` | `package` | `sudo /sbin/apk add/upgrade/del` (recipe **must** set `sudo: true`) | `apk version` | none |

**Install lifecycle (Install action):** optional `pre_install` → `install` (or source default) → optional `setup` → `env.sh` + PATH refresh → optional `post_install` → PATH refresh again. **Update:** `update`/`install` → optional `setup` → `env.sh` + PATH refresh (no `pre_install` / `post_install`).

Any explicit field overrides the source default. `github-release`, `appimage`, and `deb` place bins in `~/.local/bin` (the conventional user bin dir — the one place stackr itself chooses a location). If it isn't on the user's PATH, the installed check fails and `doctor` reports it like any other app (§7.2). `deb` extracts only (`dpkg-deb -x`); it does not run `dpkg -i` or apt postinst scripts. Optional `checksum` on `appimage` / `deb` is `sha256:<hex>`, `sha512:<hex>`, or bare hex (length picks algo). When `stackr.yml` sets `require_checksum: true`, those sources without a checksum fail install.

### 4.4 Example: minimal npm app
```markdown
---
schema: 1
label: Claude Code
enabled: false
description: Anthropic's agentic coding CLI
category: ai
repo: https://github.com/anthropics/claude-code
depends: [node]
exposes:
  - { kind: cli, name: claude }
source: { type: npm, package: "@anthropic-ai/claude-code" }
---
# Claude Code
Usage notes, links, tips…
```

Bare `exposes: [claude]` still parses as `{ kind: cli, name: claude }`. Prefer structured
entries in new recipes (core apps use structured PATH kinds).

### 4.5 Example: a repo app with setup

```markdown
---
schema: 1
label: Demo CLI
enabled: false
description: Example tool built from a git checkout
repo: https://github.com/acme/demo
depends: [node]
exposes:
  - { kind: cli, name: demo }
source:
  type: repo
  ref: main
setup: |
  cd "$STACKR_DIR/repos/$STACKR_APP_ID" && npm install && npm link
---
# Demo CLI
Clones into `$STACKR_DIR/repos/demo`, then `setup` links the CLI onto PATH.
```

### 4.6 Example: a nix profile app, and the Nix bootstrap
Most core apps are nixpkgs packages in the user Nix profile. The app file only
names the attribute:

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
```

`stackr install jq` plans `nix` → `jq`. `nix` is a script app that runs the
official installer in **single-user** mode on Linux (`--no-daemon`): the store lives in
`/nix`, everything else in `$HOME`, and no daemon is needed, so it works in containers.
Creating `/nix` needs root once, so `nix` has `sudo: true`.

PATH refresh (§6.3): the `nix` app's `env:` line loads
`~/.nix-profile/etc/profile.d/nix.sh`, so profile bins are found after the fresh-shell refresh.

---

## 5. `state.json`

Ownership claims for apps stackr installed or adopted. Never the installed probe (§6.4).

```json
{
  "schema": 2,
  "apps": {
    "nix": {
      "installed_by_stackr": true,
      "installed_at": "2026-11-28T18:00:00Z",
      "how": "installed"
    },
    "jq": {
      "installed_by_stackr": true,
      "installed_at": "2026-12-12T18:00:00Z",
      "how": "adopted",
      "owner": { "provider": "apt", "package": "jq", "ref": "1.7.1" }
    }
  }
}
```

- Schema 2 adds `how: installed|adopted|legacy-unknown` and optional `owner: { provider, package, ref? }` while keeping `installed_by_stackr` for older readers. Schema-1 claims migrate to `how: legacy-unknown` until redetected. Unknown newer schemas are read-only.
- Written when a stackr install or adopt claim succeeds. Removed when a stackr uninstall succeeds **or** an adopted claim is released.
- **Adopted uninstall** releases the claim only (does not run the recipe/`apt-get remove`). Doctor **Release** does the same without touching the binary.
- **Adopted check/update** route through `owner`. System-PM owner updates are single-package and need the owner's id in `providers.allow_sudo`: apt `--only-upgrade`, dnf `upgrade -y <pkg>`, pacman `-S --noconfirm --needed <pkg>` (never `-Syu`), apk `upgrade <pkg>`. Without it the planner skips the app with a note. Owner **detection** is apt + nix only today; dnf/pacman/apk owners can update when recorded but are not auto-detected yet (#29).
- Example: the user disables `ripgrep`, but `rg` is on PATH from apt. Because `installed_by_stackr` isn't set, `doctor` reports it but doesn't run the cargo-based `uninstall` by default (§7.2).
- Writes are atomic (write to a temp file, fsync, rename).

---

## 6. Execution model

### 6.1 Running commands
- Invocation: `bash -eo pipefail -c '<command>'` (shell from settings), cwd = app dir, stdin inherited only in interactive mode.
- Every command runs with stackr's **current resolved PATH** (§6.3).
- Output streams live to the terminal (prefixed with `[id]`) and is also written to `logs/<timestamp>-<command>.log`.
- Timeouts: none for install/update/uninstall by default, 30s for version probes, 60s for checks.

### 6.2 Injected environment
`STACKR_DIR`, `STACKR_APP_ID`, `STACKR_APP_DIR`, `STACKR_OS` (`linux`/`macos`), `STACKR_ARCH` (`x86_64`/`aarch64`), `STACKR_PIN` (if set), `STACKR_TARGET_VERSION` (on update, when known), `STACKR_BIN` (path to this `stackr` binary, when available). Use environment variables, not a templating language.

**Download cache:** `stackr download <url>` (optional `--force`) resolves the URL, stores the file next to the app markdown (`$STACKR_APP_DIR/<basename>`), and skips the transfer when that file already exists. A new pin/version that resolves to a new basename downloads once; later installs reuse it. Does not take the stackr lock, so install recipes may call it.

### 6.3 PATH refresh (no configuration)
**The problem:** curl installers (rustup, bun, deno, fnm…) put their commands in their own folder and add a line to the user's shell config. That line only takes effect in a new shell. stackr is already running, so without a refresh it can't see `cargo` right after installing rust. The installed check would wrongly fail, and `cargo install ripgrep` in the same run would fail.

**The rule:** stackr sees what a fresh terminal would see. Nothing about binary locations is configured or hard-coded.

**Mechanism:** after every install, update and uninstall step, and once at the start of `doctor`, stackr starts a login + interactive child shell of the user's `$SHELL` and reads its PATH. The child starts from a **baseline** system PATH (`/usr/local/bin:/usr/bin:/bin` on Unix), not the caller's PATH, so gui / webui / terminal agree on probes:
```sh
# bash / zsh / sh
"$SHELL" -lic 'printf "__STACKR_PATH__%s__STACKR_PATH__" "$PATH"'
# fish
fish -lic 'printf "__STACKR_PATH__%s__STACKR_PATH__" (string join : $PATH)'
```
- The markers let stackr extract the value even if the shell config prints banners or other output.
- stackr replaces its own PATH with the result (deduplicated, keeping the order). Every later probe and command in the run uses it.
- If the shell fails, times out (`path_refresh_timeout`) or produces no markers, stackr keeps its current PATH and logs a warning. The run continues.
- When `$SHELL` is unset or unknown, stackr uses `bash -lic`.
- The refresh happens once per step, not per command, so a slow shell config costs about one shell startup per install.

**Shell setup stackr owns (`env.sh` / `env.fish`):** apps don't edit rc files. An app lists the
lines it needs in new shells in `env:` (the `nix` app loads `nix.sh` for `~/.nix-profile`).
After each successful install, update or uninstall, and before the refresh, stackr rewrites
`$STACKR_DIR/env.sh` from the `env` lines of the apps it installed, dependencies first, and
makes sure `~/.bashrc` and `~/.profile` (plus `~/.bash_profile`/`~/.zshrc` if present) contain
one guarded line that sources it. It also writes `$STACKR_DIR/env.fish` (imports exports from
`env.sh` via bash — no fish plugin required) and ensures `~/.config/fish/config.fish` sources
that file. Those guarded lines are the only rc edits stackr makes. An app's `setup` runs before
this refresh (build steps in a clone still see the recipe cwd). An app's `post_install` runs
after this refresh, so it can use what the install just put on PATH.

**Limit stackr can't change:** a program can't modify the PATH of the terminal that launched it. If PATH changed during a run, stackr finishes with:
`PATH changed — open a new terminal or run: exec $SHELL`

### 6.4 Installed check
"Installed" is always **probed**, never read from `state.json`.

1. If the app has **no** PATH `exposes`: it is installed when its `version` command exits 0 and prints a version (after PATH refresh).
2. If the app has one or more **PATH** `exposes` (`cli` / `gui`, or bare strings): **every** name must resolve on the refreshed PATH (`which`-style, no shell). When a version probe exists, it must **also** succeed and print a version — so a shim on PATH (e.g. rustup’s `cargo` proxy before a toolchain) does not count as installed. Service-kind exposes (`webui` / `api` / `openapi` / `mcp`) are **not** part of this probe; they select what `stackr-services` may start/stop.

After an install or update step, stackr refreshes PATH (§6.3) and runs the installed check. If the install command exited 0 but the check fails, the step is reported as (example):
`rust: install command succeeded, but 'cargo' is not on PATH in a new shell — the installer didn't add it to your shell config.`
That counts as a failure, so dependents are skipped (§6.5).

stackr does **not** edit the launching terminal's PATH. It rewrites `$STACKR_DIR/env.sh` and ensures shell rc sources that file (§6.3). A name already on PATH from another app or a foreign install can still satisfy the PATH half of the probe — doctor / `adopt` / provenance cover ownership (§5, §7.2).

### 6.5 Plans and dependencies
- Every mutating command builds a `Plan` in core first: an ordered list of `Step { app, action: Install|Update|Uninstall|Purge, command, reason }`. The CLI prints it, confirms it (unless `--yes`), then executes it. `--dry-run` prints the plan and exits 0.
- Build a graph from `depends`, topologically sort it, and reject cycles with the cycle path in the error.
- `enable X` also enables X's disabled dependencies and says so.
- `disable X` / `uninstall X` refuses if enabled apps depend on X. It lists them and suggests `--cascade`.
- If a step fails, its dependents in the plan are **skipped**. Independent apps keep going.

### 6.6 Concurrency and failure
- Mutating commands take an exclusive advisory lock on `.lock`. A second run fails fast with "another stackr is running (pid N)".
- Installs, updates and uninstalls run **sequentially**. Package managers don't tolerate parallel runs. Probes and checks run in parallel (`jobs`).
- The run ends with a summary table: ok / failed / skipped, with log paths.
- Exit codes: `0` ok, `1` error, `2` usage error, `3` partial failure, `10` `check --exit-code` found updates.

---

## 7. CLI

Global flags: `--dir <path>`, `-y/--yes`, `--dry-run`, `--json` (machine output on read commands), `-v/--verbose`, `-q/--quiet`, `--no-color` (also respects `NO_COLOR`).

| Command | Behavior |
|---|---|
| `stackr list [--enabled\|--disabled\|--installed]` | Table: id, label, enabled, installed (probed), current version, pin, latest (from cache only, no network), notes (`platform n/a`, `invalid`). |
| `stackr info <id>` | Frontmatter summary, resolved commands (after source defaults), file path, and the rendered Markdown body. |
| `stackr enable <id>... [--install]` | Sets `enabled: true` in each app file and auto-enables deps. Unknown id → error with a fuzzy "did you mean". With `--install`, installs right away. Otherwise prints `run: stackr install`. |
| `stackr disable <id>... [--uninstall] [--purge] [--cascade]` | Sets `enabled: false`. Optionally uninstalls/purges immediately. |
| `stackr setup` | Interactive wizard (§7.1). |
| `stackr install [<id>...] [--force]` | No args: install every enabled app that isn't installed. With ids: enable them (+deps) and install. Already-installed apps are skipped unless `--force`. |
| `stackr adopt <id>... [--reinstall] [--allow-unmanaged]` | Claim a PATH install into `state.json` when ownership is proven (or detected apt/nix owner). Unknown bare binaries need `--allow-unmanaged`. `--reinstall` force-uninstalls then installs with stackr. |
| `stackr uninstall <id>... [--purge] [--cascade]` | Runs `uninstall` (then `purge` if `--purge`) and sets `enabled: false`. Purge is per command. For mixed purge/no-purge, run two commands. |
| `stackr check [<id>...] [--refresh] [--exit-code]` | Latest vs. current for enabled+installed apps (or the given ids). Skips apps where current == pin. Uses the cache unless `--refresh`. `stackr check stackr` checks stackr itself. |
| `stackr update [<id>...] [--ignore-pin]` | Runs check, shows apps with updates, multi-select prompt (default all; `--yes` takes all), then runs `update` (or `install` if `update` is empty) and re-probes. `stackr update stackr` self-updates, then runs core sync (§9). |
| `stackr doctor [--fix]` | Read-only diagnosis by default. `--fix` prompts per issue, `--fix --yes` applies the default fix for each (§7.2). |
| `stackr core sync [--replace-all\|--keep-all]` | Run core sync manually (§9.2). |
| `stackr app new <id>` | Scaffolds `apps/<id>/<id>.md` with every field commented and `enabled: false`. |
| `stackr app validate [<id>...]` | Schema + semantic checks (id/dir match, required-or-defaulted commands, `exposes` or `version` present, regex compiles, deps exist, no cycles). Warns when a `services:` entry had its expose link synthesized. Gives agents a feedback loop. `--json` output (includes `warnings`). |
| `stackr app diff <id>` | Diff the user's file against the embedded core version, ignoring `enabled` and `pin`. Core apps only. |
| `stackr app reset <id>` | Replace the file with the embedded core version, keeping `enabled` and `pin` and writing a `.bak`. Asks for confirmation. |
| `stackr app edit <id>` / `app path <id>` | Open in `$EDITOR` / print the path. |
| `stackr schema` | Prints the JSON Schema for app frontmatter (generated from the Rust types with `schemars`). |
| `stackr dir` | Prints the resolved stackr directory (§2.2) and does not create it. |
| `stackr skills list\|add\|remove\|update\|sync\|install` | Manage agent skills via `stackr.yml` `skills:` + `npx skills` (§11.2). `install` aliases `sync`. Needs Node on PATH. |
| `stackr packages list\|add\|remove` | Desired-state package names in `stackr.yml` `packages:` (default empty). Portable across machines. |
| `stackr providers prefer [id…]]` | Show or set ordered `providers.prefer` (install resolution order). |
| `stackr search <query>` | Search host PMs when present (apt/dnf/pacman/apk) and portable PMs always (nix/brew/npm/cargo/flatpak), plus matching custom recipes. |
| `stackr install-package <name> [--provider <id>]` | Resolve `<name>` via prefer order (or only `<id>`, which must be an active source; no fallback) and install without a recipe; record ownership in `state.json`. |
| `stackr apply` | Install every `packages:` entry (headless with `--yes`). Bootstraps core `nix` first when nix is preferred/enabled but missing. |

### 7.1 `stackr setup` flow
1. **Select apps.** Multi-select of all apps for this platform, grouped by category, pre-checked = currently enabled. Space toggles, enter confirms.
2. **Compute diff.** to_install = enabled and not installed. to_uninstall = newly disabled and installed. Dependency rules from §6.5 apply. Auto-added deps are shown.
3. **Choose purges.** If to_uninstall isn't empty: multi-select "also purge data for…", listing only apps that have a `purge` command. Nothing is pre-checked.
4. **Confirm.** Show the full plan and ask y/N.
5. **Run.** Write the `enabled` lines, then run uninstalls (with chosen purges), then installs in topological order. Print the summary.

Use a prompt library (`inquire` or `dialoguer` multi-select) for v1, **not** a full `ratatui` TUI. Revisit ratatui only if the UX needs it.

### 7.2 `doctor` checks
`doctor` refreshes PATH once (§6.3) before probing, so results match a new terminal.

| Issue | Default `--fix` action |
|---|---|
| Enabled, not installed | install |
| Disabled, installed, `installed_by_stackr` | uninstall (no purge) |
| Disabled, installed, not by stackr | adopt (claim) / reinstall with stackr / uninstall anyway / leave |
| Enabled, installed, not by stackr | adopt / reinstall / leave |
| Install recorded in state, but PATH exposes / version probe fails | report "missing — reinstall?" → install if enabled |
| Enabled app with a disabled dependency | enable dependency |
| Invalid app definition | report with validation errors |
| Platform mismatch for an enabled app | report |
| `.core-version` behind the binary | run core sync |
| Enabled app PATH command shadowed (foreign hit wins; stackr-managed copy later on PATH) | leave (informational) |

---

## 8. Versions

### 8.1 Extraction
Run the version command. Take stdout (falling back to stderr). If `version_regex` is set, use its capture group. Otherwise take the first match of
`v?(\d+\.\d+(?:\.\d+)?(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?)`.
Normalize to semver (pad a missing patch with `.0`, strip leading `v`).

### 8.2 Comparison
Use the `semver` crate. If either side doesn't parse, fall back to string equality and report "differs" rather than "newer".

### 8.3 Latest-version lookups
- `github:` uses `/repos/{o}/{r}/releases/latest` (tag → version). Sends `Authorization` if the configured token env var is set. Unauthenticated GitHub API access is heavily rate-limited, so cache aggressively.
- `npm:` uses the npm registry. `crates:` uses the crates.io API.
- Results are cached in `cache/checks.json` with `checked_at`. Cache hits within `check_ttl` skip the network.
- Network errors produce a per-app "check failed" result and never abort the run.

---

## 9. Self-management and core sync

### 9.1 Self-update (`stackr` reserved id)
- `stackr check stackr` compares the running version to the latest GitHub release.
- `stackr update stackr` detects how stackr was installed from the canonicalized `current_exe()`:
  - path inside `node_modules` → run or print `npm i -g <pkg>@latest`
  - path under `~/.cargo/bin` → verify the latest signed release, then `cargo install stackr-cli --locked --force --version X.Y.Z` and, on Linux, the same for `stackr-gui`
  - otherwise (release binary) → download the matching release asset, verify the minisign signature over the release `SHA256SUMS` with the embedded public key, check the asset against it, replace atomically (`self_update`/`self-replace` crates **[verify]**).
- After replacing itself, it runs the **new** binary's `stackr core sync`, so the new core apps are used.

### 9.2 Core sync
Runs on first run (no `apps/` yet), after `update stackr`, via `stackr core sync`, and automatically at startup when `.core-version` ≠ the running version. Startup sync happens only in interactive mode. Otherwise stackr prints a notice and continues.

For each embedded core app:

| Situation | Action |
|---|---|
| Not in `apps/` | Copy it in with `enabled: false`. Report "new core app: <id>". |
| In `apps/`, identical when `enabled` and `pin` are ignored | Nothing. |
| In `apps/`, different when `enabled` and `pin` are ignored | **Prompt** (below). |

**Prompt for changed apps:** one multi-select listing every changed core app (with enabled/installed status). Selected apps are replaced, unselected ones are kept. The prompt offers `stackr app diff <id>` for viewing changes. On replace:
1. Copy the user's current file to `<id>.md.bak`.
2. Write the new core file.
3. Write back the user's previous `enabled` and `pin` values.
4. **Do not uninstall or reinstall.** The installed tool keeps working, and the new recipe takes effect at the next `update`. Exception: if `source`, `install` or `uninstall` changed and the app is installed, stackr says so and offers a reinstall (default: no). A reinstall is done in this order: old `uninstall` → new `install`.

Non-interactive (`--yes` or no TTY): keep all changed files and list them, unless `--replace-all` is given. Core apps that were removed upstream are left in place and reported.

Finally, write `.core-version`.

---

## 10. Implementation

### 10.1 Repository
```
stackr/
├── LICENSE                    # GNU GPL v3 (GPL-3.0-only); name GitHub detects
├── dist-workspace.toml        # cargo-dist at git root; members = cargo:src
├── VERSION                    # one semver line; CI writes it
├── src/
│   ├── Cargo.toml             # Rust workspace (not at git root)
│   ├── Cargo.lock
│   ├── .cargo/config.toml     # target-dir = ../build/stackr
│   ├── stackr-core/           # lib — ALL logic, no terminal I/O, no prompts
│   ├── stackr/                # bin package stackr-cli — clap, prompts, tables
│   ├── stackr-gui/            # Linux window (gpui); runs CLI, no stackr-core
│   ├── stackr-mcp/            # stdio MCP package
│   ├── stackr-mcp-server/     # HTTP MCP package
│   ├── stackr-services/       # service manager package
│   ├── stackr-webui/          # Nuxt stackr-webui
│   ├── stackr-website/        # docs site (Docus)
│   └── npm/                   # @jasenmichael/stackr
├── build/                     # git-ignored; mirrors src/ (stackr, stackr-website, stackr-webui, …)
├── core-apps -> src/stackr-core/core-apps
├── skills/                    # agent skills (repo root; `stackr skills` / npx)
├── docker/                    # Dockerfiles + compose + .dockerignore (docs/docker.md)
├── docs/                      # human guide (website generates from these)
├── tests/e2e/                 # E2E scripts + fixture data (images in docker/)
├── AGENTS.md
└── .agents/
```

**License:** `GPL-3.0-only` (single root `LICENSE`). Crates and `@jasenmichael/stackr` declare the same SPDX.

**Brand:** dark zinc (default) + optional light mode; stack pink `#F3C6B6` + turquoise
`#2EC4B6` + ginger `#D9621C` (alerts use turquoise, not amber/yellow);
IBM Plex — `stackr-gui`, `stackr-webui`, and the docs site
(`src/stackr-website/app.css`) share the same tokens.

**Packages** (not “companions”): `stackr-gui`, `stackr-mcp`, `stackr-mcp-server`, `stackr-services`, `stackr-webui` are workspace packages / release binaries that ship on the same tag as the CLI (§12b / §13).

### 10.2 Core API shape (so API/GUI can come later without refactoring)
- `Stackr::open(dir) -> Stackr` loads settings, apps and state.
- `stackr.status(ids) -> Vec<AppStatus>` (probe), `stackr.check(ids, refresh) -> Vec<CheckResult>`.
- `stackr.plan_install(ids, opts) -> Plan`, `plan_uninstall`, `plan_update`, `plan_setup(selection, purges)`, `doctor() -> Vec<Issue>`, `issue.fix_plan()`, `core_sync_preview() -> CoreSyncReport`, `apply_core_sync(choices)`.
- `stackr.execute(plan, sink: impl EventSink) -> RunReport`. Events: `StepStarted`, `Output{app, line, stream}`, `PathRefreshed{changed}`, `StepFinished{status, duration}`, `PlanFinished`. The CLI prints them; GUI / webui / MCP consume the same reports (webui live stream: WebSocket `/ws/run`, SSE `/api/run-stream`).
- `stackr.set_enabled(ids, bool)` / `set_pin(id, Option<String>)` do the line-level frontmatter edits (§4.1).

### 10.3 Crates in use (see `src/Cargo.toml`)
`clap` (derive), `serde`, `serde-saphyr` (YAML), `schemars`, `semver`, `regex`, `ureq` (rustls),
`which`, `inquire`, `comfy-table`, `include_dir`, `dirs`, `std::fs` file lock (no `fs4`),
`similar`, `anyhow` + `thiserror`, `termimad`, `strsim`, `minisign` / `minisign-verify`,
`assert_cmd` + `tempfile` + `wiremock` (tests). GUI: `gpui` 0.2.2. Packages: clap/serde only
stubs where noted. Frontmatter `enabled`/`pin` edits are hand-written (no YAML rewrite).

### 10.4 Testing
- **Unit:** frontmatter parsing, schema validation, source-default resolution, version extraction (table of real-world `--version` outputs), semver compare, topo sort and cycles, STACKR_DIR precedence and `~` expansion, **`enabled`/`pin` line edits leave the rest of the file byte-identical**, core-sync comparison that ignores `enabled`/`pin`, PATH marker extraction from noisy shell output.
- **Integration (no network):** temp `STACKR_DIR` + fixture apps whose install commands drop a script into a temp bin dir **and add that dir to a temp shell rc**. The test sets `HOME`/`SHELL` so the PATH refresh picks it up. This proves §6.3 end-to-end. Cover every command, failure isolation, dependent skipping, "install succeeded but not on PATH", lock contention, `--dry-run` making no changes, `--json` output shapes, and core sync (new / unchanged / changed+replace / changed+keep, with `enabled`/`pin` preserved and `.bak` written).
- **HTTP:** a `RegistryClient` trait. Mock it in tests (`wiremock`).
- **E2E (manual or CI gate):** Docker image (Debian + Ubuntu) runs `stackr install --yes` on the real core apps, then `doctor`, `check`, `uninstall --purge`.

### 10.5 Distribution
- `dist` builds GitHub Releases with per-archive sha256 files, artifact attestations and an
  npm package that downloads per-platform binaries. The release workflow adds a minisign-signed
  `SHA256SUMS` (docs/release.md). Host signing uses Rust (`sign_release` / `verify_release`); no
  apt `minisign` on the runner.
- CLI targets: `x86_64`/`aarch64` Linux **musl** and `x86_64`/`aarch64` macOS. Published
  asset names are short: `stackr-<arch>-linux.tar.gz` /
  `stackr-<arch>-darwin.tar.gz` (no `-cli`, `unknown`, or `musl` in the asset name;
  rename after cargo-dist; leftover check is CLI-name-only so package archives keep
  cargo-dist names; all four short CLI archives required before publish; install.sh /
  npm / self-update share that contract; see docs/release.md).
- Package archives (job `build-packages`): `stackr-gui`, `stackr-mcp`, `stackr-mcp-server`,
  `stackr-services`, `stackr-webui` as `<bin>-<arch>-unknown-linux-gnu.tar.gz` on the **same tag**.
  `stackr gui|webui|mcp|mcp-server|services` install like self-update when the binary is missing.
- The user-visible name is `stackr` everywhere. `stackr` is taken on crates.io and npm, so:
  - shell: our own `scripts/install.sh`, published at the docs site root and as the `install.sh` release asset:
    `curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh`
  - npm: `npm i -g @jasenmichael/stackr` (`GPL-3.0-only`)
  - cargo: `cargo install stackr-cli` (installs the `stackr` binary; crates `GPL-3.0-only`)

### 10.6 Core apps
All ship with `enabled: false`. Nearly all install through `nix profile` (nixpkgs) or as
global npm packages, so they persist when `/nix` and `$HOME` are mounted (§12).

- **Bootstrap:** `nix` (official installer, single-user, `sudo: true`); `brew`
  (Homebrew official installer; Linux falls back to `$HOME/…` `--path` without root;
  default `/home/linuxbrew` / macOS prefixes may still use sudo inside the installer);
  `flatpak` (CLI via `source: nix`; apps use typed `source: flatpak` with `--user`).
- **Runtimes and toolchains (`source: nix`):** `node`, `bun`, `deno`, `go`, `python`, `uv`, `mise`,
  `rustup`; plus `cargo` (script: stable toolchain via rustup).
- **CLI tools (`source: nix`):** `git`, `gh`, `ripgrep`, `fd`, `jq`, `yq`, `just`, `direnv`,
  `cloudflared`, `age`, `sops`, `ffmpeg`, `herdr`.
- **AI agents:** `claude-code`, `codex`, `gemini-cli`, `opencode`, `openclaw`, `pi`,
  `pi-pocket`, `omniroute`, `paperclip`, `pnpm` (npm); `cursor` (script: official
  desktop AppImage/`.deb`/`.dmg` via `stackr download` beside the app file, plus
  the agent CLI installer); `hermes` (official script); `orca` (AppImage from
  GitHub releases).
- **System services (`sudo: true`, official scripts):** `docker`, `ollama`, `tailscale`.

`nix` → `node` → `claude-code` in one run is the canonical test of the PATH refresh.
.agents/docs/decisions.md records each choice and the apps that were researched but not added.

---

## 11. Agent support

### 11.1 `AGENTS.md` (repo root, for agents working ON stackr)
Covers the crate layout, the "core has no I/O" rule, how to run tests, the app-file schema (pointing to `stackr schema`), conventions (errors via `thiserror` in core and `anyhow` in the bin, no `unwrap` outside tests), and the definition of done (`cargo fmt`, `clippy -D warnings`, tests pass, `app validate` passes for all core apps, all core apps have `enabled: false`).

### 11.2 Agent skills (for agents USING stackr on a user's machine)
Skill content for this repo lives in root `skills/`. Desired packages are listed in
`stackr.yml` `skills:`. Users install with `npx skills`, or with `stackr skills`
(CLI / MCP / gui / webui), which runs `npx skills` under the hood (add / remove /
update / sync). Missing Node → install/enable the `node` app via stackr, then continue.
stackr’s own skills are package `jasenmichael/stackr`. After sync, agents find them under
`~/.agents/skills` and other homes `npx skills` links (Claude, Cursor, etc.).

- **`stackr-new-app`** — Input: an app name, plus optional docs URL or instructions. Steps: run `stackr list --json` to avoid duplicates → research the official install method → pick the simplest `source` type (prefer npm/cargo/nix/github-release/appimage/deb/flatpak over script; `apt` only with `sudo: true`) → `stackr app new <id>` → fill in the frontmatter (full `exposes` catalog: prefer `{ kind: cli|gui, name }` and service-kind links; `services:` when needed) and a concise body → loop `stackr app validate <id>` until it's clean → `stackr info <id>` → tell the user the file path and the command (`stackr install <id>`), or install it if the user asked. Rules: never use `curl | bash` from unofficial sources, use the official installer URL only, and always fill in `uninstall`.
- **`stackr-app-improve`** — Input: an id. Reads the app file and its `docs`/`repo`/`website`, fills in missing fields (`check`, `purge`, `exposes` catalog, `docs`, `platforms`), tightens the version regex by actually running `version`, and validates. Never changes `enabled` or `pin`.
- **`stackr-troubleshoot`** — Input: optional app id / symptom. Steps: `stackr doctor --json` → read newest `$STACKR_DIR/logs/*` → `info` / `app validate` when an id is known → explain each issue with evidence and the smallest fix → mutate only with user consent (`--dry-run` first). Never send sudo passwords through MCP.
- **`stackr-migrate-apps`** — After a stackr upgrade (or newer binary vs disk): preview/apply `stackr core sync` (typically `--replace-all`) so core recipes match the running binary; validate; leave removed-upstream apps in place unless asked. Consent before writes. Hand off residual upstream bugs to `stackr-create-issue`.
- **`stackr-create-issue`** — When an agent hits a **real** error/bug/misconfiguration while using stackr (CLI/MCP/UI→CLI): investigate → explain in-session → offer ignore / local fix / file issue (optional local workaround). Open `jasenmichael/stackr` issues only with consent, with repro + **proposed fix in code**. Not for vague features. Prefer migrate/troubleshoot first. Requires `gh` for create.

---

## 12. Containers, VMs and a shared home directory

Core apps are Nix packages (`nix profile`) and npm globals on that profile's Node.js, so
what they need persisted is **`/nix` and `$HOME`**:
- **`/nix`:** the store, where every package's files live.
- **`$HOME`:** `~/.stackr` (app files and `enabled` choices), `~/.nix-profile` and
  `~/.local/state/nix`, `~/.nix-profile`,
  `~/.local/bin`, `~/.npm-global` (npm prefix), `~/.cargo`/`~/.rustup`, and the
  shell config lines installers added.
- **Never persists:** apt/deb packages, anything installed with `sudo` (the `docker`,
  `ollama`, `tailscale` services).
- **Can break even if it persists:** glibc-linked binaries from a different distro, and a
  different CPU architecture. Nix packages carry their own libc, so they don't have this problem.

With only `$HOME` mounted, `~/.nix-profile` points at store paths that don't exist. Because
"installed" is always probed, those apps simply show up as **"enabled, not installed"**, and
`doctor --fix --yes` or `stackr install --yes` in a container entrypoint reinstalls only
what's missing. docs/docker.md has the recommended mounts and an example.

---

## 12b. Packages and services

See change `0008-companions-webui-mcp-services`, change `0009-core-app-services`, and ADR 0004. Implemented summary:

- **`exposes`** (§4.2.1) is the catalog. Service-kind entries (`webui` / `api` / `openapi` / `mcp`) tell agents and `stackr-services` **which** processes exist; each must set `service:` to a `services:` id.
- **`services:`** is the only place a long-running process is defined: optional `label`, `type` webui|api|openapi|mcp, `start`, optional `port`/`url`/`cwd`/`health` (HTTP URL; start waits for 2xx; status may be `unhealthy`), optional hooks `pre_start` / `post_start` / `pre_stop` / `post_stop`. Md is source of truth. List id `app/svc`. An app may declare several. Load synthesizes a matching expose when only `services:` is present (validate warns; core apps declare both sides).
- PATH kinds on `exposes` are unrelated to start/stop; they feed the installed probe (§6.4) and the catalog for CLIs/GUIs.
- `$STACKR_DIR/config/apps/<id>.yml` holds user overrides (`cwd`, `service_env`, per-service port/url).
- Standalone services: `$STACKR_DIR/services/<id>/service.yml` (same optional hooks + `health`).
- **Core service** `mcp-server`: `stackr services` lists and Start/Stops it (CLI / agents). Config `mcp-server.yml`, status `run/mcp-server.yml`. **Both UIs put MCP only on Settings** (edit/save + Start/Stop + URL) — not on the Services page.
- Standalone services: `$STACKR_DIR/services/<id>/service.yml` (same optional hooks; not a stackr app).
- Packages: `stackr-webui`, `stackr-mcp` (stdio), `stackr-mcp-server` (HTTP), `stackr-services`. No `stackr-api` binary. Mutate via CLI wrappers.
- Flat configs beside `stackr.yml`: `mcp-server.yml` (HTTP MCP bind; both UIs edit/save);
  `webui.yml` (reserved name, not consumed yet). Runtime under `run/`.
- Reserved ids also include `mcp`, `mcp-server`, `services`.
- Release: same GitHub Release / `VERSION` as the CLI. Archives are
  `<bin>-<arch>-unknown-linux-gnu.tar.gz` for gui, mcp, mcp-server, services, and webui.
  `stackr webui|mcp|mcp-server|services` install like `stackr gui` (signed download into
  `~/.local/bin`). Webui host path: installed release binary → bun → pnpm (prompt
  `stackr install pnpm`). Users never need Cargo for packages.

## 13. Front ends and packages (shipping)

Canonical rules for services + packages: **§12b** and ADR 0004. This section is the
user-facing install/run story.

### 13.1 Web UI (`stackr webui`)
`stackr-webui` is a Nuxt app under `src/stackr-webui`. It runs the `stackr` CLI (wrappers); it does
not link `stackr-core` for install/update/uninstall. Mutating runs stream CLI output live over
WebSocket `/ws/run` (SSE `/api/run-stream` fallback); dry-run plans stay on `POST /api/run`.
For `sudo: true` apps it matches the GUI: plan confirm → password dialog → CLI with
`STACKR_SUDO_PASSWORD_STDIN=1` and one password line on `sudo needed:` (password not stored or
logged; scrubbed from streams). Host path: release binary (Bun `--compile` preferred in release
CI via `STACKR_WEBUI_REQUIRE_COMPILE=1`) → bun → pnpm (prompt `stackr install pnpm`). Dev:
`STACKR_WEBUI_DIR` or a checkout's `src/stackr-webui`. Default listen
**`http://127.0.0.1:7437`** (dev and prod; override with `PORT` / `NITRO_PORT`). Not 3000. Local
docs site (`src/stackr-website`) uses **7438**.
**gui ≡ webui:** same pages and same UI elements (Dashboard Versions + metric tiles including
Doctor and Services up). Contract: [spec-ui.md](.agents/docs/spec-ui.md).

**Historical:** an earlier §13.1 draft was one `stackr serve` axum+HTMX binary linking core, or
Bun+Elysia over a Rust API. That is **superseded** by §12b (split packages, no `stackr-api`).

### 13.2 Desktop GUI (`stackr gui`)
`stackr-gui` is in the repo (`cargo run --manifest-path src/Cargo.toml -p stackr-gui`). It is a gpui 0.2.2 window from crates.io,
not a checkout of Zed. It runs the `stackr` CLI and does not link `stackr-core`. It does not run
`sudo` itself. Same UI contract as webui ([spec-ui.md](.agents/docs/spec-ui.md)); window
mechanics: [spec-gui.md](.agents/docs/spec-gui.md). Brand icon: pink/turquoise/ginger stack on navy
`assets/icon/stackr.png` (`assets/icon/README.md`), shared with webui favicon/`icon.png`
and the in-window mark; prod install writes
`stackr-gui.desktop` + hicolor icons under `~/.local/share`. The release builds
`stackr-gui-<arch>-unknown-linux-gnu.tar.gz` next to the short-named CLI archives (job `build-packages`).
When missing, `stackr gui` downloads that archive for the running CLI version, verifies the
release signature, installs to `~/.local/bin`, and opens it. A cargo-installed CLI instead runs
`cargo install stackr-gui --locked --force --version <CLI version>`. `--dry-run` prints the URL
or that command. `scripts/install-gui.sh` builds a git checkout only (docs/development.md).

### 13.3 Other packages (`mcp`, `mcp-server`, `services`)
`stackr mcp`, `stackr mcp-server`, and `stackr services` install like `stackr gui` (signed
release archive into `~/.local/bin` for the matching `VERSION`). Reserved ids: `webui`, `gui`,
`mcp`, `mcp-server`, `services` (and `stackr`).

---

## 14. Milestones and acceptance criteria

| M | Scope | Done when |
|---|---|---|
| **M0** | Workspace, dir resolution, settings/state load, embedded core apps + core sync (copy new as disabled), app loading, `list`, `info`, `app new/validate/path/edit`, `schema` | `app validate` passes on all core apps. STACKR_DIR precedence and first-run sync are tested. |
| **M1** | Runner, injected env, PATH refresh, installed check, plans, deps graph, lock, logs, `enable/disable/install/uninstall` (`--purge`, `--cascade`, `--dry-run`), `script`/`npm`/`cargo` sources | Fixture suite green, including the rc-file PATH refresh test and "succeeded but not on PATH". `enabled` edits leave files byte-identical otherwise. |
| **M2** | Version extraction, check shorthands, cache, `check`, `update`, pins. **M2b:** `github-release` source | Version table tests pass. Mocked registries. Pin skip/override tested. |
| **M3** | `setup` wizard, `doctor` (+ `--fix`) | Every doctor issue in §7.2 has a test. Setup plan computation is unit-tested (prompt layer thin). |
| **M4** | Self-update, changed-core prompt + `app diff/reset`, `skills` via npx/`stackr.yml`, dist pipeline, docs, Docker E2E | Core sync replace/keep paths tested with `enabled`/`pin` preserved. Release installs via shell installer, cargo and npm on Linux + macOS. E2E container run green. |
| M5+ | Packages (gui/webui/mcp/mcp-server/services), services on md | §12b / §13 / ADR 0004. GUI shipped; other packages scaffold + release packaging. |

---

## 15. Decisions in this spec
1. `enabled` and `pin` live in the app file. stackr edits only those two lines, without re-serializing.
2. Core apps are embedded in the binary and copied into `apps/` as disabled. stackr reads only `apps/`. Changed core apps prompt for replacement, keep `enabled`/`pin`, and write a `.bak`. Replacement doesn't reinstall unless the install method changed and the user agrees.
3. **`exposes` is the catalog** of what an app offers (PATH commands and/or service links). **Installed** is probed: no PATH exposes → `version`; with PATH exposes → all names on a fresh login-shell PATH **and** `version` succeeds when a version probe exists. No binary-location config. Service-kind exposes do not participate in the PATH probe; they select start/stop targets via `services:`.
4. `state.json` only records which apps stackr installed (ownership). `adopt` / provenance classify foreign PATH hits; they do not redefine "installed".
5. Purge is the `--purge` flag (plus a per-app toggle in `setup`). The `id::purge` syntax was dropped.
6. `stackr.yml` holds global settings only. The CLI writes surgical `skills:`, `providers:`, and `packages:` blocks; UIs may save user edits. Ordinary PM packages do not require a Markdown recipe; recipes remain for custom/non-indexed software and richer app lifecycle.
7. `install <id>` also enables the app.
8. `services:` is the only process definition; service-kind `exposes` are link-only (`kind` + `service`).
9. Linux and macOS are both in scope (`platforms` on recipes; CI runs `cargo test` on both).

## 16. Open questions
- Should `uninstall` of an app not installed by stackr be allowed without `--force`? (doctor already offers uninstall-anyway / adopt / reinstall / leave.)
- Should `stackr` refuse to run as root, or only warn? (today: warns on `sudo: true` apps; does not refuse the whole CLI.)
- Should PATH expose objects gain an optional human `label` (separate from `name`), or keep `label` only on `services:`?

## 17. Stacks

A **stack** is a directory of app definitions (same shape as `core-apps/`), from a
local path or git URL, optionally with `stack.yml`. Adding/syncing **copies** apps
into `$STACKR_DIR/apps/` (design principle: stackr still reads only `apps/`).
Provenance lives in `$STACKR_DIR/stacks.json`. Collisions with core / another stack /
user apps are refused unless `--on-conflict keep|replace`.

Commands: `stackr stack add|list|sync|remove`. Human guide: [docs/stacks.md](docs/stacks.md).
Full rules (sources, manifest, sync table, backups):
[.agents/docs/spec-stacks.md](.agents/docs/spec-stacks.md). **SPEC.md wins** if that
addendum disagrees.