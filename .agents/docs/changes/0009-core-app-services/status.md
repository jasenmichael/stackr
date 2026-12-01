# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11

## Now
- 0009 product work complete (MCP Settings-only sealed)
- Layout: Cargo → `src/`; dockerignore → `docker/`; PR CI Linux-only
- Rename in flight: `src/webui` → `src/stackr-webui`, `src/website` → `src/stackr-website`
- Next: commit + push rename; restore full PR body; CI green; then merge → tag **v0.4.0**

## Do not redo
- Do not rename PR off `release v0.4.0`
- Do not put `Cargo.toml` / `.dockerignore` back at the git root
- Do not restore macOS on PR CI matrix

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
