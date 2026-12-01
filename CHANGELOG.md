# Changelog

All notable changes to stackr. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Unreleased lists each commit since the last
tag, newest first, then the behavior those commits leave in place. A tagged version
links to that tag's commit history.

A merge to `main` creates the next tag from the commits. Signing is in
[docs/release.md](docs/release.md).

## [Unreleased]

Next publish from these commits is **0.4.0** (`stackr release`). Branch `VERSION` stays
`0.3.0` until the version workflow writes it on merge.

### Commits

- [`513e1ce1`](https://github.com/jasenmichael/stackr/commit/513e1ce1) ci: auto-rerun macOS PR job cancelled for runner capacity
- [`aa689f2`](https://github.com/jasenmichael/stackr/commit/aa689f2) docs: fix Unreleased links for local E2E staging commits
- [`69760a5`](https://github.com/jasenmichael/stackr/commit/69760a5) docs: list local-only E2E CI change in Unreleased
- [`6598bc5`](https://github.com/jasenmichael/stackr/commit/6598bc5) ci: drop Docker E2E from Actions; stage local quick then full
- [`6b402f1`](https://github.com/jasenmichael/stackr/commit/6b402f1) docs: list port and macOS CI commits in Unreleased
- [`dca4fb4`](https://github.com/jasenmichael/stackr/commit/dca4fb4) ci: restore macOS cargo test on one host arch
- [`cf98a69`](https://github.com/jasenmichael/stackr/commit/cf98a69) fix(web): default webui/website off port 3000; clarify mise is contributor-only
- [`ba4bf8a`](https://github.com/jasenmichael/stackr/commit/ba4bf8a) docs: repair Unreleased commit links after rename
- [`fa31c0d`](https://github.com/jasenmichael/stackr/commit/fa31c0d) docs: list stackr-webui/website rename in Unreleased
- [`7739451`](https://github.com/jasenmichael/stackr/commit/7739451) chore: rename webui/website dirs to stackr-webui/stackr-website
- [`ddb5947`](https://github.com/jasenmichael/stackr/commit/ddb5947) fix: release --write for src/ workspace path; pin CARGO_TARGET_DIR
- [`fc73cd1`](https://github.com/jasenmichael/stackr/commit/fc73cd1) docs: fix Unreleased layout commit links
- [`43015c5`](https://github.com/jasenmichael/stackr/commit/43015c5) docs: list layout move commit in Unreleased
- [`f2ca0bf`](https://github.com/jasenmichael/stackr/commit/f2ca0bf) chore: move Cargo workspace to src/; dockerignore under docker/; Linux-only PR CI
- [`c10f42e`](https://github.com/jasenmichael/stackr/commit/c10f42e) docs: list Settings-only seal commit; mark 0009 CI green
- [`6ec8346`](https://github.com/jasenmichael/stackr/commit/6ec8346) docs: seal MCP Settings-only for v0.4.0 release
- [`45d5938`](https://github.com/jasenmichael/stackr/commit/45d5938) style(gui): rustfmt after guidelines copy edits
- [`2743fed`](https://github.com/jasenmichael/stackr/commit/2743fed) fix(ui): align webui and gui with Web Interface Guidelines
- [`2191bc6`](https://github.com/jasenmichael/stackr/commit/2191bc6) fix(ui): drop host stub wording for service vocabulary
- [`d217f66`](https://github.com/jasenmichael/stackr/commit/d217f66) fix(ui): draft-then-save Add service with delete
- [`65645fe`](https://github.com/jasenmichael/stackr/commit/65645fe) docs: point 0009 status at current merge-ready HEAD
- [`a72862a`](https://github.com/jasenmichael/stackr/commit/a72862a) docs: mark 0009 merge-ready on green CI
- [`ad6103b`](https://github.com/jasenmichael/stackr/commit/ad6103b) docs: list e31edae in Unreleased commits
- [`e31edae`](https://github.com/jasenmichael/stackr/commit/e31edae) docs: finish v0.4.0 agent specs and inventory copy for forms
- [`cfa3757`](https://github.com/jasenmichael/stackr/commit/cfa3757) docs: sync v0.4.0 guides and PR facts for structured editors
- [`3307d4e`](https://github.com/jasenmichael/stackr/commit/3307d4e) feat(ui): structured host service editor in gui and webui
- [`26a90fc`](https://github.com/jasenmichael/stackr/commit/26a90fc) feat(ui): structured user config editor in gui and webui
- [`b2ce854`](https://github.com/jasenmichael/stackr/commit/b2ce854) docs: refresh v0.4.0 changelog and 0009 status for merge gate
- [`dd99240`](https://github.com/jasenmichael/stackr/commit/dd99240) test(lock): retry re-acquire after drop for macOS CI flake
- [`ab734dc`](https://github.com/jasenmichael/stackr/commit/ab734dc) fix(webui): pin sidebar foot; scroll only main content
- [`d5bafb8`](https://github.com/jasenmichael/stackr/commit/d5bafb8) fix(gui): stack Services toolbar so blurb does not stretch a dead gap
- [`fb8c6c0`](https://github.com/jasenmichael/stackr/commit/fb8c6c0) fix(webui): match Doctor layout to GUI; close nav badge gap
- [`e3e150c`](https://github.com/jasenmichael/stackr/commit/e3e150c) fix(services): always pass --dir to package bins; align webui Services
- [`fd13c79`](https://github.com/jasenmichael/stackr/commit/fd13c79) fix(webui): open Apps from stack chips via ?q=
- [`07f23b9`](https://github.com/jasenmichael/stackr/commit/07f23b9) fix(webui): match Stacks page layout to desktop GUI
- [`1f5974d`](https://github.com/jasenmichael/stackr/commit/1f5974d) fix(webui): match Setup page layout to desktop GUI
- [`1950c9c`](https://github.com/jasenmichael/stackr/commit/1950c9c) fix(gui): ship clean brand mark without pale sidebar rim
- [`ff0c171`](https://github.com/jasenmichael/stackr/commit/ff0c171) docs: bump icon cache note to v=10
- [`380213c`](https://github.com/jasenmichael/stackr/commit/380213c) fix(brand): kill icon edge halo; transparent corners
- [`9724c8b`](https://github.com/jasenmichael/stackr/commit/9724c8b) fix(brand): solid stack slabs from user icon
- [`888a371`](https://github.com/jasenmichael/stackr/commit/888a371) fix(gui): use as_chunks in brand mark test
- [`9984c0f`](https://github.com/jasenmichael/stackr/commit/9984c0f) docs: list brand test fix in changelog
- [`d8af00d`](https://github.com/jasenmichael/stackr/commit/d8af00d) fix(gui): accept 3-tone brand in mark pixel test
- [`47b9e20`](https://github.com/jasenmichael/stackr/commit/47b9e20) docs: list turquoise brand commit in changelog
- [`22e5c39`](https://github.com/jasenmichael/stackr/commit/22e5c39) feat(ui): turquoise alerts, 3-tone brand, app services
- [`00189c3`](https://github.com/jasenmichael/stackr/commit/00189c3) docs: list brand commit in changelog
- [`e169841`](https://github.com/jasenmichael/stackr/commit/e169841) feat(ui): ginger/pink brand + light mode
- [`6b8de31`](https://github.com/jasenmichael/stackr/commit/6b8de31) docs: include 930f05b in Unreleased commits
- [`930f05b`](https://github.com/jasenmichael/stackr/commit/930f05b) docs: list the docs cut commit in the changelog
- [`290bae6`](https://github.com/jasenmichael/stackr/commit/290bae6) docs: cut CHANGELOG/ROADMAP for release v0.4.0
- [`ae4c727`](https://github.com/jasenmichael/stackr/commit/ae4c727) fix(ci): sync Cargo.lock workspace versions after main merge
- [`75cfcc3`](https://github.com/jasenmichael/stackr/commit/75cfcc3) merge main: sync release v0.3.0 into development
- [`0e42a91`](https://github.com/jasenmichael/stackr/commit/0e42a91) feat(ui): save stackr.yml and mcp config in both UIs
- [`3b8091b`](https://github.com/jasenmichael/stackr/commit/3b8091b) fix(ui): align gui≡webui Apps, brand mark, and sidebar chrome

### Added

- **App `services:` for webuis.** Optional service `label`; `pi-pocket` declares webui on
  `:8787` (`pi-pocket/default`). Existing opencode/openclaw/omniroute/paperclip/ollama
  services get labels. `exposes` stays PATH CLI/desktop names; `stackr info` + both UIs
  show services with type/port.
- **Settings edit/save (both UIs).** Desktop and web Settings edit/save `stackr.yml` and
  `mcp-server.yml`. Gui: form fields + Save + Open in editor; web: textarea/form Save.
  MCP Start/Stop + URL on **Settings only** (Services page hides `mcp-server`; CLI still
  lists it). Path inventory clarifies reserved `webui.yml` and CLI-owned `env.sh`. CLI
  never auto-writes `stackr.yml`; UI Save is intentional.
- **Light mode (dark default).** Gui Settings Appearance toggle; webui sidebar Light/Dark;
  docs site color-mode toggle. Surfaces stay zinc; accent is brand ginger.

### Changed

- **Repo layout.** Cargo workspace + lock + `.cargo` live under `src/` (git root is not a
  Cargo project). `docker/.dockerignore` + `--ignorefile` replace root `.dockerignore`.
  PR CI `cargo test` runs on one Linux + one macOS host; release still builds every
  cargo-dist arch (both musl + both apple-darwin). Docker core-apps / stack-example E2E
  is local-only (not Actions). Stage quick then `E2E_FULL=1`; `.data` reused;
  `E2E_FULL` no longer auto-`--fresh` or auto-uninstall.
- **Package dirs match Cargo names.** `src/webui` → `src/stackr-webui`, `src/website` →
  `src/stackr-website`; Nitro outputs under `build/stackr-webui` / `build/stackr-website`.
  Pages, pack, CLI checkout detection, workspace.json, and docs retargeted.
- **Web package ports leave 3000 free.** `stackr-webui` defaults to **7437** (dev + prod);
  local docs site **7438**. Override with `PORT` / `NITRO_PORT`. Pack launcher and CLI
  launch set the same defaults. `mise.toml` documented as contributor-only (users never
  need mise to run stackr).
- **Brand: pink / turquoise / ginger.** App mark stack top→bottom `#F3C6B6` / `#2EC4B6` /
  `#D9621C`. UI alerts (Updates, Doctor, warn pills) use turquoise instead of amber/yellow.
  Website warning token + gui.svg match. Favicons / tray / `RenderImage` (`?v=11` on webui).

### Fixed

- **Local install / E2E.** `install.sh` warns and continues when a local/file mirror has no
  `stackr-gui` archive (CLI-only). npm installs use `--include=optional --foreground-scripts`
  so packages like Claude Code get their native binary. Core-apps E2E runs `stackr core sync
  --yes` and reinstalls Claude Code if a stub lands.
- **User config editor (gui ≡ webui).** Apps Config uses structured fields: working directory, env key/value rows, per-recipe service port/url/cwd overrides (no `KEY=value` / `id=… port=…` line protocol). Gui also keeps Open in editor.
- **Standalone service editor (gui ≡ webui).** Services Config uses structured fields (name, start, cwd, port, hooks). Vocabulary is **service** / **standalone service** / **Add service** (not “host stub”). MCP → Settings only; app services → User config.
- **Add service is draft-then-save.** Empty form first; disk write only on Save; Cancel discards; Delete removes `services/<id>/`.
- **Brand mark.** Solid pink / turquoise / ginger slabs (not striped); transparent outside rounded navy card (`?v=11`). Gui no longer double-rounds the mark (pale rim).
- **gui ≡ webui page chrome.** Setup / Stacks / Services / Doctor match desktop: header actions, row layout, badges/chips, Doctor `--yes` argv, sticky sidebar foot (main scrolls only).
- **`stackr services` without `--dir`.** Package launch always passes the resolved `$STACKR_DIR` so gui Services list works when launched without an explicit dir.
- **Apps page parity (gui ≡ webui).** Same header blurb, search/Refresh, status chips,
  Refresh versions / Update all, Category / Sort / Stack, always-visible card actions,
  expand extras (Validate / Enable+install / Diff / Reset / pin / user config).
- **Brand mark crop + recolor.** Cropped past JPEG neon rim, then recolored pink /
  turquoise / ginger on navy. Gui paints via sync `RenderImage`.
- **Sidebar hit targets + icon rail.** Panel-layout toggle; mid-width no longer wraps labels
  vertically; icons centered on the ≤148px rail; thin resizer; drag snaps ≤148 → 56 or
  148–180 → default open width.
- **CI lockfile on PR merge.** After syncing `main` (v0.3.0), `Cargo.lock` workspace package
  versions match so `cargo test --locked` / MSRV check pass on the PR merge commit.

### Docs

- SPEC / decisions / spec-ui / spec-gui / desktop / webui / apps / services / agents /
  development / ROADMAP / CHANGELOG / icon README match pink/turquoise/ginger brand, light
  mode, Settings-only MCP, Apps chrome, structured user-config + standalone service forms,
  draft-then-save Add service, and app services.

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

[Unreleased]: https://github.com/jasenmichael/stackr/compare/v0.3.0...development
[0.3.0]: https://github.com/jasenmichael/stackr/releases/tag/v0.3.0
[0.0.1]: https://github.com/jasenmichael/stackr/tree/71bfb0b
