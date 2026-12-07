# Plan: Core app services for webuis

## Phase 1 — Schema + core apps

- [x] T1 [data] Optional `label` on `ServiceDef`; update tests — skills: test-driven-development — review: code-review-and-quality — verify: cargo test -p stackr-core parses_services
- [x] T2 [docs] Add/fix `services:` on core apps with webuis/apis (pi-pocket + labels on existing) — skills: stackr-app-improve, source-driven-development — review: — verify: cargo run -q -p stackr-cli -- app validate — depends: T1

## Phase 2 — Surfaces + docs

- [x] T3 [api] Surface services in `stackr info` (+ GUI/webui detail) — skills: incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-gui info_json — depends: T1
- [x] T4 [docs] Clarify exposes vs services in docs/apps.md, docs/services.md, SPEC §12b; status handoff — skills: documentation-and-adrs, workspace-continue — review: — verify: rg -n "exposes.*PATH|services:" docs/apps.md docs/services.md SPEC.md — depends: T2,T3
