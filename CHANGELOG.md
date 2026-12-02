# Changelog

All notable changes to stackr. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Unreleased lists each commit since the last
tag, newest first, then the behavior those commits leave in place. A tagged version
links to that tag's commit history.

A merge to `main` creates the next tag from the commits. Signing is in
[docs/release.md](docs/release.md).

## [Unreleased]

### Added

- Bundled skills **`stackr-create-issue`** (agent-escalated GitHub bugs with consent +
  code-level proposed fix) and **`stackr-migrate-apps`** (repair `$STACKR_DIR` after
  upgrade via `core sync`). Documented in `docs/skills.md`, SPEC §11.2, agents guide,
  CONTRIBUTING.
- Typed sources `flatpak` (`--user` + `~/.local/bin` shim) and `apt` (`sudo: true` system
  packages only). Core app `flatpak` (CLI via nix).
- Bundled skill `stackr-troubleshoot`: `doctor --json` + `$STACKR_DIR/logs` diagnosis loop.
- Optional `checksum` on typed `appimage` / `deb` (`sha256:` / `sha512:` / bare hex); honors
  `require_checksum`.
- Service `health:` URL — start waits for 2xx; `status` can report `unhealthy`.
- Webui release pack: `STACKR_WEBUI_REQUIRE_COMPILE=1` in release CI so Bun `--compile` must
  succeed (local packs still allow Nitro fallback).
- Web UI sudo: password dialog + `STACKR_SUDO_PASSWORD_STDIN` handshake (same as gui); password
  not stored/logged; MCP stays read-only (no sudo password channel).
- Core app `brew`: Homebrew via official install/uninstall scripts (`NONINTERACTIVE=1`);
  Linux without root uses `--path` under `$HOME` + `HOMEBREW_NO_SUDO=1`; `env:` loads
  `brew shellenv` from default and home prefixes.
- Fish shells: `$STACKR_DIR/env.fish` imports exports from `env.sh` via bash; guarded line in `~/.config/fish/config.fish`.
- `stackr doctor`: warn when an enabled app’s command is shadowed by an earlier PATH entry while a stackr-managed copy sits later.
- Typed sources `appimage` and `deb` (SPEC §4.3): download cache + `~/.local/bin` links; deb uses `dpkg-deb -x` only (no sudo). Core app `orca` uses `source: appimage` (sha512 still in explicit install).
- `stackr-mcp` tools: `doctor`, `check`, `status` (plus existing `list_apps` / `info_app`).
- `stackr download <url>`: cache a URL next to the app markdown (`$STACKR_APP_DIR/<basename>`), skip when present, `--force` to refresh. Install recipes get `STACKR_BIN` so they can call it without taking the lock.
- Structured `exposes`: PATH kinds (`cli`/`gui` or bare name) plus service-kind links (`webui`/`api`/`openapi`/`mcp` → `services:`). Core apps with services declare both sides.
- `stackr adopt <id>… [--reinstall]`: claim a PATH install into `state.json` when provenance matches the recipe (or unknown), or remove+reinstall with stackr; doctor offers adopt/reinstall for external installs.

### Changed

- GitHub release CLI archives renamed `stackr-cli-<target>.tar.gz` → `stackr-<target>.tar.gz`
  (`src/stackr/dist.toml` overrides dist package name). crates.io package stays `stackr-cli`;
  binary stays `stackr`. `install.sh`, npm installer, and self-update updated.
- **Remove Devbox:** `source: nix` (`nix profile install nixpkgs#…`) replaces `source: devbox`; core app `devbox` deleted; implicit depend is `nix` only; docs/SPEC/E2E/skills updated. Existing Devbox profiles are not auto-migrated — reinstall / adopt.
- Core apps: PATH `exposes` use structured `{ kind: cli|gui, name }` (service links unchanged). `cargo` catalogs toolchain CLIs; installed probe requires PATH **and** successful `version` when a version probe exists (rejects rustup proxy-only).
- Docs/SPEC/apps/desktop/webui + agent UI specs prefer structured `exposes`
  (`{ kind: cli|gui, name }`) and show service `health:`; bare-string shorthand still
  documented. Gui dashboard footer (and specs) explain “needs attention” in plain
  language. Docs site `content.mjs` formats structured `exposes` on core-app pages
  (no `[object Object]` in Commands).
- Docs/SPEC: `exposes` documented as the typed **catalog** (PATH + service-kind links); glossary in SPEC §1.1; human docs + skills aligned.
- Docs: `check` field (shorthand **or** shell) documented in `docs/apps.md` / CLI / skills — distinct from installed `version` probe.
- Core app `cursor`: official desktop + agent CLI install (AppImage/`.deb` via download cache; not nixpkgs `cursor-cli`); structured `gui`/`cli` exposes.
- `services:` is the only place a long-running process is defined; service-kind exposes are link-only. Orphan `services:` get a synthesized expose with a validate warning (migration shim).
- Bare YAML-boolish/`number` `exposes` entries are parse errors (quote names like `"n"`).

### Commits

- [`d006b654`](https://github.com/jasenmichael/stackr/commit/d006b654) docs(release): refresh Unreleased commits and roadmap for v0.5.0 cut
- [`1121b7f7`](https://github.com/jasenmichael/stackr/commit/1121b7f7) docs(agents): standardize release cut PR title/body for development agents
- [`a118f411`](https://github.com/jasenmichael/stackr/commit/a118f411) docs(release): drop PR title convention from release guide
- [`a5f24f05`](https://github.com/jasenmichael/stackr/commit/a5f24f05) docs(release): standardize development→main PR title as release vX.Y.Z
- [`a9228c77`](https://github.com/jasenmichael/stackr/commit/a9228c77) fix(release): name CLI GitHub archives stackr-<target>, not stackr-cli-*
- [`00f6bf49`](https://github.com/jasenmichael/stackr/commit/00f6bf49) feat(skills): add create-issue and migrate-apps for agents using stackr
- [`3cf3b52a`](https://github.com/jasenmichael/stackr/commit/3cf3b52a) docs: structured exposes everywhere; plain attention copy; site Commands fix
- [`e3da600b`](https://github.com/jasenmichael/stackr/commit/e3da600b) chore(workspace): skills hygiene — continue, assets allow, changelog 0.4.x
- [`feb1ff25`](https://github.com/jasenmichael/stackr/commit/feb1ff25) ci: run long CI only for non-draft PRs into main
- [`0fd855c6`](https://github.com/jasenmichael/stackr/commit/0fd855c6) feat: typed flatpak and apt sources; core app flatpak
- [`c705a389`](https://github.com/jasenmichael/stackr/commit/c705a389) feat: roadmap later batch — troubleshoot, checksum, health, webui live log
- [`2e8d047d`](https://github.com/jasenmichael/stackr/commit/2e8d047d) feat: brew, typed sources, fish/doctor/mcp, secure webui sudo
- [`a4aef652`](https://github.com/jasenmichael/stackr/commit/a4aef652) refactor: replace Devbox with source:nix (nix profile)
- [`95c73d75`](https://github.com/jasenmichael/stackr/commit/95c73d75) feat(apps): structured exposes catalog; PATH+version installed probe
- [`f550ad20`](https://github.com/jasenmichael/stackr/commit/f550ad20) feat: adopt PATH installs with provenance checks
- [`b1152335`](https://github.com/jasenmichael/stackr/commit/b1152335) feat(apps): link exposes to services; download-aware docs
- [`d8d6d027`](https://github.com/jasenmichael/stackr/commit/d8d6d027) feat: add stackr download cache; modernize cursor core app
- [`1a8bec1a`](https://github.com/jasenmichael/stackr/commit/1a8bec1a) fix(webui): bind localhost and print a usable URL

## [0.4.2] - 2026-12-02

Patch on the 0.4 line (signing / release packaging). Details:
[v0.4.2](https://github.com/jasenmichael/stackr/releases/tag/v0.4.2).

## [0.4.1] - 2026-12-02

Patch on the 0.4 line. Details:
[v0.4.1](https://github.com/jasenmichael/stackr/releases/tag/v0.4.1).

## [0.4.0] - 2026-12-01

gui ≡ webui, Services UI, brand theme, packages on the same tag. Behavior since v0.3.0
is listed under [Unreleased] until the next main cut seals it. Details:
[v0.4.0](https://github.com/jasenmichael/stackr/releases/tag/v0.4.0).

## [0.3.0] - 2026-12-01

Tag [`v0.3.0`](https://github.com/jasenmichael/stackr/releases/tag/v0.3.0). Compare
[`v0.2.0...v0.3.0`](https://github.com/jasenmichael/stackr/compare/v0.2.0...v0.3.0).

### Added

- **Packages on the same tag.** `stackr-gui`, `stackr-mcp`, `stackr-mcp-server`,
  `stackr-services`, `stackr-webui` archives beside the CLI; prod `stackr gui|webui|mcp|…`
  install like the CLI.
- **GUI ↔ web UI contract.** [.agents/docs/spec-ui.md](.agents/docs/spec-ui.md): shared
  pages (Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings).
- **Services UI.** Core `mcp-server` + host + app services; Start/Stop; service.yml /
  user-config edit paths.
- **Web UI shell.** Dark Nuxt shell; `POST /api/run` allowlist; stackr.yml + mcp-server.yml
  save APIs.
- **App services + user config.** Recipe `services:`; `$STACKR_DIR/config/apps/<id>.yml`.
- **`skills install`.** Default both `~/.claude/skills` and `~/.agents/skills`.

### Changed

- **License.** GNU GPL v3 (`GPL-3.0-only`).
- **Layout.** Packages under `src/<name>/`; Docker under `docker/`; build outputs under
  `build/`.
- **Release signing.** Rust `sign_release` example (no apt `minisign`).
- **Prod vs dev.** Checkout never installs package bins onto `PATH`.

### Fixed

- Portable process alive check (macOS); gui link deps on Ubuntu; stdin pipe detection;
  CI re-enable.

## [0.0.1] - 2026-11-29

Tagged [`71bfb0b`](https://github.com/jasenmichael/stackr/commit/71bfb0b).
History from the first changelog commit:
[`7cfa42f`..`71bfb0b`](https://github.com/jasenmichael/stackr/compare/7cfa42f...71bfb0b).
Full tag history: [commits on `v0.0.1`](https://github.com/jasenmichael/stackr/commits/v0.0.1).

### Added

- **The CLI installs `stackr-gui`.** On Linux, a `stackr` command installs `stackr-gui`
  when it is missing, then continues. `stackr gui` opens the window and retries after a
  failed install.
- **`stackr gui`.** Launches `stackr-gui`. When that binary is not installed, it runs
  `scripts/install-gui.sh` from the checkout the binary is in, or clones tag `v` plus this
  stackr version and runs that script, then opens the window. `--dry-run` prints the path
  or the install it would run.
- **Signed releases.** Each release has a `SHA256SUMS` signed with minisign.
  `stackr update stackr` verifies the signature with a key built into the binary and refuses
  to update on a missing or bad signature, a different key or a checksum mismatch.
- **CLI core.** Declarative app files, core sync, plans, PATH probe, doctor, setup, stacks,
  self-update foundations.

[Unreleased]: https://github.com/jasenmichael/stackr/compare/v0.4.2...development
[0.4.2]: https://github.com/jasenmichael/stackr/releases/tag/v0.4.2
[0.4.1]: https://github.com/jasenmichael/stackr/releases/tag/v0.4.1
[0.4.0]: https://github.com/jasenmichael/stackr/releases/tag/v0.4.0
[0.3.0]: https://github.com/jasenmichael/stackr/releases/tag/v0.3.0
[0.0.1]: https://github.com/jasenmichael/stackr/tree/71bfb0b
