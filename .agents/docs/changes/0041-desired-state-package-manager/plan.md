# Plan: Desired-state package manager (Pop Shop style)

Spec: [spec.md](spec.md) · Issue: #41 · Branch: `feat/0041-desired-state-package-manager` · Base: `1.0.0`

## Phase 1: Settings + CLI surface

- [x] T1 [data] Add `packages:` desired-state to settings + surgical YAML helper (R1) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml settings
- [x] T2 [api] CLI `stackr packages list|add|remove` (R1) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-cli --manifest-path src/Cargo.toml packages — depends: T1
- [x] T3 [api] CLI reorder/show `providers.prefer` as ordered preference list (R2) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-cli --manifest-path src/Cargo.toml — depends: T1

## Phase 2: Search + resolve + install without recipe

- [x] T4 [api] Package search adapters + `stackr search` (R3, R7) — host PMs only when present (apt/dnf/pacman/apk); portable PMs always searchable when they are core-apps or have an API (nix, brew, npm, cargo, …) even if not installed yet; recipe hits for custom apps — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml search — depends: T1
- [ ] T5 [api] Resolve + install-package via prefer order without recipe (R2, R4, R8) — skills: test-driven-development, incremental-implementation — review: security-and-hardening — verify: mise run test — depends: T3, T4
- [ ] T6 [api] `stackr apply` desired-state (dry-run + `--yes`) (R5) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: mise run test — depends: T2, T5

## Phase 3: Bootstrap + close-out

- [ ] T7 [security] Apply may bootstrap missing preferred nix when allowed (R6) — skills: test-driven-development, security-and-hardening — review: security-and-hardening — verify: mise run test — depends: T6
- [ ] T8 [docs] SPEC/docs/CHANGELOG/status close-out (R1–R8) — skills: documentation-and-adrs, workspace-changes — review: code-review-and-quality — verify: mise run lint && mise run test — depends: T7
