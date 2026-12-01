# Plan: Companions: webui, mcp, services, user config

Spec: [spec.md](spec.md) · Issue: #8 · Branch: `feat/0008-companions-webui-mcp-services` · PR: draft

## Phase 1: Core schema + user settings merge

- [x] T1 [data] Add `services:` to `AppDef` + schemars; validate types; fixture test (R1) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --lib -- services — depends:
- [x] T2 [data] Layout paths for `config/apps/<id>.yml` and `run/`; user settings load + allowlisted merge (R2, R3, R8) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-core --lib — depends: T1
- [x] T3 Expand `RESERVED_IDS`; document in schema/help (R9) — skills: incremental-implementation — verify: cargo test -p stackr-core --lib — depends: T1

## Phase 2: CLI wrappers + MCP

- [x] T4 [api] Shared CLI wrapper helpers (invoke `stackr` with `--dir`, parse JSON where available) — skills: incremental-implementation, test-driven-development — verify: cargo test -p stackr-core --lib — depends: T2
- [x] T5 `stackr-mcp` stdio MCP binary with list/info tools via wrappers (R4, R12) — skills: incremental-implementation, source-driven-development — review: security-and-hardening — verify: cargo test -p stackr-mcp — depends: T4
- [x] T6 `stackr-mcp-server` HTTP MCP on loopback; `mcp-server.yml` + run status (R5, R11) — skills: incremental-implementation, source-driven-development — review: security-and-hardening — verify: cargo test -p stackr-mcp-server — depends: T4, T5

## Phase 3: Services

- [x] T7 [api] `stackr-services` command-type engine: start/stop/status/re-adopt; stackr-app services from merge (R6) — skills: incremental-implementation, test-driven-development — review: security-and-hardening — verify: cargo test -p stackr-services — depends: T2
- [x] T8 Host-only `$STACKR_DIR/services/<id>/service.yml` create/list (R6) — skills: incremental-implementation, test-driven-development — verify: cargo test -p stackr-services — depends: T7

## Phase 4: Webui + CLI entrypoints

- [x] T9 [ui] Scaffold `src/webui` Nuxt app; websockets status stub; read merged apps (R7, R11) — skills: incremental-implementation, frontend-ui-engineering — review: better-interface — verify: cd src/webui && npm run generate — depends: T2, T7
- [x] T10 [ui] Webui: edit user settings; start/stop/monitor mcp-server; first-run version probe (R5, R7) — skills: frontend-ui-engineering, incremental-implementation — review: better-interface, security-and-hardening — verify: cargo test --workspace — depends: T6, T9
- [x] T11 CLI commands `stackr webui|mcp|mcp-server|services` (+ help) (R10) — skills: incremental-implementation — verify: cargo test -p stackr-cli — depends: T5, T6, T7, T9

## Close-out

- [x] T12 [docs] Update SPEC.md §4/§13, ROADMAP, AGENTS layout, CHANGELOG; accept ADR 0004; archive change — skills: documentation-and-adrs, workspace-changes — verify: cargo fmt --check && cargo test --workspace — depends: T11
