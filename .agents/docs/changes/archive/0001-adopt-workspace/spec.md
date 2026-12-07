# Adopt the workspace layout

- Change: `0001-adopt-workspace` · Issue: PR #1 · Type: chore
- Branch: `development` (PR #1, Release v0.1.0)
- Status: Shipped
- Created: 2026-11-30

## Summary

Bring the repo up to the standard workspace layout before the first release (0.1.0), on top of
PR #1's restructure (`src/crates/*`, `tests/e2e/`, `VERSION`, `build/`). This is config and agent
plumbing only: no behavior, build output or release-flow changes.

## Goals

- `.agents/workspace.json` describes the packages, skill profiles and root allowlist.
- `node scripts/workspace/doctor.mjs` passes.
- Agents get skill routing in AGENTS.md; development skills link through `.agents/skills`.
- License files exist for the declared `MIT OR Apache-2.0`.

## Non-goals

- Flattening `src/crates/*` to `src/*` (kept; see plan D2).
- Changing CI or the release flow (`version.yml`, `stackr release --write`); mise only wraps today's commands.
- Splitting `.agents/docs/decisions.md` into ADRs.

## Requirements

- R1 Doctor reports no errors.
- R2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` stay green.
- R3 `SPEC.md` is at the root again and every reference to it points there.
- R4 `VERSION` is a plain semver line and the version-sync test still passes.

## Acceptance criteria

- [x] R1: `node scripts/workspace/doctor.mjs` exits 0.
- [x] R2: the three cargo commands pass on the branch.
- [x] R3: `git grep -n ".agents/docs/SPEC.md"` finds nothing.
- [x] R4: `VERSION` is `0.0.1` with no comment header; the version test passes.

## Impact on SPEC.md

None (layout and tooling only).
