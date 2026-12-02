# Spec: Adopt foreign installs; audit takeover

- Change: `0012-adopt-foreign-installs` · Issue: #12 · Type: feat
- Status: Approved
- Branch: `development` (user: stay on development; no PR to main yet)

## Problem

Users often already have a tool on PATH from the same official curl/npm/cargo path the stackr recipe uses. Today:

- Install skips “already installed” and never writes `state.json`.
- Doctor reports disabled+external but does not offer **adopt**.
- Enabled + installed + not recorded is silent — stackr never claims ownership.
- No first-class way to remove a foreign install and reinstall with stackr.

Auditing core apps one-by-one needs: detect install, classify provenance vs recipe, claim or reinstall.

## Goals

1. Classify each installed app’s provenance relative to the recipe `source` / expected locations.
2. Claim compatible foreign installs (`enabled` + `installed_by_stackr`) without re-running install.
3. Offer remove + reinstall with stackr when provenance is foreign or user wants a clean stackr layout.
4. Surface this in CLI (`adopt`) and doctor fix choices.
5. Keep “installed” = PATH probe; `state.json` remains ownership only.

## Non-goals

- Detecting every possible package manager (apt, brew, flatpak) beyond heuristics.
- Changing recipe install scripts of every core app in this change (audit happens after tooling exists).
- Auto-adopting without an explicit command or doctor `--fix` choice.

## Requirements

- **R1** `stackr adopt <id>...` (optional `--reinstall`): for each id, probe PATH. If not installed → error. If already recorded by stackr → note and skip (unless `--reinstall`). If installed and not recorded: classify provenance; on **compatible** or **unknown**, enable + `record_install` + refresh `env.sh` contribution; on **foreign**, refuse unless `--reinstall`.
- **R2** `--reinstall`: plan uninstall (force / anyway if needed) then install with stackr (same as force reinstall path), then record ownership.
- **R3** Provenance classifier (core): given app + resolved PATH locations of PATH exposes, return `Compatible` | `Foreign` | `Unknown` with a short reason. Heuristics by `source.type`:
  - `npm`: under npm prefix / `~/.npm-global`
  - `cargo`: under `~/.cargo/bin`
  - `github-release` / known `~/.local/bin` placements: under `~/.local/bin`
  - `nix`: under `/nix/store` or `~/.nix-profile` when detectable
  - `script` / else: `Unknown` (still allow adopt; `--reinstall` for certainty)
- **R4** Doctor: add `EnabledInstalledExternal` (enabled, installed, not recorded) with choices Adopt / Reinstall / Leave. Extend `DisabledInstalledExternal` choices to include Adopt (enable+claim) and Reinstall.
- **R5** `stackr info` / `--json` (or adopt `--json`) can show provenance + ownership for audit loops.
- **R6** Tests: fixture apps with fake PATH entries; adopt claims state; foreign refuses without `--reinstall`; doctor issue appears.
- **R7** Docs: cli.md, guide.md, SPEC §5/§7.2, doctor table.

## Impact on SPEC.md

- §5 `state.json`: adopt writes the same record as a successful install (no files unless known).
- §7.2 doctor table: new/updated rows for external installs + adopt/reinstall.
- §10 CLI: `stackr adopt`.

## Open questions

None blocking — defaults: unknown allows claim; foreign requires `--reinstall`.
