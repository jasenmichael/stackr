# Flatpak and apt sources

- Change: `0021-flatpak-apt-sources` · Issue: #21 · Type: feat
- Branch: `feat/0021-flatpak-apt-sources`
- Status: Shipped
- Created: 2026-12-02

## Summary

Add typed `source: flatpak` (`--user` + optional PATH shim) and `source: apt`
(`sudo: true` system packages). Ship core app `flatpak` for the CLI. No typed brew.

## Goals

1. GUI/desktop apps installable via Flathub without root (after `flatpak` exists).
2. Narrow apt path for true system packages.
3. Keep brew as existing core app + script formulae.

## Non-goals

- Typed `source: brew` / brew-formula.
- System-wide Flatpak (`--system`).
- User-level apt without root.

## Requirements

- **R1** `Source::Flatpak` with `id`, optional `remote` (default `flathub`), optional `branch`, optional `bin` (shim names; default last id segment lowercased).
- **R2** Install/update/uninstall use `flatpak … --user`; ensure Flathub remote; write/remove `~/.local/bin` shims.
- **R3** Core app `flatpak` (CLI) enabled false; user-level preferred (`source: nix` or script without inventing unofficial curl).
- **R4** `Source::Apt` with `package`; validate app has `sudo: true`; apt-get install/remove -y.
- **R5** SPEC §4.3 + docs/apps + stackr-new-app preference order; CHANGELOG; tests.

## Impact on SPEC.md

- §4.3 new rows flatpak + apt
- §10.6 / core apps: flatpak
- §12 containers note: flatpak user installs can persist under `$HOME`

## Open questions

_(none — research answered; owner said go)_
