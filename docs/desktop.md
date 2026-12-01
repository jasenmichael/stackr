# Desktop window

`stackr gui` opens the Linux desktop UI (`stackr-gui`). It runs the `stackr` CLI for
every action. It does not link `stackr-core` and does not run `sudo` itself.

**Capability contract (gui ≡ webui):** [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md).
That file is the single design source. This page is the install/run guide.

## Install / run

**Production** (bins on `PATH`):

```sh
stackr gui
stackr gui --dry-run
```

curl / `cargo install stackr-cli` / `npm i -g @jasenmichael/stackr` put `stackr` on
`PATH`. First `stackr gui` installs matching `stackr-gui` into `~/.local/bin`.

**Development** (project dir only — never puts package bins on `PATH`):

```sh
cargo run -p stackr-cli -- gui
```

## Pages

Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings (Ctrl+1–7).

| Page | Highlights |
| --- | --- |
| **Apps** | Filters, categories, stack ownership; Config from `info --json`; Enable / Disable / Install / Update / Check / Reinstall / Uninstall / Purge; Pin; Validate; Diff/Reset core; Open recipe + **Open user config** |
| **Services** | Start / Stop; **Open service.yml**; MCP note |
| **Settings** | Directory; Check/Update stackr; **stackr.yml** view/open; config paths; **Open mcp-server.yml**; **Install skills**; preferred editor |

Mutate: dry-run plan → confirm → `--yes`. Brand: dark zinc, green, IBM Plex.

Desktop-only: preferred editor launches, keyboard, sudo password field, run log.
Web reaches the same outcomes with forms — [webui.md](webui.md).

## Develop

[development.md](development.md#desktop-stackr-gui). Window mechanics:
[.agents/docs/spec-gui.md](../.agents/docs/spec-gui.md).
