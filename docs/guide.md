# Getting started

stackr installs, updates, and removes the tools on your machine. Desired-state
package names live in `stackr.yml` `packages:` and resolve through preferred
package managers. Markdown app recipes stay for custom tools, core apps, and
services. One CLI. Packages for a Linux window, a local web UI, MCP for agents,
and a service manager — all version-matched on the same release.

## Install (production)

All three put `stackr` on your `PATH` and can install the matching package binaries
(`stackr-gui`, `stackr-webui`, …) the same way:

```sh
curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh
# or
npm i -g @jasenmichael/stackr
# or
cargo install stackr-cli   # crates.io name; the command is still `stackr`
```

Put `~/.local/bin` on your `PATH` if the shell installer says so. Then
`stackr gui` / `stackr webui` / `stackr mcp` download into that dir when missing.

To build and install the CLI from git instead of downloading release binaries,
install `git` and Rust's `cargo`, then enable source mode:

```sh
curl -fsSL https://jasenmichael.github.io/stackr/install.sh |
  STACKR_SOURCE=1 STACKR_BRANCH=main sh
```

`STACKR_BRANCH` defaults to `main`. `STACKR_REPO` defaults to
`https://github.com/jasenmichael/stackr.git`; custom repositories must use HTTPS.
Set `STACKR_REF` to a full commit SHA to pin the install instead of using the
branch tip. The installer always prints the resolved commit SHA and warns that
source installs are unsigned. `STACKR_INSTALL_DIR` controls the destination and
defaults to `~/.local/bin`. Source mode installs only `stackr`, not release
archives or the Linux window.

**Development** is different: clone the repo and run from the repo root with
`cargo run --manifest-path src/Cargo.toml -p stackr-cli -- …`. Dev never puts package bins on `PATH`. Details:
[development.md](development.md).

## First five minutes

```sh
stackr search ripgrep           # host PMs if present + portable PMs + recipes
stackr packages add ripgrep     # desired-state name in stackr.yml
stackr install-package ripgrep --yes
# or: stackr apply --yes        # every packages: entry
stackr list                     # core apps appear on first run, all disabled
stackr install jq --yes         # recipe app: enables jq + deps, then installs
stackr doctor
```

That is enough to use stackr day to day. Settings in `stackr gui` / `stackr webui`
can search, add, install, and apply the same list. MCP tools match those verbs.
Everything else is optional.

## What you get

| Piece | How you run it | Docs |
| --- | --- | --- |
| CLI | `stackr …` | [cli.md](cli.md) |
| Linux window | `stackr gui` | [desktop.md](desktop.md) |
| Web UI | `stackr webui` | [webui.md](webui.md) |
| Agents (stdio MCP) | `stackr mcp` | [agents.md](agents.md) |
| Agents (HTTP MCP) | `stackr mcp-server` | [agents.md](agents.md) |
| Services | `stackr services …` | [services.md](services.md) |
| App files | `~/.stackr/apps/…` | [apps.md](apps.md) |
| Stacks | `stackr stack …` | [stacks.md](stacks.md) |
| Agent skills | `stackr skills sync` | [skills.md](skills.md) |

Packages download from the **same GitHub Release** as the CLI when missing.
Overview: [packages.md](packages.md).

## Drive stackr with an agent

1. Sync skills: `stackr skills sync` (or `add jasenmichael/stackr`). Needs Node; drives `npx skills` from `stackr.yml` `skills:`. Includes new-app, improve, troubleshoot, migrate-apps, create-issue — see [skills.md](skills.md).
2. Put `stackr` on `PATH`.
3. For tool calling, add MCP — stdio (`stackr mcp`) or HTTP (`stackr mcp-server`).

Full patterns (CLI prompts, MCP config, services): [agents.md](agents.md).

## Where things live

The stackr directory (first match wins): `--dir`, `STACKR_DIR`, then `~/.stackr`.

```text
~/.stackr/
  stackr.yml              # optional settings (CLI: surgical skills: / providers: / packages:; UIs may save)
  state.json              # what stackr installed (not “is it on PATH”)
  apps/<id>/<id>.md       # recipes (core sync + your apps)
  config/apps/<id>.yml    # optional user overrides (cwd, service_env, ports)
  services/<id>/          # standalone services (not a stackr app)
  mcp-server.yml          # optional HTTP MCP bind
  webui.yml               # reserved (not consumed yet)
  run/                    # runtime status (pids)
  env.sh                  # PATH/env lines sourced from your shell rc
  cache/  logs/  .lock
```

**`exposes`** is the catalog of what an app offers (PATH CLIs/GUIs and/or links to
long-running services). **“Installed”** is always **probed**, never taken from
`state.json`:

- If it has **no** PATH exposes, a successful `version` command counts as installed.
- If it lists PATH `exposes` (`cli` / `gui`, or a bare name), each must resolve on
  a **fresh login-shell PATH**, and `version` must also succeed when a version
  probe exists (so rustup’s `cargo` proxy alone is not “installed”).
- Service-kind exposes (`webui` / `api` / …) are not part of that probe; they
  select what `stackr-services` starts/stops.

`stackr adopt <id>` claims a PATH install only when ownership is proven (apt or
Nix profile today). Unknown or foreign installs refuse unless `--reinstall` or
`--allow-unmanaged`. Adopt records `how` / `owner` and never rewrites the live
install. `stackr info <id> --json` shows provenance and owner. Terms:
[apps.md](apps.md).

**Settings in the UIs:** `stackr gui` and `stackr webui` match — same pages; both
edit/save `stackr.yml` and `mcp-server.yml`; MCP Start/Stop on Settings; Apps chrome
identical; brand pink/turquoise/ginger with dark default + light option. Contract:
[.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md). Guides:
[desktop.md](desktop.md), [webui.md](webui.md).

## License

stackr is **GPL-3.0-only**. See the root [LICENSE](../LICENSE).

## Next

- [CLI reference](cli.md) — every command and flag  
- [App files](apps.md) — write or edit a recipe  
- [Packages](packages.md) — gui, webui, mcp, services  
- [Docker](docker.md) — images and persistent `/nix` + `$HOME`  
- [Development](development.md) — run from source and contribute  
- [Release](release.md) — signing and how a tag ships  

