# Desktop window

`stackr gui` opens the Linux desktop UI (`stackr-gui`). It runs the `stackr` CLI for
every action. It does not link `stackr-core` and does not run `sudo` itself.

## Install / run

**Production** (bins on `PATH`):

```sh
# after curl / cargo / npm installed `stackr` onto PATH:
stackr gui                 # downloads stackr-gui into ~/.local/bin when missing
stackr gui --dry-run       # print path or download URL
```

curl, `cargo install stackr-cli`, and `npm i -g @jasenmichael/stackr` all put `stackr`
on `PATH`. The first `stackr gui` installs the matching release `stackr-gui` binary
next to it (usually `~/.local/bin`).

**Development** (project dir only — never puts package bins on `PATH`):

```sh
cargo run -p stackr-cli -- gui
# or, after cargo build -p stackr-gui:
./build/stackr/debug/stackr-gui --dir ~/.stackr
```

A checkout CLI cargo-builds `stackr-gui` into `build/stackr/` and runs that. It does
**not** download a release or copy into `~/.local/bin`.

## Behavior

- Finds the CLI via `STACKR_BIN`, a sibling binary, or (prod only) `PATH`.
- When a step needs a password, the window prompts; the CLI receives one line via
  `STACKR_SUDO_PASSWORD_STDIN`.
- Needs Wayland or X11 (`WAYLAND_DISPLAY` or `DISPLAY`).

## Pages (same as web UI)

| Page | What you can do |
| --- | --- |
| **Dashboard** | Metrics; attention list; Refresh versions; Update all; Install missing |
| **Apps** | Search; expand a row; Enable / Disable / Install / Update / Check / Reinstall / Uninstall / Pin |
| **Setup** | Pick enabled set by category; purge choices; Review plan → `stackr setup` |
| **Stacks** | Add (path/git, ref, subdir, name, enable, conflict); Sync / replace; Remove / purge files |
| **Services** | List host services; Start / Stop; MCP status |
| **Doctor** | List issues; run one fix (install / enable dep / core sync / …) after plan |
| **Settings** | Stack directory; Check stackr / Update stackr; editor preference (desktop only) |

Mutating commands always dry-run a plan first; confirm then `--yes`. Keyboard: Ctrl+1–7
pages, Ctrl+F search, Ctrl+R reload, Enter run plan, Escape cancel.

Editor preference (desktop only): `$XDG_CONFIG_HOME/stackr-gui/settings.json` or
`~/.config/stackr-gui/settings.json`.

The **web UI** (`stackr webui`) exposes the same pages and the same CLI actions.
See [webui.md](webui.md). Brand: dark zinc, green accent, IBM Plex.

## Develop

Build notes: [development.md](development.md#desktop-stackr-gui). Spec:
[.agents/docs/spec-gui.md](../.agents/docs/spec-gui.md).
