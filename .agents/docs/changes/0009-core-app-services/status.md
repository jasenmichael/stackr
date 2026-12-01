# Status

Updated: 2026-12-01
Branch: development
PR: #11 https://github.com/jasenmichael/stackr/pull/11 — **not merge-ready until CI green on HEAD**

## Now
- Open task: wait for CI on `dd99240`+docs push; then merge for v0.4.0
- Done: turquoise brand, solid 3-tone icon, app services, gui≡webui page parity (Setup/Stacks/Services/Doctor), sticky webui sidebar, services `--dir` fix, changelog/PR refresh
- Blockers: CI must be green (lint / ubuntu+macos test / msrv). Manual smoke still recommended (gui+webui pages, favicon `?v=11`)
- Tree: clean after this status commit

## Next
1. Confirm CI green on latest HEAD
2. Merge #11 → version workflow tags v0.4.0
3. Spot-check gui + webui after merge tag

## Do not redo
- Do not rename PR off `release v0.4.0`

<!-- Agents: rewrite this file at every handoff. See workspace-continue. -->
