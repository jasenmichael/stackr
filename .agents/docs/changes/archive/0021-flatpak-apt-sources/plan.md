# Plan: Flatpak + apt (#21)

## Tasks

- [x] T1 [data] `Source::Flatpak` + `Source::Apt` parse/validate + source defaults (R1,R2,R4) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality, security-and-hardening — verify: cargo test -p stackr-core --lib source:: app:: registry:: — depends:
- [x] T2 Core app `flatpak` + docs/skill/SPEC/CHANGELOG (R3,R5) — skills: incremental-implementation, documentation-and-adrs, stackr-new-app — review: code-review-and-quality — verify: cargo test --manifest-path src/Cargo.toml first_run_copies_core_apps — depends: T1

## Close-out

- [x] T3 [docs] Archive; ROADMAP/backlog; issue close — skills: documentation-and-adrs, workspace-continue — review: — verify: mise run test — depends: T2
