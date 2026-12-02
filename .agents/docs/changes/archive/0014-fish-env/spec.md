# Spec: fish support for env.sh

- Change: `0014-fish-env` · Issue: #14 · Type: feat
- Status: Approved
- Branch: `development`

## Problem

`$STACKR_DIR/env.sh` is POSIX. bash/zsh/sh get an rc line. Fish users get nothing — nix profile / npm-global PATH never load in new fish shells.

## Goals

1. Fish shells load the same app env stackr already wrote for POSIX shells.
2. One guarded line in fish config (same marker idea as bash).
3. No new dependency (no bass plugin required).

## Non-goals

- Rewriting every app `env:` line in fish syntax.
- Changing PATH refresh probe for fish beyond what pathenv already does.

## Requirements

- **R1** While writing `env.sh`, also write `$STACKR_DIR/env.fish` that sources `env.sh` via bash and imports newly exported variables into fish (`set -gx`), once per shell (`__stackr_env` guard).
- **R2** Ensure `~/.config/fish/config.fish` contains one guarded `source` of `env.fish` (create parent dirs as needed), using the same `# added by stackr` marker family.
- **R3** Empty env → remove `env.fish` like empty `env.sh`.
- **R4** Unit tests cover fish file render + config.fish line idempotency.
- **R5** SPEC §6.3 + decisions.md mention fish; ROADMAP Next item cleared on ship.

## Impact on SPEC.md

- §6.3: fish `env.fish` + `config.fish` alongside bash/zsh rc files.

## Open questions

None — POSIX `env.sh` remains source of truth; fish imports via bash.
