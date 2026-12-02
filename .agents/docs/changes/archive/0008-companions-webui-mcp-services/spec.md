# Packages: webui, mcp, services, user config

- Change: `0008-companions-webui-mcp-services` · Issue: #8 · Type: feat
- Branch: `feat/0008-companions-webui-mcp-services`
- Status: Shipped
- Created: 2026-11-30

## Summary

Add version-matched packages (`stackr-webui`, `stackr-mcp`, `stackr-mcp-server`, `stackr-services`) and per-app user settings. The app markdown file remains the source of truth for apps and for services they expose. User settings hold overrides and local-only fields. Frontends mutate via the CLI; there is no `stackr-api` binary. This replaces the SPEC §13.1 “one axum binary linking core” direction.

## Problem

stackr installs tools from markdown but has no local control plane: no web UI peer to the GUI, no MCP for agents, no service start/stop/monitor (servdeck lives outside). Users cannot declare services on apps or keep machine-local overrides without editing the recipe.

## Goals

- Md recipe SoT for app + `services:`; user yml for overrides / local-only
- Stdio MCP CLI and separate HTTP MCP server process
- Webui (Nuxt) with websockets; start/stop/monitor services including mcp-server
- Services manager (servdeck-inspired); manager exit does not kill services
- Flat package configs in `$STACKR_DIR` beside `stackr.yml`
- Matched-version install/prompt on webui first run; webui can self-update
- CLI commands to start packages

## Non-goals

- `stackr-api` as a separate binary
- Embedding MCP protocol inside the webui package
- Docs-site MCP (static site only)
- Multi-user / non-loopback by default
- Full docker/compose/systemd in the first vertical (command + stackr-app services first; other types follow)
- Rewriting `stackr-gui` except as required by shared versioning/reserved ids

## Requirements

- R1 App md schema gains `services:` (id, type in `webui|api|openapi|mcp`, start, optional port/url/cwd). Validated by `app validate`. Absent = install-only app.
- R2 `$STACKR_DIR/config/apps/<id>.yml` is optional user settings. Merges over md for an allowlisted set of fields (cwd, service_env, per-service port/url overrides). Never written by core sync. Does not redefine `source` or invent service ids not in the md (v1).
- R3 Resolved app view (md + user settings) is what CLI/services/webui use for service start.
- R4 `stackr-mcp` is a stdio MCP server binary; tools wrap `stackr` CLI (list/info/install/… and later services).
- R5 `stackr-mcp-server` is an HTTP MCP process; config in `$STACKR_DIR/mcp-server.yml`; can run without webui; webui can start/stop and shows status + copyable URL.
- R6 `stackr-services` manages services: stackr-app services from merged config, plus host-only entries under `$STACKR_DIR/services/<id>/`. Stop manager ≠ stop services; re-adopt on boot. Types in v1: command (+ stackr-app). Interface labels: webui/api/openapi/mcp.
- R7 `stackr-webui` is Nuxt server+client; websockets push status; first-run probes packages and installs/prompts for matched versions; edits user settings; monitors mcp-server and other services.
- R8 Flat files: `webui.yml`, `mcp-server.yml` beside `stackr.yml`. Runtime under `$STACKR_DIR/run/`.
- R9 Reserved ids include `webui`, `gui`, `mcp`, `mcp-server`, `services`.
- R10 CLI: `stackr webui|mcp|mcp-server|services` (and sensible combos) start packages.
- R11 Bind `127.0.0.1` by default for HTTP packages.
- R12 Package packages share the workspace `VERSION` lockstep with core/cli/gui.

## Acceptance criteria

- [ ] R1: `stackr app validate` accepts a fixture app with `services:`; rejects bad type
- [ ] R2–R3: unit tests: merge cwd/port override; sync does not delete user yml; unknown service id in user yml errors
- [ ] R4: `stackr-mcp` speaks stdio MCP and can list apps via CLI in a temp HOME
- [ ] R5: `stackr-mcp-server` listens on loopback; webui can report running/stopped
- [ ] R6: start/stop a command service; kill services binary; service still running; restart services binary; status shows running
- [ ] R7: `npm run dev` / packaged webui serves UI; websocket receives a status event in a test or manual check documented
- [ ] R8–R9: paths and reserved ids covered by tests
- [ ] R10: CLI `--help` lists package commands
- [ ] R11: non-loopback refused without explicit future escape (document)
- [ ] R12: VERSION test includes new packages when published

## Design notes

- Idea: superseded (was `.agents/docs/ideas/companions-webui-mcp-services.md`; folded into this change + ADR 0004)
- Borrow: servdeck lifecycle/re-adopt/safety; Bros interfaces + config/apps user layer
- Md `env:` = shell rc lines; user `service_env:` = process env map
- ADR: `.agents/docs/adrs/0004-companions-use-cli-wrappers-md-is-sot-for-services-user-config-is-overrides-only.md`
- Build output: packages under `src/<name>/`; webui under `src/webui/`; builds under `build/<name>/`

## Impact on SPEC.md

- Replace §13.1 recommendation with package model
- Extend §4 app schema with `services:`
- New § for user settings path and merge
- New § for packages / services
- Expand reserved ids (§9 / §13.3)
- ROADMAP: move serve/webui from Later into this change

## Open questions

- Resolved in idea: flat configs; md SoT; no stackr-api; mcp vs mcp-server split
- Deferred: docker/compose/systemd service types after command works
