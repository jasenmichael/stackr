# Spec: Harden packages (MCP slice first)

- Change: `0017-harden-packages` · Issue: #17 · Type: feat
- Status: Approved
- Branch: `development`

## Problem

ROADMAP “Harden packages” mixed several large items. MCP today only exposes `list_apps` / `info_app`. Services lifecycle and webui websockets / Bun compile are separate tracks.

## Goals

1. Ship a useful MCP tool set agents actually need (status, doctor, check, enable/disable, plan dry-run style reads).
2. Document remaining harden work (services, websockets, Bun) as follow-ups — not fake-done.

## Non-goals (this change)

- Full webui websocket streaming.
- Bun `--compile` release flip.
- Redesigning stackr-services.

## Requirements

- **R1** MCP tools: at least `list_apps`, `info_app`, `doctor`, `check`, `status` (or equivalent via existing `cliwrap`). Mutating tools (`install`/`enable`) only if cliwrap already safe with `--yes` deferred — prefer read-only + `doctor` in this slice.
- **R2** Tests cover `tools/list` names + one `tools/call`.
- **R3** docs/packages.md + agents.md updated; ROADMAP harden line narrowed after ship.
- **R4** Open follow-up bullets in ROADMAP Later for websockets + Bun + richer services (not silently dropped).

## Impact on SPEC.md

- §13 / packages: MCP tool list.

## Open questions

None — read-heavy MCP first; mutate later if needed.
