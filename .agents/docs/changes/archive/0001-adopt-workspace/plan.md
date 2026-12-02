# Plan: adopt the workspace layout

Audited 2026-11-30 at `origin/development` 4c688d4 (PR #1). Doctor before: 16 errors, 6 warnings.
Approved by the owner on 2026-11-30 with every recommendation below; applied on `development`
so it ships with 0.1.0.

## Decisions (approved)

- D1 Baseline: on top of PR #1 (`development`), not today's main.
- D2 Keep `src/crates/*`; package paths in `.agents/workspace.json` point there.
- D3 ~~`Cargo.toml`, `Cargo.lock`, `.cargo/` at root~~ → superseded 2026-12-01: workspace under `src/`; `dist-workspace.toml` stays at git root (`cargo:src`).
- D4 `core-apps` link stays at the root (`root.allow`); `skills/` is already the standard place for user skills.
- D5 `.agents/skills` becomes a managed folder (skills-sync); the repo's own `skills/` is a `path` source, linked for developers. They are user skills, so no `internal` flag. `.claude/skills` → `../.agents/skills`.
- D6 `VERSION` is a plain semver line; stackr's own release flow (`version.yml`, `stackr release --write`) keeps writing it, so `version.targets` is empty and there is no `version:sync` task.
- D7 `SPEC.md` moves back to the root.
- D8 `.agents/docs/decisions.md` stays whole; new decisions are ADRs (ADR 0003 points to the log).
- D9 `.cursor/mcp.json` removed (owner, 2026-11-30): it pointed Cursor at `localhost:3000/mcp`, which only exists while someone runs `npm run dev` in `src/website`, so it showed as a failed server the rest of the time. Developers add it to their own editor config.
- D10 ~~`.dockerignore` at root~~ → superseded 2026-12-01: `docker/.dockerignore` + `--ignorefile`.
- D11 `mise.toml` wraps today's commands; CI unchanged.
- D12 Add `LICENSE-MIT` and `LICENSE-APACHE` for the declared `MIT OR Apache-2.0`. Doctor only knew `LICENSE`/`LICENSE.md`, so it warned; fixed upstream in jasenmichael/skills#2 (accepts `LICENSE-<ID>`), and the vendored `scripts/workspace/doctor.mjs` carries the same change.

## Phase 1: Additive

- [x] T1 `.agents/workspace.json` (packages, profiles core/ui/extras, `root.allow`)
- [x] T2 `.agents/docs/{adrs,changes,templates}`, backlog, `.editorconfig`, `.gitattributes` (`CHANGELOG.md merge=union`), `.github` community files and templates, vendored `scripts/workspace/`, `mise.toml` (D11)
- [x] T3 This plan and its spec

## Phase 2: Docs and agent files

- [x] T4 `CLAUDE.md`: symlink → one-line file `@AGENTS.md`
- [x] T5 `git mv .agents/docs/SPEC.md SPEC.md` and update every reference (D7)
- [x] T6 Plain `VERSION` (D6); its comment moves into docs/release.md
- [x] T7 ADR 0003: the decision log (D8)

## Phase 3: Source moves

- None (D2).

## Phase 4: Tooling and skills

- [x] T8 `.gitignore` `/data/`; `.agents/skills` managed, `.claude/skills` → `../.agents/skills` (D5); `skills-sync sync`; AGENTS.md routing block; `.agents/skills.lock.json`

## Phase 5: Approved decisions

- [x] T9 `LICENSE-MIT`, `LICENSE-APACHE` (D12)
