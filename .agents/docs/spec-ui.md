# Spec: stackr front ends (gui ≡ webui)

**One design source for both UIs.** `stackr-gui` and `stackr-webui` must expose the
**same capabilities and the same UI elements** on each shared page. Platform chrome
may differ (window chrome vs browser chrome; native editor vs copyable path / form).
Dashboard layout, metric tiles, buttons, and nav labels must match.

Canonical product rules: `SPEC.md`. Window-specific mechanics (gpui keys, sudo FIFO):
`spec-gui.md`. This file owns the **shared UI + capability contract**.

## Rule

If a person can see it or do it in one UI, they can see it and do it in the other —
or the exception is listed under **Desktop-only** / **Web-only** below. No silent
stubs. No “capability exists on another page” as a substitute for a missing control
on the shared page. Docs (`docs/desktop.md`, `docs/webui.md`) must mirror this matrix.

## Shared pages (order)

Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings

Sidebar lists Dashboard → Apps → Setup → Stacks → Services → Doctor in the main
nav. **Settings** (cog) and **GitHub** (repo link) sit in the footer with the
resolved `$STACKR_DIR` and `N apps · enabled · installed`. Brand mark sits at the
top with a **panel-layout toggle** (icon only — no “Collapse” label). The sidebar is
**resizable** (thin drag strip after the rail; keyboard arrows on the web resizer)
and **collapsible** to an icon rail when width ≤ 148px (centered icons; badges on
the icon). Drag release snaps ≤148 → 56px rail, or 148–180 → default open width, so
labels never wrap into a vertical column. Icon-only mode keeps accessible names
(`aria-label` / tooltips). App mark is pink `#F3C6B6` / turquoise `#2EC4B6` / ginger
`#D9621C` stack on navy (alerts use turquoise, not amber); favicon, tray, and in-window
brand must match that mark (`assets/icon/README.md`). Dark theme is default; both UIs
and the docs site offer light mode.

**Apps page chrome (both UIs, same order):** header blurb *Each card acts…*; search +
**Refresh**; status chips All/Installed/Enabled/Off/Updates/Pinned; **Refresh versions**
+ **Update all** + *N shown*; Category row; Sort + Stack row; cards with primary
actions always visible (Config / Enable / Install / …); expand for config / Validate /
Enable+install / Diff/Reset / pin / user config (both: structured cwd/env/service
override form + Save; gui also Open recipe + Open in editor).

## Dashboard (required elements, same order)

1. **Versions** card — copy + **Refresh versions** + **Update all** + **Reload**
2. **Metric tiles** (clickable): **Apps**, **Enabled**, **Installed**, **Missing**,
   **Updates**, **Doctor**, **Services up**
3. Attention line (+ **Install missing** when Missing > 0). **Needs attention** means
   enabled but not installed, or a broken (invalid) app file — not CLI jargon.
4. Attention rows (invalid / enabled-but-not-installed) with Open / Install

Counts come from `list --json`, `doctor --json`, and `services list`. PATH probes use
the fresh-shell baseline so both UIs agree on installed / doctor totals.

## Capability matrix

| Area | Capability | CLI / files | Both UIs |
| --- | --- | --- | --- |
| **Dashboard** | Counts: apps, enabled, installed, missing, updates, doctor, services up | `list --json`, `doctor --json`, `services list` | required |
| | Attention list (invalid / enabled-missing) + per-row Install | `install <id>` | required |
| | Refresh versions | `check --refresh` | required |
| | Update all | `update --refresh` | required |
| | Reload list / doctor / services | re-fetch | required |
| | Install missing | `install` (no ids) | required |
| **Apps** | Search; filters All/Installed/Enabled/Off/Updates/Pinned; category; stack ownership | `list --json`, `stack list --json` | required |
| | Expand card: status, pin, latest, path | — | required |
| | Config from `info --json` (source label, depends, exposes, sudo, install/update/uninstall/purge) | `info <id> --json` | required |
| | Enable / Disable / Install / Update / Check / Reinstall / Uninstall / Purge | matching CLI | required |
| | Enable+install | `enable <id> --install` | required |
| | Pin current / Unpin / Pin typed version | `app pin` | required |
| | Open / show recipe path | `app path` | required (gui: editor; web: path + copy) |
| | User config read/write | `config/apps/<id>.yml` | required (both: structured form for cwd / env / per-service overrides; gui also Open in editor) |
| | Validate | `app validate <id>` | required |
| | Diff / Reset vs core | `app diff` / `app reset` | required |
| **Setup** | Category groups, All/None, purge chips, Review plan | `setup --apps … [--purge …]` | required |
| **Stacks** | List core + external | `stack list --json` | required |
| | Add (source, ref, subdir, name, enable, install, conflict) | `stack add …` | required |
| | Sync / Sync replace / Remove / Remove+purge-files | `stack sync` / `remove` | required |
| | Sync all external | `stack sync` (no name) | required |
| **Services** | List **app** + **standalone** services; Start / Stop / Status (hide `mcp-server`) | `services list\|start\|stop\|status` | required |
| | View + edit standalone `service.yml` (start, cwd, port, name, hooks) | `$STACKR_DIR/services/<id>/service.yml` | required (both: structured form; Add service draft→Save; Cancel; Delete; gui also Open in editor) |
| | App services (multiple ports OK); overrides | recipe `services:` + `config/apps/<id>.yml` | required (both: User config → Apps structured form) |
| | Create standalone service | write `services/<id>/service.yml` | required (both: Add service → form → Save; nothing on disk until Save) |
| **Doctor** | List issues; one-click fixes with plan | `doctor --json` + fix argv | required |
| **Settings** | Stack directory; CLI binary | `dir`, process env | required |
| | Effective global settings; edit/save `stackr.yml` | `$STACKR_DIR/stackr.yml` (CLI: only surgical `skills:`; both UIs Save intentional edits; gui also Open in editor) | required |
| | Config path inventory | layout paths (present/missing + open/copy; `webui.yml` reserved unused) | required |
| | Check / Update stackr | `check stackr` / `update stackr` | required |
| | MCP HTTP: host/port config | `mcp-server.yml` (both UIs Save) | required |
| | MCP HTTP: start / stop / show URL | `services start\|stop mcp-server` + `run/mcp-server.yml` (**Settings only** both UIs) | required |
| | Skills list/add/remove/update/sync | `skills list|add|remove|update|sync` | required |
| | Prod vs dev note | — | required |

### Mutate contract (both)

1. Dry-run plan when the CLI supports it (`--dry-run --json`).
2. Confirm in the UI.
3. Run with `--yes` (and any other flags the plan used).
4. Reload list / doctor / services after success.

### Desktop-only (allowed differences)

| Item | Why |
| --- | --- |
| Preferred editor + Open recipe/user-config/service.yml/stackr.yml/mcp-server.yml in that editor | Native process launch (forms still primary Save in-window) |
| Keyboard: Ctrl+1–7, Ctrl+F, Ctrl+R, Tab fields, Ctrl+V/W/U | Window focus model |
| In-window sudo password (`STACKR_SUDO_PASSWORD_STDIN`) | FIFO to child |
| Full-screen run log / Stop process tree | gpui run view |

Web must still **reach the same outcomes** (browser confirm; show plan text; paths copyable; user-config/service/stackr/mcp forms instead of editor). These exceptions do **not** excuse missing Dashboard tiles, nav items, or shared buttons.

### Web-only (allowed differences)

| Item | Why |
| --- | --- |
| `POST /api/run` argv allowlist | Browser must not shell arbitrary commands |
| In-page YAML/forms for configs | No preferred-editor preference file |

## Packages in scope

| Package | What UIs configure / operate |
| --- | --- |
| CLI (`stackr`) | All mutate above; Check/Update self |
| Services (`stackr-services`) | list/start/stop/status; service.yml CRUD |
| MCP stdio (`stackr-mcp`) | Documented on Settings (agent config snippet); tools today: `list_apps`, `info_app` |
| MCP HTTP (`stackr-mcp-server`) | mcp-server.yml host/port; start/stop; show URL |
| Webui / Gui | Launch only via CLI; not configured as apps |

## Out of scope for v1 UI parity

- Authoring new recipe markdown body in-UI (`app new` / rich md editor) — use CLI/skills; Validate/Diff/Reset stay.
- Non-loopback MCP bind.
- Docker/compose/systemd service backends.

## Acceptance

1. Matrix rows marked **required** work in **both** UIs on a Linux host with a real `$STACKR_DIR`.
2. Dashboard element list above is present and in the same order in both UIs; metric counts match for the same `$STACKR_DIR` + CLI.
3. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass on the machine claiming the PR is ready.
4. `docs/desktop.md` and `docs/webui.md` link here and do not claim fewer capabilities or fewer Dashboard elements than this file.
