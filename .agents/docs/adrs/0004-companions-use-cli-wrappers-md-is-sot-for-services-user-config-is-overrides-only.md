# 0004. Companions use CLI wrappers; md is SoT for services; user config is overrides only

- Status: Accepted
- Date: 2026-11-30
- Change: `0008-companions-webui-mcp-services` / issue #8

## Context

SPEC §13.1 recommended one `stackr serve` binary (axum + HTMX) linking `stackr-core`. We also need agent MCP (stdio and HTTP), a servdeck-class service manager, and per-app machine-local settings without forking the recipe on every core sync.

## Decision

1. Ship split companions (`stackr-webui`, `stackr-mcp`, `stackr-mcp-server`, `stackr-services`) that mutate and probe through the `stackr` CLI (wrappers), not by linking `stackr-core` for install/update/uninstall. Webui’s Nuxt server owns websockets; there is no `stackr-api` binary.
2. The app markdown file is the source of truth for the app and for `services:` it exposes. `$STACKR_DIR/config/apps/<id>.yml` holds user overrides and local-only fields only.
3. `stackr-mcp` is stdio-only; HTTP MCP is `stackr-mcp-server` as its own process. Webui starts/stops/monitors it but does not embed MCP protocol code.
4. Companion flat configs live in `$STACKR_DIR` beside `stackr.yml`.

## Consequences

- Easier: independent lifecycle for MCP HTTP vs UI; agents use stdio without a server; core sync cannot clobber user prefs; aligns with existing GUI (CLI-only) rule.
- Harder: more packages and version lockstep; Nuxt must supervise/monitor processes; must keep wrapper JSON/CLI contracts stable.
- We must keep doing: matched `VERSION` across companions; loopback defaults; never treat user yml as a second recipe SoT.

## Alternatives considered

- **One `stackr serve` linking core** — simpler ship, fights MCP/services split and GUI’s CLI-only rule.
- **`stackr-api` binary** — extra process; Nuxt can own transport.
- **Services only in user yml** — loses recipe SoT and core-app authoring of defaults.
- **MCP embedded in webui** — couples agent HTTP access to UI process.
