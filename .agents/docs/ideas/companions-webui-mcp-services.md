# Packages: webui, MCP, services, per-app user config

Status: Accepted into SPEC §12b / ADR 0004 / change 0008 (2026-11-30). Runtime and
release packaging shipped through `v0.3.0`. UI parity / Settings save continue on PR #11
(`release v0.4.0`).

## Problem Statement

How might we give stackr a local web UI, agent MCP (stdio + HTTP), and a servdeck-class service manager — all version-matched, driven by the CLI, with per-app user config editable in UI or files — without linking frontends to `stackr-core` for mutations?

## Recommended Direction

Split packages under `src/` (mirroring crates/npm/website). **No `stackr-api` binary.** Nuxt server inside `stackr-webui` owns websockets and UI live updates. Mutations and probes go through CLI wrappers (shell out to `stackr`). Services lifecycle is `stackr-services` (port of servdeck ideas). MCP splits into two packages from one concern area:

| Package | Role |
| --- | --- |
| `stackr-cli` | Existing. Adds commands/flags to start packages and combos. |
| `stackr-webui` | Nuxt server + coupled client. Looks like GUI. First-run dep check; self-update; start/stop/monitor services including mcp-server. |
| `stackr-mcp` | **stdio MCP CLI only** — agents spawn it; no long-lived server. |
| `stackr-mcp-server` | **HTTP MCP** — own process; start/stop independently or from webui; webui only monitors + can control. |
| `stackr-services` | Service manager (servdeck successor). Stopping the manager does **not** stop managed services; re-adopt on boot. |
| `stackr-gui` | Unchanged unless package boundaries force a tweak. |

### Config layout (locked)

Flat files in `$STACKR_DIR` next to `stackr.yml` (not one mega-config):

```text
$STACKR_DIR/
  stackr.yml                 # core settings (CLI never auto-writes; UIs may save)
  state.json
  apps/<id>/<id>.md          # recipe + defaults (core sync / user apps)
  config/apps/<id>.yml       # user overrides (UI or hand edit)
  webui.yml
  mcp-server.yml
  services.yml               # or services/ folders if registry grows (servdeck-style)
  run/                       # pid/status for monitors (not hand-edited)
  env.sh, logs/, cache/, …
```

**Source of truth:** the app **md** (`core-apps/…` → `$STACKR_DIR/apps/<id>/<id>.md`) defines the app **and** any services it exposes. Services are part of that app config, not a parallel SoT.

**User settings** (`$STACKR_DIR/config/apps/<id>.yml`): optional. Holds (a) **overrides** of selected md fields, and (b) **user-only** knobs that do not belong in the recipe (secrets, machine-local ports, personal cwd, UI prefs). Missing user file → md alone. Core sync updates the md; **never** overwrites user settings. stackr still only auto-edits `enabled:` / `pin:` in the md.

**Note:** md `env:` stays **shell rc lines** for `env.sh`. Process env for a running service is user-oriented (`service_env` in user settings, or only if a recipe truly needs a default).

### Services in the app md (SoT)

Shipped in `core-apps/<id>/<id>.md`, installed/updated into `$STACKR_DIR/apps/<id>/<id>.md`. Same frontmatter as today, plus `services:`.

```yaml
# apps/opencode/opencode.md — source of truth
services:
  - id: default
    type: webui          # webui | api | openapi | mcp
    start: opencode serve --hostname 127.0.0.1 --port 4096
    port: 4096
    url: http://127.0.0.1:4096/
```

- No `services:` → install-only CLI app (most core apps today).
- Authors own start command, types, default ports in the md.

### Per-app user settings (`config/apps/<id>.yml`)

Not a second app definition. Overrides + local-only fields.

```yaml
# ~/.stackr/config/apps/opencode.yml
cwd: ~/.local/share/opencode
service_env:
  OPENCODE_THEME: dark
services:
  - id: default          # matches md service id
    port: 4100           # override listen port on this machine
```

- UI edits user settings (and `enabled`/`pin` via existing md line edits); does not rewrite the recipe body as SoT.
- Host-only services (not a stackr app) stay in `stackr-services` registry, not under `config/apps/`.

### Services (`stackr-services`) — from servdeck

Port the servdeck model that matters; leave Nuxt UI to webui where possible.

**Keep from servdeck SPEC:**
- Service types for host installs: start with **command**; add docker/compose/systemd as later (servdeck has all four).
- **Interface/service kinds for stackr:** `webui`, `api`, `openapi`, `mcp` (Bros-style labels on what a running thing exposes).
- Lifecycle: start/stop/restart/(down); status states; logs follow; re-adopt after manager restart; **manager stop ≠ kill services**.
- Loopback default; mutating guards; OpenAPI; live push (websockets into webui).
- Config: service folder + `service.yml` OR flat entries in `services.yml` for simple cases — prefer **servdeck folders** under `$STACKR_DIR/services/<id>/` when bringing full manager (compose files beside config). Confirm in spec.

**Stackr apps with services:** resolved start uses user `cwd`/`env` + recipe `exposes`/declared start. Webui dashboard lists both “stackr app services” and “host services.”

**MCP-server** is one managed service (type `mcp`) with config in `mcp-server.yml`; same monitor/start/stop path as any other.

### Webui first run / updates

On first run (and on demand):
1. Resolve `$STACKR_DIR`.
2. Probe packages: cli, mcp, mcp-server, services, self.
3. Missing → install **matching `VERSION`**.
4. Present but skew → **prompt** before update (don’t surprise).
5. Webui can check updates and update itself (same signed/cargo/npm path family as stackr self-update).

### Agent access

- Stdio: `stackr-mcp` → CLI wrappers (+ services tools).
- HTTP: `stackr-mcp-server` when running; webui shows status + copy URL; does not embed MCP code.
- Optional: services tools also on stdio MCP (list/start/stop/logs) like servdeck MCP stories.

### SPEC impact

- Replace §13.1 “one binary axum+HTMX linking core” with this package model.
- Expand reserved ids: `webui`, `gui`, `mcp`, `mcp-server`, `services` (exact list in spec).
- New sections: user app config merge, services schema, package configs.
- ADR: CLI-only mutate for frontends; packages under `$STACKR_DIR`.

## Borrowed patterns

| Source | Take |
| --- | --- |
| **servdeck** | Service folders, re-adopt, manager≠kill, status/actions/logs, loopback safety, OpenAPI, live updates, comment-preserving YAML edits |
| **Bros** | Shipped recipe vs `config/apps` user layer; `interfaces` types (webui/api/openapi/cli); `services:` with `command` + `cwd`; enable separate from recipe |
| **stackr today** | `stackr.yml` + apps md; probe=installed; core no TTY; GUI already CLI-only |

## Key Assumptions to Validate

- [ ] Nuxt server can supervise/monitor processes + websockets without a separate API crate (library modules OK).
- [ ] User `config/apps/<id>.yml` merge is understandable (which fields override md).
- [ ] `services:` in md survives core sync replace/keep the same way other frontmatter does.
- [ ] Naming: md `env` (rc lines) vs `service_env` (process map) — confirm names.
- [ ] Porting full servdeck (docker/compose/systemd) in v1 vs command+stackr-app services first.
- [ ] Matched-version install works for cargo/npm/release mixes the way self-update does today.

## MVP Scope (phased)

**P0 — Foundations**
- `services:` (and related) fields on app md schema; validate in core-apps; sync into `$STACKR_DIR/apps`.
- User `config/apps/<id>.yml` path + merge rules; CLI reads merged view; schema/`app validate`.
- Reserved package ids; flat `webui.yml` / `mcp-server.yml` stubs.

**P1 — MCP**
- `stackr-mcp` stdio CLI (tools ≈ list/info/install/… via CLI wrappers).
- `stackr-mcp-server` HTTP MCP; independent start; status file/port in `mcp-server.yml` + `run/`.

**P2 — Webui**
- Nuxt app; CLI wrappers; websockets for app/service status; first-run version check; edit `config/apps/*`; start/stop/monitor mcp-server; self-update.

**P3 — Services**
- `stackr-services` command-type + stackr-app services; re-adopt; logs; host service add; then docker/compose/systemd as follow-ons.
- Wire webui dashboard to services; MCP tools for services.

**P4 — CLI UX**
- `stackr webui|mcp|mcp-server|services` and combo flags; docs; release packaging; deprecate servdeck for this user.

## Not Doing (and Why)

- **`stackr-api` binary** — Nuxt covers UI transport; avoid process sprawl.
- **Embedding MCP inside webui** — one MCP-server package; webui only controls/monitors.
- **One shared YAML for all packages** — merge conflicts; different writers.
- **Frontends linking `stackr-core` for install/update** — keep GUI/webui/mcp on CLI (SPEC package rule).
- **Full servdeck UI clone on day one** — port lifecycle/engine first; webui is the UI.
- **Replacing docs site MCP** — docs stay static (`llms.txt` / raw); already disabled.

## Open Questions

1. Services storage: `$STACKR_DIR/services/<id>/service.yml` (servdeck) vs single `services.yml`?
2. Override allowlist for user settings (cwd, service_env, per-service port/url, …). Recipe-only forever: `source`, `services[].type`, `services[].start` unless we explicitly allow start override.
3. May user settings add a *new* service id, or only override ids declared in the md?
4. Default ports for webui / mcp-server?
5. Should `stackr-mcp` stdio and `stackr-mcp-server` share one Rust crate with two bins, or two crates?
6. When webui updates packages, use cargo / release / npm detection like `stackr update stackr`?

## Release packaging (locked intent, 2026-11-30)

All packages ship **in the same GitHub Release** as the CLI/GUI (same tag / `VERSION`). End users never need Cargo.

| Artifact | How users get it |
| --- | --- |
| `stackr-mcp` | Release archive → `~/.local/bin` (same pattern as `stackr-gui`) |
| `stackr-mcp-server` | Same |
| `stackr-services` | Same |
| `stackr-webui` | Release always ships a **standalone binary** when CI can build one (Bun `--compile` spike). At run time, `stackr webui` picks the **fastest path the host already has** (see below). |

`stackr webui|mcp|mcp-server|services` download the matching version when missing (and on `stackr update stackr`), like `stackr gui`. Curl/npm/cargo install of stackr alone is enough to *reach* packages; packages then self-fetch from the release.

### `stackr webui` host path selection

Order is “what’s already good on this machine,” not a fixed toolchain:

1. **Installed release `stackr-webui` binary** (from the same tag) — preferred when present; zero Node.
2. Else **Bun on PATH** (or stackr `bun` app) + released/prebuilt server entry — fast run without pnpm install.
3. Else **pnpm on PATH** (or prompt `stackr install pnpm`) + released webui package — works everywhere stackr already installs JS tools.
4. Else prompt to install the missing piece (binary download and/or `pnpm` core-app); never require Cargo.

Dev checkouts may still use `pnpm`/`bun` against `src/webui` when `STACKR_WEBUI` points at a tree.

## Next

1. Land PR #10 (signing + package release packaging) → tag ships all packages together.
2. Darwin package archives (optional follow-on; Linux gnu ships first).
3. Harden Nuxt bun `--compile` so webui rarely needs the launcher+`.d` fallback.
