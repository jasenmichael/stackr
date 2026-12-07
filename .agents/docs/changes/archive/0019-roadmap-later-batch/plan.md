# Plan: ROADMAP Later batch (#19)

## Tasks

- [x] T1 `stackr-troubleshoot` skill + SPEC §11.2 (R1) — skills: incremental-implementation, documentation-and-adrs — review: code-review-and-quality — verify: cargo test -p stackr-core skills:: — depends:
- [x] T2 [data] Optional checksum on appimage/deb + require_checksum (R2, R3) — skills: test-driven-development, incremental-implementation — review: security-and-hardening, code-review-and-quality — verify: cargo test -p stackr-core urlbin — depends:
- [x] T3 Richer stackr-services health lifecycle (R4) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-services — depends:
- [x] T4 [ui] Webui websocket live plan/output (R5) — skills: incremental-implementation, frontend-ui-engineering, better-ui — review: better-interface — verify: cd src/stackr-webui && npm test — depends: T2
- [x] T5 [infra] Bun --compile webui release reliability (R6) — skills: ci-cd-and-automation, incremental-implementation — review: code-review-and-quality — verify: bash -n scripts/pack-webui-release.sh — depends:

## Close-out

- [x] T6 [docs] SPEC + docs + CHANGELOG + ROADMAP; archive — skills: documentation-and-adrs, workspace-continue — review: — verify: mise run test — depends: T1, T2, T3, T4, T5
