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
- Docs: release PR standard — title `release vX.Y.Z`, draft until ready, body with E2E
  checkboxes + changelog ([docs/release.md](docs/release.md)).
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

- docs: final v0.4.0 status + Unreleased tip completeness (tip; SHA on PR commit list / `git log -1`)
- [`71434e5e`](https://github.com/jasenmichael/stackr/commit/71434e5e) docs: final v0.4.0 Unreleased and release-doc sync
- [`e0de1663`](https://github.com/jasenmichael/stackr/commit/e0de1663) docs: list fe1ca441 in Unreleased commits
- [`fe1ca441`](https://github.com/jasenmichael/stackr/commit/fe1ca441) docs: correct Unreleased top commit SHA before merge
- [`56bf5cb0`](https://github.com/jasenmichael/stackr/commit/56bf5cb0) docs: repair Unreleased commit link markup
- [`27ad6a6f`](https://github.com/jasenmichael/stackr/commit/27ad6a6f) docs: sync Unreleased commits and release status for v0.4.0
- [`aca4d0c3`](https://github.com/jasenmichael/stackr/commit/aca4d0c3) docs: fix Unreleased link for macOS capacity-retry commit
- [`513e1ce1`](https://github.com/jasenmichael/stackr/commit/513e1ce1) ci: auto-rerun macOS PR job cancelled for runner capacity
- [`24422eb3`](https://github.com/jasenmichael/stackr/commit/24422eb3) fix(e2e): CLI-only local install, npm optional deps, core sync in harness
- [`33e4484f`](https://github.com/jasenmichael/stackr/commit/33e4484f) ci: retrigger PR checks after cancelling queued runs
- [`e234ee56`](https://github.com/jasenmichael/stackr/commit/e234ee56) docs: clean broken Unreleased E2E commit links
- [`aa689f25`](https://github.com/jasenmichael/stackr/commit/aa689f25) docs: fix Unreleased links for local E2E staging commits
- [`69760a54`](https://github.com/jasenmichael/stackr/commit/69760a54) docs: list local-only E2E CI change in Unreleased
- [`6598bc57`](https://github.com/jasenmichael/stackr/commit/6598bc57) ci: drop Docker E2E from Actions; stage local quick then full
- [`9eb91f76`](https://github.com/jasenmichael/stackr/commit/9eb91f76) docs: gate first release on local E2E_FULL checklist
- [`6b402f1b`](https://github.com/jasenmichael/stackr/commit/6b402f1b) docs: list port and macOS CI commits in Unreleased
- [`dca4fb4d`](https://github.com/jasenmichael/stackr/commit/dca4fb4d) ci: restore macOS cargo test on one host arch
- [`cf98a69a`](https://github.com/jasenmichael/stackr/commit/cf98a69a) fix(web): default webui/website off port 3000; clarify mise is contributor-only
- [`e14726a2`](https://github.com/jasenmichael/stackr/commit/e14726a2) docs: include rename repair commit; refresh 0009 status
- [`ba4bf8a0`](https://github.com/jasenmichael/stackr/commit/ba4bf8a0) docs: repair Unreleased commit links after rename
- [`fa31c0da`](https://github.com/jasenmichael/stackr/commit/fa31c0da) docs: list stackr-webui/website rename in Unreleased
- [`7739451a`](https://github.com/jasenmichael/stackr/commit/7739451a) chore: rename webui/website dirs to stackr-webui/stackr-website
- [`ddb59470`](https://github.com/jasenmichael/stackr/commit/ddb59470) fix: release --write for src/ workspace path; pin CARGO_TARGET_DIR
- [`fc73cd15`](https://github.com/jasenmichael/stackr/commit/fc73cd15) docs: fix Unreleased layout commit links
- [`43015c55`](https://github.com/jasenmichael/stackr/commit/43015c55) docs: list layout move commit in Unreleased
- [`f2ca0bf6`](https://github.com/jasenmichael/stackr/commit/f2ca0bf6) chore: move Cargo workspace to src/; dockerignore under docker/
- [`c10f42e6`](https://github.com/jasenmichael/stackr/commit/c10f42e6) docs: list Settings-only seal commit; mark 0009 CI green
- [`6ec83467`](https://github.com/jasenmichael/stackr/commit/6ec83467) docs: seal MCP Settings-only for v0.4.0 release
- [`45d5938d`](https://github.com/jasenmichael/stackr/commit/45d5938d) style(gui): rustfmt after guidelines copy edits
- [`2743fed5`](https://github.com/jasenmichael/stackr/commit/2743fed5) fix(ui): align webui and gui with Web Interface Guidelines
- [`2191bc64`](https://github.com/jasenmichael/stackr/commit/2191bc64) fix(ui): drop host stub wording for service vocabulary
- [`d217f669`](https://github.com/jasenmichael/stackr/commit/d217f669) fix(ui): draft-then-save Add service with delete
- [`65645fef`](https://github.com/jasenmichael/stackr/commit/65645fef) docs: point 0009 status at current merge-ready HEAD
- [`a72862ab`](https://github.com/jasenmichael/stackr/commit/a72862ab) docs: mark 0009 merge-ready on green CI
- [`ad6103bc`](https://github.com/jasenmichael/stackr/commit/ad6103bc) docs: list e31edae in Unreleased commits
- [`e31edaed`](https://github.com/jasenmichael/stackr/commit/e31edaed) docs: finish v0.4.0 agent specs and inventory copy for forms
- [`cfa37570`](https://github.com/jasenmichael/stackr/commit/cfa37570) docs: sync v0.4.0 guides and PR facts for structured editors
- [`3307d4e8`](https://github.com/jasenmichael/stackr/commit/3307d4e8) feat(ui): structured host service editor in gui and webui
- [`26a90fcd`](https://github.com/jasenmichael/stackr/commit/26a90fcd) feat(ui): structured user config editor in gui and webui
- [`b2ce854c`](https://github.com/jasenmichael/stackr/commit/b2ce854c) docs: refresh v0.4.0 changelog and 0009 status for merge gate
- [`dd992401`](https://github.com/jasenmichael/stackr/commit/dd992401) test(lock): retry re-acquire after drop for macOS CI flake
- [`ab734dcd`](https://github.com/jasenmichael/stackr/commit/ab734dcd) fix(webui): pin sidebar foot; scroll only main content
- [`d5bafb8d`](https://github.com/jasenmichael/stackr/commit/d5bafb8d) fix(gui): stack Services toolbar so blurb does not stretch a dead gap
- [`fb8c6c02`](https://github.com/jasenmichael/stackr/commit/fb8c6c02) fix(webui): match Doctor layout to GUI; close nav badge gap
- [`e3e150c5`](https://github.com/jasenmichael/stackr/commit/e3e150c5) fix(services): always pass --dir to package bins; align webui Services
- [`fd13c79c`](https://github.com/jasenmichael/stackr/commit/fd13c79c) fix(webui): open Apps from stack chips via ?q=
- [`07f23b9e`](https://github.com/jasenmichael/stackr/commit/07f23b9e) fix(webui): match Stacks page layout to desktop GUI
- [`1f5974dd`](https://github.com/jasenmichael/stackr/commit/1f5974dd) fix(webui): match Setup page layout to desktop GUI
- [`1950c9cc`](https://github.com/jasenmichael/stackr/commit/1950c9cc) fix(gui): ship clean brand mark without pale sidebar rim
- [`ff0c1719`](https://github.com/jasenmichael/stackr/commit/ff0c1719) docs: bump icon cache note to v=10
- [`380213c8`](https://github.com/jasenmichael/stackr/commit/380213c8) fix(brand): kill icon edge halo; transparent corners
- [`8005976f`](https://github.com/jasenmichael/stackr/commit/8005976f) docs: note solid brand mark fix in changelog
- [`9724c8bb`](https://github.com/jasenmichael/stackr/commit/9724c8bb) fix(brand): solid stack slabs from user icon
- [`0acb050d`](https://github.com/jasenmichael/stackr/commit/0acb050d) docs: mark 0009 release-ready on PR #11
- [`725b9fa9`](https://github.com/jasenmichael/stackr/commit/725b9fa9) docs: list as_chunks fix in changelog
- [`888a3712`](https://github.com/jasenmichael/stackr/commit/888a3712) fix(gui): use as_chunks in brand mark test
- [`229087ea`](https://github.com/jasenmichael/stackr/commit/229087ea) docs: fix Unreleased commit link formatting
- [`9984c0f9`](https://github.com/jasenmichael/stackr/commit/9984c0f9) docs: list brand test fix in changelog
- [`d8af00dd`](https://github.com/jasenmichael/stackr/commit/d8af00dd) fix(gui): accept 3-tone brand in mark pixel test
- [`47b9e202`](https://github.com/jasenmichael/stackr/commit/47b9e202) docs: list turquoise brand commit in changelog
- [`22e5c397`](https://github.com/jasenmichael/stackr/commit/22e5c397) feat(ui): turquoise alerts, 3-tone brand, app services
- [`00189c3d`](https://github.com/jasenmichael/stackr/commit/00189c3d) docs: list brand commit in changelog
- [`e169841b`](https://github.com/jasenmichael/stackr/commit/e169841b) feat(ui): ginger/pink brand + light mode
- [`6b8de316`](https://github.com/jasenmichael/stackr/commit/6b8de316) docs: include 930f05b in Unreleased commits
- [`930f05b1`](https://github.com/jasenmichael/stackr/commit/930f05b1) docs: list the docs cut commit in the changelog
- [`290bae6b`](https://github.com/jasenmichael/stackr/commit/290bae6b) docs: cut CHANGELOG/ROADMAP for release v0.4.0
- [`ae4c7272`](https://github.com/jasenmichael/stackr/commit/ae4c7272) fix(ci): sync Cargo.lock workspace versions after main merge
- [`75cfcc30`](https://github.com/jasenmichael/stackr/commit/75cfcc30) merge main: sync release v0.3.0 into development
- [`0e42a915`](https://github.com/jasenmichael/stackr/commit/0e42a915) feat(ui): save stackr.yml and mcp config in both UIs
- [`3b8091b5`](https://github.com/jasenmichael/stackr/commit/3b8091b5) fix(ui): align gui≡webui Apps, brand mark, and sidebar chrome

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
  cargo-dist arch (both musl + both apple-darwin) on its own runners. Docker core-apps /
  stack-example E2E is local-only (not Actions). Stage quick then `E2E_FULL=1`; `.data`
  reused; `E2E_FULL` no longer auto-`--fresh` or auto-uninstall.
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

- **crates.io publish path.** Release `registries` job uses
  `--manifest-path src/Cargo.toml` (workspace is under `src/`).
- **Actions Node 24.** `setup-node@v6`, `deploy-pages@v5`, pin `rust-cache@v2.9.3`;
  macOS capacity retry only requeues when GitHub says the runner was never acquired
  (no retry on intentional cancels).
- **Release lockfile.** `stackr release --write` updates all workspace packages in
  `Cargo.lock` (`stackr-mcp`, `stackr-mcp-server`, `stackr-services` too), so
  `cargo build --locked` on package jobs matches `VERSION`.
- **Local install / E2E.** `install.sh` warns and continues when a local/file mirror has no
  `stackr-gui` archive (CLI-only). npm installs use `--include=optional --foreground-scripts`
  so packages like Claude Code get their native binary. Core-apps E2E runs `stackr core sync
  --yes` and reinstalls Claude Code if a stub lands.
- **macOS PR CI capacity cancel.** When GitHub cancels `test (macos-latest)` before a hosted
  runner is acquired (empty job), `ci-macos-retry.yml` re-queues that job (capped). Release
  apple-darwin builds stay independent of the PR macOS job.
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

- **Release gate docs.** Unreleased commit list matches `main..development` (every commit linked except the tip line, which cannot embed its own git SHA). PR body commit list includes the tip SHA. Local E2E is the human gate; PR CI is Linux+macOS `cargo test` only.
- SPEC / decisions / spec-ui / spec-gui / desktop / webui / apps / services / agents /
  development / ROADMAP / CHANGELOG / icon README match pink/turquoise/ginger brand, light
  mode, Settings-only MCP, Apps chrome, structured user-config + standalone service forms,
  draft-then-save Add service, and app services.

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
