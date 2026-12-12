# Status: 0040-1-0-multi-provider-engine

Updated: 2026-12-12

## Where

- Branch: `1.0.0`
- Issue: #40
- Worktrees: `stackr-wt-t1` (T1 done locally), `t2`/`t3`/`t4` WIP — reordered by review

## Review consensus (Claude + Cursor + Forge)

- **Not solid as first written.** Patched spec/plan applied.
- Agree on product direction + locked safety defaults.
- Require: G0 = T2+T3 first; expand R2 to all mutate routes; no token-mint endpoint; T1 needs SHA pin; T4 after T3; split T5–T10; cache before bootstrap; ban all core curl|sh; integrator owns CHANGELOG.

## Done

- Spec/plan v2 with reviewer patches
- T1 commit on `feat/0040-t1-install-source` (`0d16c0df`) — hold merge until G0

## Now

- Finish T2 + T3 only (G0)
- Pause merging T1/T4 until G0 green
- Then T14, T1 (rebase pin), T4

## Next

- Phase 1 splits T5a/b/c, T6, T8a/b, T7
- Phase 2 T9*/T10*/T13
- Close-out T11

## Blockers

- G0 not green yet
