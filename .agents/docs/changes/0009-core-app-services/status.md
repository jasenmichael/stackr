# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11

## Now
- Docker E2E removed from CI; staged **local** gate on the PR (quick → full)
- Human: run the two copy-paste commands, check boxes; then merge when CI green
- Next: CI green on HEAD → local E2E → merge → tag **v0.4.0**

## Do not redo
- Do not rename PR off `release v0.4.0`
- Do not put `Cargo.toml` / `.dockerignore` back at the git root
- Do not re-add post-merge Docker E2E to Actions
- Do not make `E2E_FULL` auto-wipe `.data` again (use `--fresh` / `E2E_UNINSTALL=1` explicitly)

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
