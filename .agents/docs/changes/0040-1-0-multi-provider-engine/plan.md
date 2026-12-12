# Plan: stackr 1.0 multi-provider engine (Linux)

Spec: [spec.md](spec.md) · Issue: #40 · Branch: `1.0.0` · PR: —

Flint implements. Forge reviews. **Integrator** (router) owns CHANGELOG/plan/status merges.

Security gates G0→G5 in spec. T2+T3 first; T1/T4 wait for G0.

## Phase 0a: G0 security (parallel)

- [x] T2 [security] [api] Harden ALL webui mutate surfaces + mcp-server (R2) — skills: security-and-hardening, test-driven-development — review: security-and-hardening — verify: cd src/stackr-webui && bun test server/utils/localAuth.test.ts; cargo test -p stackr-mcp-server --manifest-path src/Cargo.toml
- [x] T3 [security] [data] Refuse Unknown adopt + doctor Release (R3) — skills: test-driven-development, incremental-implementation — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml adopt provenance doctor

## Checkpoint G0

- [x] T2+T3 merged to `1.0.0`; Forge review; no unauthenticated mutate route remains

## Phase 0b: After G0

- [x] T1 [infra] [docs] install.sh source+branch with SHA pin (R1) — skills: test-driven-development, ci-cd-and-automation — review: security-and-hardening — verify: cargo test -p stackr-cli --test install_sh --manifest-path src/Cargo.toml — depends: T2, T3
- [x] T4 [api] [data] Provider trait + wrap sources + golden plan snapshots (R4) — skills: incremental-implementation, test-driven-development, api-and-interface-design — review: code-review-and-quality — verify: mise run test — depends: T3
- [x] T14 [security] Remove curl|sh from nix/cursor core apps (R14) — skills: security-and-hardening, test-driven-development — review: security-and-hardening — verify: rg -n 'curl.*\\| *(ba)?sh' src/stackr-core/core-apps && mise run test — depends: T2

## Checkpoint Foundation

- [x] T1,T4,T14 on `1.0.0`; lint+test green

## Phase 1: Owner + host + cache

- [x] T5a [data] state.json schema 2 migration (R5) — skills: test-driven-development, deprecation-and-migration — review: code-review-and-quality — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml state — depends: T4
- [x] T5b [data] apt/nix detect_owner + check (R6) — skills: test-driven-development — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml — depends: T5a, T4
- [x] T5c [security] apt/nix owner update + release-only uninstall (R6) — skills: test-driven-development, security-and-hardening — review: security-and-hardening — verify: mise run test — depends: T5b, T6
- [x] T6 [api] HostProfile + providers settings + multi-sources resolution (R7, R8) — skills: incremental-implementation, test-driven-development — review: code-review-and-quality — verify: mise run test — depends: T4
- [x] T8a [security] [perf] CAS cache core + download migration (R10) — skills: test-driven-development, security-and-hardening — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml cache download — depends: T4
- [x] T8b [perf] npm/cargo/nix cache adapters + cache CLI (R10) — skills: performance-optimization, test-driven-development — review: security-and-hardening — verify: mise run test — depends: T8a
- [x] T7 [security] stackr init + verified nix bootstrap via cache (R9) — skills: incremental-implementation, security-and-hardening — review: security-and-hardening — verify: mise run test — depends: T6, T8a, T14

## Checkpoint Core

- [x] Phase 1 green on `1.0.0`

## Phase 2: Non-package + Linux PMs

- [x] T9a [api] override modes in config/apps (R11) — skills: test-driven-development — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml userconfig — depends: T6
- [x] T9b [api] dir + repo runtime providers (R11) — skills: incremental-implementation, test-driven-development — review: code-review-and-quality — verify: mise run test — depends: T4, T9a
- [x] T9c [security] compose provider + hard-fail lint (R11) — skills: security-and-hardening, test-driven-development — review: security-and-hardening — verify: mise run test — depends: T9b
- [x] T10a [data] DnfProvider (R12) — skills: test-driven-development — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml — depends: T5c, T6
- [x] T10b [data] PacmanProvider (R12) — skills: test-driven-development — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml — depends: T5c, T6
- [x] T10c [data] ApkProvider (R12) — skills: test-driven-development — review: security-and-hardening — verify: cargo test -p stackr-core --manifest-path src/Cargo.toml — depends: T5c, T6
- [x] T10d [security] apt repo + keyring #28 (R12) — skills: security-and-hardening, test-driven-development — review: security-and-hardening — verify: mise run test — depends: T5c, T8a, T7
- [x] T13 [data] --allow-unmanaged bare adopt #29 M2 (R13) — skills: test-driven-development — review: security-and-hardening — verify: mise run test — depends: T5b

## Close-out

- [x] T11 [docs] SPEC/ADR/ROADMAP/human docs + archive — skills: documentation-and-adrs, workspace-changes — review: code-review-and-quality — verify: mise run lint && mise run test — depends: T10d, T9c, T13, T1, T8b
