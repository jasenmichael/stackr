# Status: 0041-desired-state-package-manager

Updated: 2026-12-16

## Where

- Branch: `feat/0041-desired-state-package-manager` (from `1.0.0`)
- Issue: #41
- Spec: Approved → Built (T1–T8) → merging into `1.0.0`

## Done

- T1–T8: packages settings/CLI, providers prefer, search (host + portable PMs + recipes),
  install-package, apply (+ nix bootstrap), SPEC/docs/CHANGELOG
- Clippy fix; `mise run lint` + `mise run test` green

## Clarifications (owner)

- Distro PMs: search only when already on the system.
- Portable PMs (nix, brew, …): search even if missing (core-app installable).
- Recipes optional; only for custom packages that do not appear in PM search.

## Next

- Land on `1.0.0` (owner asked merge)
- GUI/WebUI surfaces for packages + prefer (follow-up)
- Later: fold `1.0.0` toward `development` / release PR #39 path when owner cuts that

## Blockers

- None
