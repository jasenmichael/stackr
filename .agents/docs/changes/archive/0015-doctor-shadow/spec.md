# Spec: doctor PATH shadowing warnings

- Change: `0015-doctor-shadow` · Issue: #15 · Type: feat
- Status: Approved
- Branch: `development`

## Problem

An app can be “installed” (first `which` hits) while a *later* PATH entry is the one stackr owns, or the winning hit is not the stackr placement and a managed copy sits behind it. Users get confused updates/uninstalls.

## Goals

1. Doctor reports when a PATH expose resolves to more than one location and the winner is not a stackr-compatible placement while a later hit is.
2. Clear message naming the command, winning path, and shadowed stackr path.
3. Fix choices: leave (informational) — no auto-delete of foreign bins.

## Non-goals

- Changing the installed probe (still first-hit + version).
- Fixing shadow by rewriting PATH order automatically.

## Requirements

- **R1** New `IssueKind::CommandShadowed { command, winner, shadowed }` for enabled apps with PATH exposes when `which_all` finds ≥2 hits and winner is Foreign/unknown relative to source while a later hit is Compatible (reuse provenance heuristics per path).
- **R2** Doctor lists it; `--json` includes it; interactive fix offers Leave only (or optional note).
- **R3** Unit tests with fake PATH dirs.
- **R4** SPEC §7.2 + cli/guide doctor docs + CHANGELOG; clear ROADMAP Next line.

## Impact on SPEC.md

- §7.2 doctor table: new shadowed-command row.

## Open questions

None — informational only; no destructive fix.
