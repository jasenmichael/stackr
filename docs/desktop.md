# Desktop window

`stackr gui` downloads the Linux `stackr-gui` binary from the **same GitHub Release** as
the CLI, installs it under `~/.local/bin`, and opens it. Later runs just open it.

```sh
stackr gui
stackr gui --dry-run          # print path or download URL
```

## Behavior

- Runs the `stackr` CLI (finds `STACKR_BIN`, a sibling binary, or `PATH`).
- Does **not** link `stackr-core` for install/update/uninstall.
- Does **not** run `sudo` itself. When a step needs a password, the window prompts; the CLI
  receives one line via `STACKR_SUDO_PASSWORD_STDIN`.
- Needs Wayland or X11 (`WAYLAND_DISPLAY` or `DISPLAY`). No compiler for users.

## Pages

Dashboard, Apps, Setup, Stacks, **Services**, Doctor, Settings. Plans show on screen;
Enter runs, Escape cancels. Keyboard: Ctrl+1–7 pages, Ctrl+F search, Ctrl+R reload.

**Services** lists host services from `stackr services list` (`$STACKR_DIR/services`)
and offers Start / Stop (confirm, then `stackr services start|stop <id>`).

The local **web UI** (`stackr webui`) mirrors this nav (Dashboard / Apps / Stacks /
Services / Doctor / Settings) in the browser; mutate plans stay in this window for now.
Shared brand: dark zinc ink, green accent, IBM Plex (also the docs site).

Editor preference: `$XDG_CONFIG_HOME/stackr-gui/settings.json` or
`~/.config/stackr-gui/settings.json`.

## Develop

Build from source: [development.md](development.md#desktop-stackr-gui). Spec notes:
[.agents/docs/spec-gui.md](../.agents/docs/spec-gui.md).
