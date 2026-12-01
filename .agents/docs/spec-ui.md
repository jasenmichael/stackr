# Spec: stackr front ends (gui ≡ webui)

**One design source for both UIs.** `stackr-gui` and `stackr-webui` must expose the
**same capabilities**. Presentation may differ (native window vs browser); behavior and
reachable settings must not.

Canonical product rules: `SPEC.md`. Window-specific mechanics (gpui keys, sudo FIFO):
`spec-gui.md`. This file owns the **shared capability contract**.

## Rule

If a person can do it in one UI, they can do it in the other — or the exception is
listed under **Desktop-only** / **Web-only** below. No silent stubs. Docs
(`docs/desktop.md`, `docs/webui.md`) must mirror this matrix.

## Shared pages (order)

Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings

## Capability matrix

| Area | Capability | CLI / files | Both UIs |
| --- | --- | --- | --- |
| **Dashboard** | Counts: apps, enabled, installed, missing, updates, doctor, services up | `list --json`, `doctor --json`, `services list` | required |
| | Attention list (invalid / enabled-missing) + per-row Install | `install <id>` | required |
| | Refresh versions | `check --refresh` | required |
| | Update all | `update --refresh` | required |
| | Install missing | `install` (no ids) | required |
| **Apps** | Search; filters All/Installed/Enabled/Off/Updates/Pinned; category; stack ownership | `list --json`, `stack list --json` | required |
| | Expand card: status, pin, latest, path | — | required |
| | Config from `info --json` (source label, depends, exposes, sudo, install/update/uninstall/purge) | `info <id> --json` | required |
| | Enable / Disable / Install / Update / Check / Reinstall / Uninstall / Purge | matching CLI | required |
| | Enable+install | `enable <id> --install` | required |
| | Pin current / Unpin / Pin typed version | `app pin` | required |
| | Open / show recipe path | `app path` | required (gui: editor; web: path + copy) |
| | User config read/write | `config/apps/<id>.yml` | required (gui: editor; web: form) |
| | Validate | `app validate <id>` | required |
| | Diff / Reset vs core | `app diff` / `app reset` | required |
| **Setup** | Category groups, All/None, purge chips, Review plan | `setup --apps … [--purge …]` | required |
| **Stacks** | List core + external | `stack list --json` | required |
| | Add (source, ref, subdir, name, enable, install, conflict) | `stack add …` | required |
| | Sync / Sync replace / Remove / Remove+purge-files | `stack sync` / `remove` | required |
| | Sync all external | `stack sync` (no name) | required |
| **Services** | List host services; Start / Stop / Status | `services list\|start\|stop\|status` | required |
| | View + edit `service.yml` (start, cwd, port, name) | `$STACKR_DIR/services/<id>/service.yml` | required |
| | Create host service | write `services/<id>/service.yml` | required (web: form; gui: same files via editor / path) |
| | MCP status URL | `run/mcp-server.yml` | required |
| **Doctor** | List issues; one-click fixes with plan | `doctor --json` + fix argv | required |
| **Settings** | Stack directory; CLI binary | `dir`, process env | required |
| | Effective global settings; edit `stackr.yml` | `$STACKR_DIR/stackr.yml` (CLI never auto-writes; UI may save user edits) | required |
| | Config path inventory | layout paths | required |
| | Check / Update stackr | `check stackr` / `update stackr` | required |
| | MCP HTTP: host/port config | `mcp-server.yml` | required |
| | MCP HTTP: start / stop / show URL | `stackr mcp-server` + `run/mcp-server.yml` | required |
| | Skills install | `skills install` (+ optional `--dir`) | required |
| | Prod vs dev note | — | required |

### Mutate contract (both)

1. Dry-run plan when the CLI supports it (`--dry-run --json`).
2. Confirm in the UI.
3. Run with `--yes` (and any other flags the plan used).
4. Reload list / doctor / services after success.

### Desktop-only (allowed differences)

| Item | Why |
| --- | --- |
| Preferred editor + Open recipe/user-config/service.yml/stackr.yml in that editor | Native process launch |
| Keyboard: Ctrl+1–7, Ctrl+F, Ctrl+R, Tab fields, Ctrl+V/W/U | Window focus model |
| In-window sudo password (`STACKR_SUDO_PASSWORD_STDIN`) | FIFO to child |
| Full-screen run log / Stop process tree | gpui run view |

Web must still **reach the same outcomes** (browser confirm; show plan text; paths copyable; user-config/service/stackr/mcp forms instead of editor).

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
2. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass on the machine claiming the PR is ready.
3. `docs/desktop.md` and `docs/webui.md` link here and do not claim fewer capabilities than this file.
