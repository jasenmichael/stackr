# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11

## Now
- Package rename shipped; ports (7437/7438) + mise clarify + Mac PR test restore pending push
- PR CI: `cargo test` on `ubuntu-latest` + `macos-latest` (one arch each)
- Next: CI green on HEAD; then merge #11 → tag **v0.4.0**
- Before first release: run `E2E_FULL=1 tests/e2e/core-apps/run.sh` by hand (CI never starts full set)

## Do not redo
- Do not rename PR off `release v0.4.0`
- Do not put `Cargo.toml` / `.dockerignore` back at the git root
- Do not add a weekly Mac workflow or second Mac arch on every PR
- Do not rename `src/stackr-webui` / `src/stackr-website` back to short names

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
