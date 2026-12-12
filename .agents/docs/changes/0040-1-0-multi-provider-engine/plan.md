# Plan: stackr 1.0 multi-provider engine (Linux)

Spec: [spec.md](spec.md) · Issue: #40 · Branch: `1.0.0` · PR: —

Flint implements. Forge reviews each PR into `1.0.0` (stay draft). Lanes A–D parallel; E–I after D.

## Phase 0: Parallel foundation (Lanes A–D)

- [ ] T1 [infra] [docs] install.sh source+branch path (R1) — skills: test-driven-development, incremental-implementation, ci-cd-and-automation — review: code-review-and-quality — verify: cargo test -p stackr-cli --test install_sh --manifest-path src/Cargo.toml
- [ ] T2 [security] [api] Harden loopback webui + mcp-server auth (R2) — skills: security-and-hardening, test-driven-development — review: security-and-hardening — verify: mise run test
- [ ] T3 [security] [data] Refuse Unknown adopt + doctor Release (R3) — skills: test-driven-development, incremental-implementation — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml adopt provenance doctor
- [ ] T4 [api] [data] Provider trait + migrate existing sources (R4) — skills: incremental-implementation, test-driven-development, api-and-interface-design — review: code-review-and-quality — verify: mise run test

## Checkpoint: Foundation

- [ ] A–D merged to `1.0.0`; `mise run lint` + `mise run test` green

## Phase 1: Owner + host + cache (after T4)

- [ ] T5 [data] state.json schema 2 + apt/nix detect_owner + owner check/update (R5, R6) — skills: test-driven-development, deprecation-and-migration — review: security-and-hardening — verify: mise run test — depends: T4
- [ ] T6 [api] HostProfile scan + stackr host/status + providers settings + multi-sources (R7, R8) — skills: incremental-implementation, test-driven-development — review: code-review-and-quality — verify: mise run test — depends: T4
- [ ] T7 [security] [docs] stackr init wizard + verified nix bootstrap (R9) — skills: incremental-implementation, security-and-hardening — review: security-and-hardening — verify: mise run test — depends: T6
- [ ] T8 [perf] [security] Content-addressed artifact cache (R10) — skills: test-driven-development, security-and-hardening, performance-optimization — review: security-and-hardening — verify: mise run test — depends: T4

## Checkpoint: Core APM

- [ ] T5–T8 green on `1.0.0`

## Phase 2: Non-package + Linux PMs

- [ ] T9 [api] dir/compose/repo providers + overrides (R11) — skills: incremental-implementation, test-driven-development — review: security-and-hardening — verify: mise run test — depends: T4, T6
- [ ] T10 [security] [data] dnf/pacman/apk + apt repo/keyring #28 (R12) — skills: test-driven-development, security-and-hardening — review: security-and-hardening — verify: mise run test — depends: T5, T8

## Close-out

- [ ] T11 [docs] Merge spec into SPEC.md, ADRs, ROADMAP, human docs, archive change — skills: documentation-and-adrs, workspace-changes — verify: mise run lint — depends: T10
