# Plan: fish support for env.sh

## Tasks

- [x] T1 `shellenv`: write `env.fish` + hook `config.fish` (R1–R4) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --lib shellenv:: — depends:
- [x] T2 [docs] SPEC §6.3 + decisions + ROADMAP + CHANGELOG (R5) — skills: documentation-and-adrs — review: — verify: rg -n "env.fish|config.fish" SPEC.md docs/ — depends: T1

## Close-out

- [x] T3 [docs] Status shipped; archive — skills: documentation-and-adrs, workspace-continue — review: — verify: node scripts/workspace/change.mjs list — depends: T2
