# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11

## Now
- Local E2E quick + full: human verified (boxes checked)
- Unreleased commit list includes `fe1ca441`; a git commit cannot embed its own SHA, so the
  tip docs commit that adds that line is listed in the PR body after push (API), not as a
  self-hash inside its own tree
- Next: CI green on this HEAD → merge → version workflow tags **v0.4.0**

## Do not redo
- Do not rename PR off `release v0.4.0`
- Do not put `Cargo.toml` / `.dockerignore` back at the git root
- Do not re-add post-merge Docker E2E to Actions
- Do not make `E2E_FULL` auto-wipe `.data` again (use `--fresh` / `E2E_UNINSTALL=1` explicitly)
- Do not tick human sign-off boxes for the user
- Batch local work; one push (avoid CI thrash)

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
