# Packages

This page is about **stackr’s own release binaries**, not desired-state `packages:`
names in `stackr.yml`. For search / `packages add` / `apply`, see [cli.md](cli.md)
and Settings in [webui.md](webui.md) / [desktop.md](desktop.md).

**Packages** here are the workspace libs and independent binaries that ship beside the CLI —
`stackr-core` (lib), `stackr-gui`, `stackr-mcp`, `stackr-mcp-server`, `stackr-services`,
`stackr-webui`, plus the npm wrapper and docs site. Release binaries for gui / mcp /
mcp-server / services / webui ship on the **same GitHub Release** as the CLI
(same `VERSION` / tag). Users never need Cargo. `stackr <name>` installs the matching
signed archive into `~/.local/bin` when the binary is missing (same idea as `stackr gui`).

(Older docs said “companions”; that term is retired.)

## Prod vs dev

| | Production | Development |
| --- | --- | --- |
| Install | curl script, `cargo install stackr-cli`, or `npm i -g @jasenmichael/stackr` | git checkout |
| CLI on `PATH` | Yes | No — `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- …` from the repo root |
| `stackr gui\|webui\|mcp\|…` | Downloads matching release bin into `~/.local/bin` (on `PATH`) | Cargo-builds under `build/stackr/` or runs `src/stackr-webui` with bun/pnpm. Never installs those onto `PATH` |

## Matrix

| CLI command | Package / binary | Crate / path | Role |
| --- | --- | --- | --- |
| `stackr` | `stackr` (`stackr-cli`) | `src/stackr` | CLI — all mutate |
| — | `stackr-core` | `src/stackr-core` | Library (no prompts, no TTY) |
| `stackr gui` | `stackr-gui` | `src/stackr-gui` | Linux desktop (gpui) |
| `stackr webui` | `stackr-webui` | `src/stackr-webui` | Local Nuxt UI (`:7437`) |
| `stackr mcp` | `stackr-mcp` | `src/stackr-mcp` | stdio MCP (CLI-parity tools; mutates need `yes`) |
| `stackr mcp-server` | `stackr-mcp-server` | `src/stackr-mcp-server` | HTTP MCP (same tools; bearer auth) |
| `stackr services` | `stackr-services` | `src/stackr-services` | Service manager |
| npm | `@jasenmichael/stackr` | `src/npm` | Installs CLI from release |
| — | docs site | `src/stackr-website` | This documentation |

**GUI and web UI** must expose identical capabilities **and** the same UI elements on
each shared page (Dashboard tiles, Versions controls, nav order, every config surface
for CLI, services, MCP). Contract: [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md).
Guides: [desktop.md](desktop.md), [webui.md](webui.md).

Release archives (Linux gnu packages): `<bin>-<arch>-unknown-linux-gnu.tar.gz`.
CLI archives (musl on Linux): `stackr-<arch>-linux.tar.gz` /
`stackr-<arch>-darwin.tar.gz` (crates.io package remains `stackr-cli`).

Reserved app ids: `stackr`, `gui`, `webui`, `mcp`, `mcp-server`, `services`.

## Overrides

```sh
export STACKR_GUI=/path/to/stackr-gui
export STACKR_WEBUI=/path/to/stackr-webui
export STACKR_MCP=/path/to/stackr-mcp
export STACKR_MCP_SERVER=/path/to/stackr-mcp-server
export STACKR_SERVICES=/path/to/stackr-services
export STACKR_INSTALL_DIR=~/.local/bin   # download install location
```

`--dry-run` prints the installed path or the release URL.

## Per package

- Desktop: [desktop.md](desktop.md)  
- Web UI: [webui.md](webui.md)  
- Agents / MCP: [agents.md](agents.md)  
- Services: [services.md](services.md)  

Rule: packages **call the CLI**; they do not link `stackr-core` for install/update/uninstall
(ADR 0004 / SPEC §12b).

## npm package

```sh
npm i -g @jasenmichael/stackr
```

Package version matches the GitHub release tag (`0.x.y` → download `v0.x.y`). On Linux
the installer can also fetch gui. Does not replace other packages; run
`stackr webui|mcp|…` afterward so those archives install too.
