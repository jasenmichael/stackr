# Desktop window

`stackr gui` opens the Linux desktop UI (`stackr-gui`). It runs the `stackr` CLI for
every action. It does not link `stackr-core` and does not run `sudo` itself.

**UI contract (gui ≡ webui):** [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md).
Same pages, same Dashboard elements (Versions + Apps/Enabled/Installed/Missing/Updates/Doctor/Services up), same actions. This page is the install/run guide.

## Icon + sidebar

Brand art: orange/purple/blue stack (`assets/icon/stackr.png`, from
`stackr-source.jpeg`). Same mark is the webui tab favicon. On launch, stackr installs:

- `~/.local/share/applications/stackr-gui.desktop`
- `~/.local/share/icons/hicolor/*/apps/stackr-gui.png`

Window `app_id` is `stackr-gui` so Wayland/X11 pick up that icon.

Sidebar: brand icon + SVG nav icons; drag edge to resize; Collapse to icon rail;
**Settings** cog and **GitHub** at the bottom (opens https://github.com/jasenmichael/stackr);
`$STACKR_DIR` path in the footer (same as webui).

**Prod** (`stackr` not from a checkout, no `--dir`, no `STACKR_GUI`): installs the
`.desktop` then prefers `gio launch` / `gtk-launch` so the session starts the entry
(non-blocking). **Dev** / `--dir` / `STACKR_GUI`: runs the binary directly (blocking).

## Install / run

**Production** (bins on `PATH`):

```sh
stackr gui
stackr gui --dry-run
```

curl / `cargo install stackr-cli` / `npm i -g @jasenmichael/stackr` put `stackr` on
`PATH`. First `stackr gui` installs matching `stackr-gui` into `~/.local/bin` and the
desktop entry + icons above. You can also open **stackr** from the app menu.

**Development** (project dir only — never puts package bins on `PATH`):

```sh
cargo run -p stackr-cli -- gui
```

## Pages

Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings (Ctrl+1–7).

| Page | Highlights |
| --- | --- |
| **Dashboard** | Versions (Refresh versions / Update all / Reload); tiles Apps, Enabled, Installed, Missing, Updates, Doctor, Services up; attention + Install missing |
| **Apps** | Filters, categories, stack ownership; Config from `info --json`; Enable / Disable / Install / Update / Check / Reinstall / Uninstall / Purge; Pin; Validate; Diff/Reset core; Open recipe + **Open user config** |
| **Services** | Core + host + app; Start / Stop; **Open service.yml** / mcp-server.yml |
| **Settings** | Directory; Check/Update stackr; **stackr.yml** view/open; config paths; **Open mcp-server.yml**; **Install skills**; preferred editor |

Mutate: dry-run plan → confirm → `--yes`. Brand: dark zinc, green, IBM Plex.

Desktop-only: preferred editor launches, keyboard, sudo password field, run log.
Web reaches the same outcomes with forms — [webui.md](webui.md).

## Develop

[development.md](development.md#desktop-stackr-gui). Window mechanics:
[.agents/docs/spec-gui.md](../.agents/docs/spec-gui.md).
