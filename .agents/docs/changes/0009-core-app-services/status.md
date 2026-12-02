# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11

## Now
- Local E2E quick + full: human verified (boxes checked)
- Final release-doc sync on this tip: Unreleased lists every prior SHA through
  `71434e5e`, tip subject line for this commit, PR body carries tip SHA
- Next: CI green on this HEAD → check CI box → merge → version workflow tags **v0.4.0**

## Do not redo
- Do not rename PR off `release v0.4.0`
- Do not put `Cargo.toml` / `.dockerignore` back at the git root
- Do not re-add post-merge Docker E2E to Actions
- Do not make `E2E_FULL` auto-wipe `.data` again (use `--fresh` / `E2E_UNINSTALL=1` explicitly)
- Do not tick human sign-off boxes for the user
- Batch all doc fixes; one push

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
