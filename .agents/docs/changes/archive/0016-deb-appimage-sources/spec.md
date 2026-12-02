# Spec: Typed deb + appimage sources

- Change: `0016-deb-appimage-sources` · Issue: #16 · Type: feat
- Status: Approved
- Branch: `development`

## Problem

SPEC §4.3 lists `deb` / `appimage` as planned. Real apps (`orca`, `cursor`) hand-roll `script` + `stackr download`. No typed defaults, schema, or provenance.

## Goals

1. First-class `source.type: appimage` and `source.type: deb`.
2. User-level only: download cache beside the app md, place `bin` on `~/.local/bin`. No `sudo`, no `dpkg -i`, no apt repos.
3. Migrate at least one core app (`orca`) to `appimage` as proof.
4. Provenance treats both like `github-release` (`~/.local/bin`).

## Non-goals

- Snap.
- System `apt install` / `dpkg -i` (postinst scripts).
- Auto-migrating `cursor` (multi-artifact script stays).

## Requirements

- **R1** Schema:
  - `appimage`: `url` (`AssetSpec`-like string or per-platform map), `bin` (plain name).
  - `deb`: `url` (same), `bin` (plain name or list). Extract with `dpkg-deb -x` into `$STACKR_APP_DIR/root`; find + place bins into `~/.local/bin`.
- **R2** Defaults: install/update/uninstall via built-in cmds (download cache; update forces refresh when needed); version `{bin} --version`; no default `check` (caller sets `github:…` etc.).
- **R3** Record placed files in `state.json` like github-release; uninstall removes them (+ deb extract tree).
- **R4** Validate rejects unsafe bin names (same rules as github-release).
- **R5** Tests: parse + resolve defaults + fake install/uninstall with local files (no network).
- **R6** Migrate `orca` to `source: appimage` (keep sha verify in `pre_install`/`install` override if needed — or keep checksum in script wrapper). Prefer typed source + explicit `check: github:stablyai/orca`; checksum may stay as custom install override if built-in has no checksum yet.
- **R7** SPEC §4.3 table filled; docs/apps.md + skills; ROADMAP; CHANGELOG.

## Impact on SPEC.md

- §4.3: replace “planned, not v1” with real keys/defaults.
- §10.6 / skills: prefer appimage/deb over script when they fit.
- §12: deb extract is user-level under `$STACKR_DIR` / app dir — still not apt packages.

## Assumptions

1. AppImage: cache file in app dir, `chmod +x`, symlink `~/.local/bin/<bin>` → cache (like cursor desktop).
2. Deb: extract only (`dpkg-deb -x`), no postinst — simple binary debs only.
3. No checksum built-in in v1 of these sources (optional follow-up); orca may keep a thin custom install if sha512 must stay, or we add optional `sha512` later.

## Open questions

None blocking — ship without checksum field; orca migration keeps verification via explicit install override if required.
