# Plan: Adopt foreign installs; audit takeover

## Tasks

- [x] T1 [api] Provenance classifier + unit tests (R3) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --lib provenance:: — depends:
- [x] T2 [api] `Stackr::adopt` / `--reinstall` plan path + state record (R1, R2) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-cli --test m1_lifecycle — depends: T1
- [x] T3 [api] Doctor issues + FixChoice::Adopt (R4) — skills: incremental-implementation, test-driven-development — review: code-review-and-quality — verify: cargo test -p stackr-core --lib doctor:: — depends: T2
- [x] T4 [docs] SPEC + cli/guide + CHANGELOG; status handoff (R5, R7) — skills: documentation-and-adrs, workspace-continue — review: — verify: rg -n "adopt|provenance" SPEC.md docs/cli.md docs/guide.md — depends: T3

## Close-out

- [x] T5 [docs] Merge adopt into SPEC; archive notes — skills: documentation-and-adrs, workspace-continue — review: — verify: mise run test — depends: T4
