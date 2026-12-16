# Status: 0041-desired-state-package-manager

Updated: 2026-12-16

## Where

- Branch: `feat/0041-desired-state-package-manager` (from `1.0.0`)
- Issue: #41
- Spec: Approved (owner intent confirmed)

## Done

- Intent interview locked; issue #41; change folder + spec/plan

## Now

- T4: `stackr search` — host PMs if present; nix/brew/npm/cargo/… always (core-app / API), even if not installed

## Next

- T5–T8 per plan

## Clarifications (owner)

- Distro PMs (apt/dnf/pacman/apk): search only when already on the system.
- Portable PMs (nix, brew, …): search even if missing, as long as stackr can install them (core apps / viable managers).

## Blockers

- None
