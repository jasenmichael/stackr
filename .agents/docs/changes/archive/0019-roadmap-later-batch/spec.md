# ROADMAP Later: troubleshoot, checksum, services, websockets, bun compile

- Change: `0019-roadmap-later-batch` · Issue: #19 · Type: feat
- Branch: `feat/0019-roadmap-later-batch`
- Status: Shipped
- Created: 2026-12-02

## Summary

Ship five ROADMAP Later items: bundled `stackr-troubleshoot` skill, optional
checksums on typed `appimage`/`deb`, service health checks, webui live run output
over websockets, and a reliable Bun `--compile` webui release path.

## Problem

ROADMAP Later lists unfinished product gaps. Agents lack a troubleshoot skill;
AppImage/deb downloads skip digest verify (orca keeps a custom sha512 script);
services have hooks but no first-class health; webui mutates are request/response
only; webui release often falls back to shipping Nitro + bun/node.

## Goals

1. Agents can run `stackr-troubleshoot` after `stackr skills install`.
2. `appimage` / `deb` accept optional `checksum`; honor `require_checksum` when set.
3. Services expose optional `health` and use it in status / start readiness.
4. Webui streams mutating CLI output live over a websocket.
5. Release pack prefers Bun `--compile` and fails CI/local pack loudly when compile is required and fails (or document stick path).

## Non-goals

- Flatpak / apt / typed brew sources (separate research → plan).
- Docker/compose/systemd service backends.
- Changing which apps are `sudo: true`.
- Replacing gui run UX.

## Requirements

- **R1** Bundle `stackr-troubleshoot` skill: run `stackr doctor --json`, read newest
  `$STACKR_DIR/logs/*`, summarize issues + suggested fixes; never mutate without ask.
- **R2** `Source::Appimage` / `Deb` optional `checksum: sha256:<hex>|sha512:<hex>` (or
  bare hex with algo inferred by length). Verify after download; mismatch fails install.
- **R3** When settings `require_checksum: true`, appimage/deb without checksum fail
  plan/validate or install (same spirit as github-release).
- **R4** Optional `health:` on app/standalone services (`url` and/or `cmd`); `status`
  reports healthy/unhealthy; start can wait briefly for health after spawn.
- **R5** Webui: websocket endpoint streams stdout/stderr lines during mutate; UI shows
  live log; existing POST `/api/run` still works for plan/simple runs.
- **R6** `scripts/pack-webui-release.sh`: Bun `--compile` path exercised; document;
  prefer compile success on linux release hosts (keep launcher for HOST/PORT).

## Acceptance criteria

- [x] R1: skill installs via `stackr skills install`; steps name doctor + logs
- [x] R2: unit test mismatch fails; match installs
- [x] R3: require_checksum rejects missing checksum on appimage/deb
- [x] R4: service with health url shows unhealthy when down; healthy when up
- [x] R5: websocket / SSE stream path + live Run log wired (npm test includes stream helpers)
- [x] R6: release CI sets `STACKR_WEBUI_REQUIRE_COMPILE=1`

## Design notes

- Checksum field mirrors common `sha256:…` / length-inferred hex; reuse `github::Checksum` / sha2.
- Orca may migrate to typed checksum later; not required in this change if release yml
  base64 sha512 stays special-cased.
- Health: HTTP GET `url` (2xx = ok) or shell `cmd` exit 0; timeout short (~2s).
- Websocket: Nitro experimental websocket; stream from `spawn` of stackr CLI.

## Impact on SPEC.md

- §4.3 appimage/deb row: optional checksum
- §11.2: add stackr-troubleshoot; remove “Later”
- §12b / services: health field
- §13.1 webui: live websocket output
- §13 / release: bun compile preference

## Open questions

_(none — owner said do; Flatpak researched separately)_
