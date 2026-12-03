# Plan: doctor PATH shadowing warnings

## Tasks

- [x] T1 [api] `which_all` + shadowed issue in doctor (R1–R3) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --lib doctor:: — depends:
- [x] T2 [docs] SPEC §7.2 + docs + ROADMAP + CHANGELOG (R4) — skills: documentation-and-adrs — review: — verify: rg -n "shadow" SPEC.md docs/ — depends: T1

## Close-out

- [x] T3 [docs] Archive — skills: documentation-and-adrs, workspace-continue — review: — verify: node scripts/workspace/change.mjs list — depends: T2
