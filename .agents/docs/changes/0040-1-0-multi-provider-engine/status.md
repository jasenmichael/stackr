# Status: 0040-1-0-multi-provider-engine

Updated: 2026-12-12

## Where

- Branch: `1.0.0`
- Issue: #40
- Worktrees: prefer main checkout on `1.0.0` (avoid divergence)

## Done

- G0 T2+T3, T1 install source, T4 provider trait, T14 no curl|sh
- Phase 1: T5a/b/c, T6 host+providers, T7 init, T8a/b cache
- Phase 2: T9a overrides, T9b dir+repo runtime, T9c compose hard-fail,
  T10a/b/c dnf/pacman/apk, T10d apt repo+fingerprint, T13 `--allow-unmanaged`
- T11 SPEC/plan/status/ROADMAP/CHANGELOG tip sync

## Now

- Forge review of `1.0.0`; keep PR draft until asked

## Next

- Full-branch review (G5); soak schemas on 0.x tags before a real `v1.0.0` cut

## Blockers

- None for remaining plan tasks on this change
