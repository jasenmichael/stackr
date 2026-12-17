# Desktop window

`stackr gui` opens the Linux desktop UI (`stackr-gui`). It runs the `stackr` CLI for
every action. It does not link `stackr-core` and does not run `sudo` itself.

**UI contract (gui ≡ webui):** [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md).
Same pages, same Dashboard elements (Versions + Apps/Enabled/Installed/Missing/Updates/Doctor/Services up), same actions. This page is the install/run guide.

## Icon + sidebar

Brand art: pink `#F3C6B6` + turquoise `#2EC4B6` + ginger `#D9621C` stack on navy (`assets/icon/stackr.png`,
from `stackr-source.jpeg` after crop + recolor — see `assets/icon/README.md`). Same
mark is the webui tab favicon and in-window brand.
Gui embeds `stackr-48.png` as a sync `RenderImage` (gpui mis-parses `img("icon.png")`
as a URI). On launch, stackr installs:

- `~/.local/share/applications/stackr-gui.desktop`
- `~/.local/share/icons/hicolor/*/apps/stackr-gui.png`

Window `app_id` is `stackr-gui` so Wayland/X11 pick up that icon.

Sidebar (same as webui): brand mark; panel-layout toggle at the top (not a
“Collapse” label); SVG nav icons; drag the right edge to resize (thin strip, does
not cover nav hits). Width ≤ 148px is icon rail (centered icons); drag release
snaps ≤148 → 56px rail, or 148–180 → default open width. **Settings** cog and
**GitHub** in the footer (opens https://github.com/jasenmichael/stackr);
`$STACKR_DIR` and `N apps · enabled · installed` under that.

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
cargo run --manifest-path src/Cargo.toml -p stackr-cli -- gui
```

## Pages

Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings (Ctrl+1–7).

| Page | Highlights |
| --- | --- |
| **Dashboard** | Versions (Refresh versions / Update all / Reload); tiles Apps, Enabled, Installed, Missing, Updates, Doctor, Services up; attention list (**needs attention** = enabled but not installed, or a broken app file) + Install missing |
| **Apps** | Same chrome as webui: search + Refresh; status chips; Refresh versions / Update all; Category; Sort; Stack; cards always show Config / Enable / Install / …; expand for info, Validate, Enable+install, Diff/Reset, pin, Open recipe + **User config** form (cwd / env / service overrides; Open in editor optional) |
| **Services** | App + standalone; Start / Stop; **Add service** form → Save; standalone Config; app → User config. MCP on Settings only |
| **Settings** | Directory; Check/Update stackr; **edit/save stackr.yml** (form + Open in editor); **edit/save mcp-server.yml** + Start/Stop; config path inventory; **Packages** list/add/remove (`stackr.yml` `packages:`), **Install now** (`install-package`) and **Apply packages** (`apply`) behind a plan confirm (Save keeps `packages:`); **Search** packages across managers with **Add** / **Install** (that hit's manager) / **Enable and install** (stackr app hits); **Sync skills** (`stackr.yml` `skills:` + npx); **Appearance** light/dark (dark default); preferred editor (desktop-only) |

Mutate: dry-run plan → confirm → `--yes`. Brand: dark zinc (default) / light option, pink
`#F3C6B6` + turquoise `#2EC4B6` + ginger `#D9621C`, IBM Plex.

Desktop-only: preferred editor launches, keyboard, sudo password field, run log.

### Sudo

When a plan includes `sudo: true` apps, the window sets `STACKR_SUDO_PASSWORD_STDIN=1` on
the CLI child. The CLI prints `sudo needed: <id>` on stderr; the window shows a password
field and writes one line to that process’s stdin (same run continues). Password is not
stored. See [cli.md](cli.md) for CLI / webui / MCP.
Web reaches the same outcomes with forms — [webui.md](webui.md).

## Develop

[development.md](development.md#desktop-stackr-gui). Window mechanics:
[.agents/docs/spec-gui.md](../.agents/docs/spec-gui.md).
