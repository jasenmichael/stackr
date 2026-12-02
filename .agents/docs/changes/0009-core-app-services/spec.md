---
id: "0009"
slug: core-app-services
title: Core app services for webuis
type: feat
status: Approved
branch: feat/0009-core-app-services
created: 2026-12-01
---

# Core app services for webuis

> **Historical change spec.** Shipped. Current product SoT is root `SPEC.md`
> (§1.1 glossary, §4.2.1 `exposes` catalog, §6.4 installed probe, §12b). Do not
> treat this file as overriding SPEC.

## Summary

Keep PATH `exposes` for CLI/desktop (and installed probe). Declare long-running webuis/APIs under `services:` for `stackr-services`, linked from service-kind `exposes`. Fill missing core-app `services:` (starting with pi-pocket :8787), optional service `label`, and clarify docs/UI so agents do not confuse the two fields.

## Problem

`exposes: [pi-pocket]` is correct for install probing, but the app also serves a web UI on `http://127.0.0.1:8787`. Without `services:`, `stackr-services` and the Services pages never list it. Humans/agents misread `exposes` as the webui declaration.

## Goals

- R1: Docs state clearly: `exposes` = PATH commands; `services` = stackr-services (webui/api/openapi/mcp today). CLI and desktop GUI stay in `exposes` only for now.
- R2: Every core app that ships a documented local webui/api gets a matching `services:` entry (label, type, start, port, url).
- R3: Optional `label` on `ServiceDef` for human display.
- R4: `stackr info` (and GUI/webui app detail when cheap) surfaces recipe `services`.
- R5: pi-pocket: `services` with type webui, port 8787, start non-interactive local.

## Non-goals

- New ServiceType values for `cli` / `desktop` (later).
- Changing installed-check semantics of `exposes`.
- Host docker/compose backends.

## Impact on SPEC.md

- §4.2 / services fields: optional `label` on service entries.
- §12b: clarify exposes vs services; core apps with webuis must declare `services:`.

## Acceptance

- `cargo test` + `stackr app validate` (via existing tests) pass.
- `pi-pocket` appears as `pi-pocket/default` (or similar) in services list after install.
- Docs/apps.md + services.md explain the split.
