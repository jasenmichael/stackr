# Status: 0040-1-0-multi-provider-engine

Updated: 2026-12-16

## Where

- Branch: `development` (tip includes former `1.0.0` lane)
- Issue: #40
- Release PR: #39 (`development` → `main`, title `release v1.0.0`, draft)

## Done

- G0 T2+T3, T1 install source, T4 provider trait, T14 no curl|sh
- Phase 1: T5a/b/c, T6 host+providers, T7 init, T8a/b cache
- Phase 2: T9a overrides, T9b dir+repo runtime, T9c compose hard-fail,
  T10a/b/c dnf/pacman/apk, T10d apt repo+fingerprint, T13 `--allow-unmanaged`
- T11 SPEC/plan/status/ROADMAP/CHANGELOG tip sync
- Desired-state packages (#41) on tip
- Role docs corrected: Forge implements; Flint reviews
- VERSION/CHANGELOG prepared for **1.0.0** (`release.mjs prepare --bump major`);
  version-bump prefers prepared VERSION so CI does not publish 0.7.0

## Now

- Hand off to Flint for full review of `development` → `main` (PR #39)
- Keep PR #39 draft until Flint thumbs up; Founder marks Ready / merges

## Next

- Local E2E quick + full before merge
- Merge PR #39 (prefer merge commit); Version workflow tags `v1.0.0`

## Blockers

- None for Forge close-out; merge waits on Flint + Founder
