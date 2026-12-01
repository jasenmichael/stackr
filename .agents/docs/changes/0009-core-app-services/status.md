# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11

## Now
- Product + layout + rename + ports + Mac PR test wired
- **Human merge gate:** run `E2E_FULL=1 tests/e2e/core-apps/run.sh` locally, check the PR box
- Then merge #11 → version workflow tags **v0.4.0** (only after CI green + that box)

## Do not redo
- Do not rename PR off `release v0.4.0`
- Do not put `Cargo.toml` / `.dockerignore` back at the git root
- Do not add `E2E_FULL=1` to CI/release workflows yet
- Do not add a weekly Mac workflow or second Mac arch on every PR

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
