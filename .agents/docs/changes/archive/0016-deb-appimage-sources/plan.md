# Plan: Typed deb + appimage sources

## Tasks

- [x] T1 [api] [data] Parse `Source::AppImage` / `Source::Deb` + resolve defaults (R1, R2, R4) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --lib app:: source:: — depends:
- [x] T2 [api] Built-in install/uninstall + state files + provenance (R3, R5) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality, security-and-hardening — verify: cargo test -p stackr-core --lib — depends: T1
- [x] T3 Migrate `orca` (R6) — skills: incremental-implementation, stackr-app-improve — review: code-review-and-quality — verify: cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- --dir "$(mktemp -d)" app validate orca — depends: T2
- [x] T4 [docs] SPEC §4.3 + docs/skills + ROADMAP + CHANGELOG (R7) — skills: documentation-and-adrs — review: — verify: rg -n "appimage|type: deb" SPEC.md docs/apps.md — depends: T3

## Close-out

- [x] T5 [docs] Archive — skills: documentation-and-adrs, workspace-continue — review: — verify: mise run test — depends: T4
