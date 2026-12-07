# Plan: Harden packages (MCP slice)

## Tasks

- [x] T1 Expand `stackr-mcp` tools via cliwrap (R1, R2) — skills: test-driven-development, incremental-implementation — review: code-review-and-quality — verify: cargo test -p stackr-mcp — depends:
- [x] T2 [docs] packages/agents + ROADMAP split remaining harden items (R3, R4) — skills: documentation-and-adrs — review: — verify: rg -n "list_apps|doctor" docs/packages.md — depends: T1

## Close-out

- [x] T3 Archive — skills: documentation-and-adrs, workspace-continue — review: — verify: node scripts/workspace/change.mjs list — depends: T2
