# Plan: Skills via npx skills + stackr.yml

Spec: [spec.md](spec.md) · Issue: #24 · Branch: `refactor/0024-skills-via-npx` · PR: —

## Phase 1: Layout + config schema

- [x] T1 [data] Move `src/stackr-core/skills` → repo-root `skills/`; symlink or drop in-crate path; remove `include_dir!` embed (R1) — skills: test-driven-development, deprecation-and-migration — review: code-review-and-quality — verify: cargo test --manifest-path src/Cargo.toml -p stackr-core skills::
- [x] T2 [data] Add `skills:` to `Settings` / `stackr.yml` parse+defaults; surgical set/list helpers (R2, R7) — skills: test-driven-development — review: code-review-and-quality — verify: cargo test --manifest-path src/Cargo.toml -p stackr-core settings:: — depends: T1

## Phase 2: Manager core + CLI

- [x] T3 [api] Skills manager: Node probe, plan `npx skills` cmds, EventSink execution, config reconcile (R3–R5, R10) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test --manifest-path src/Cargo.toml -p stackr-core — depends: T2
- [x] T4 Expand `stackr skills` subcommands list/add/remove/update/sync|install + `--json` (R6) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test --manifest-path src/Cargo.toml -p stackr-cli — depends: T3

## Phase 3: MCP + UI

- [x] T5 [api] MCP skills tools via CLI wrappers (R8) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test --manifest-path src/Cargo.toml -p stackr-mcp — depends: T4
- [x] T6 [ui] Gui + webui Skills management (list/add/remove/update/sync) (R9) — skills: incremental-implementation, frontend-ui-engineering, better-ui, better-writing, shadcn-vue — review: better-interface, interface-review — verify: cargo test --manifest-path src/Cargo.toml -p stackr-gui — depends: T4

## Phase 4: Close-out

- [x] T7 [docs] SPEC §3/§7/§11.2/layout, docs/skills.md + cli/agents, ADR, CHANGELOG, AGENTS CLI-write exception (R12) — skills: documentation-and-adrs, workspace-changes — review: — verify: rg -n 'embedded in the binary' docs SPEC.md || true — depends: T5,T6
- [x] T8 [docs] Archive change 0024 after merge to development/main cut — skills: workspace-changes — verify: node scripts/workspace/change.mjs list — depends: T7
