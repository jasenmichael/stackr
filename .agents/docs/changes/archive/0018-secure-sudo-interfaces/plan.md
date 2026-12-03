# Plan: Secure sudo across all interfaces

## Tasks

- [x] T1 Server `stackrMutate` + `/api/run` sudoPassword (R1, R2, R4) — skills: test-driven-development, incremental-implementation, security-and-hardening — review: security-and-hardening, code-review-and-quality — verify: cd src/stackr-webui && node --experimental-strip-types --test server/utils/stackrSudo.test.ts — depends:
- [x] T2 [ui] Client plan→password→run for all mutate pages (R3) — skills: incremental-implementation, better-writing, frontend-ui-engineering — review: better-interface — verify: rg -n "stackrRun|sudoPassword|promptSudo" src/stackr-webui/app — depends: T1
- [x] T3 [docs] SPEC + cli/webui/desktop/agents + CHANGELOG (R5); MCP policy (R6 docs) — skills: documentation-and-adrs — review: — verify: rg -n "STACKR_SUDO|sudo needed|password" docs/cli.md docs/webui.md docs/desktop.md docs/agents.md — depends: T2

## Close-out

- [x] T4 [docs] Archive; ROADMAP if needed — skills: documentation-and-adrs, workspace-continue — review: — verify: mise run test — depends: T3
