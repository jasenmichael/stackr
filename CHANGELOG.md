# Changelog

All notable changes to stackr. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Unreleased lists the behavior merged since
the last tag; the open release PR lists each commit. A tagged version links to that
tag's release and commit history.

A merge to `main` creates the next tag from the commits. Signing is in
[docs/release.md](docs/release.md).

## [Unreleased]

## [1.0.0] - 2026-12-16

Release [v1.0.0](https://github.com/jasenmichael/stackr/releases/tag/v1.0.0).
Compare [v0.6.2...v1.0.0](https://github.com/jasenmichael/stackr/compare/v0.6.2...v1.0.0).

### Added

- Adopted dnf/pacman/apk owner updates: single-package (`dnf upgrade -y <pkg>`,
  `pacman -S --noconfirm --needed <pkg>`, `apk upgrade <pkg>`), gated on the owner's
  id in `providers.allow_sudo` like apt.
- Desired-state package manager foundation (#41): `stackr.yml` `packages:` list
  with `stackr packages list|add|remove`; `stackr providers prefer` for ordered
  PM preference; `stackr search` across host PMs when present (apt/dnf/pacman/apk)
  and portable PMs always (nix/brew/npm/cargo/flatpak), plus custom recipe hits;
  `stackr install-package` resolves via prefer order and installs without a recipe;
  `stackr apply` installs every desired-state package (headless with `--yes`) and
  bootstraps core nix first when nix is preferred/enabled but missing.
- Web UI Settings: host profile, providers editor, cache status, and `stackr init`. Apps: override badges, adopt/override actions, and optional `how`/`owner` from status JSON. Doctor/Dashboard show the host card. App status JSON includes schema-2 `how`/`owner` when recorded.
- Web UI and desktop GUI Settings: **Packages** card to list/add/remove `stackr.yml` `packages:`, install one package by name (`install-package`), and Apply all (`apply`), each behind a dry-run plan confirm.
- Package search in web UI and desktop Settings → Packages: search host and portable package
  managers plus stackr apps, then Add a hit to `packages:` or Install it with that hit's
  manager. `stackr install-package --provider <id>` (and MCP `install_package` `provider`)
  pins one manager instead of the prefer order.
- Desktop GUI mirrors the same host/providers/cache surfaces and Apps override/adopt actions via CLI JSON.
- MCP stdio/HTTP tool parity with major CLI commands via shared `stackr_core::cliwrap::mcp_tools`
  (`plan`/`install`/`update`/`uninstall`/`enable`/`disable`, host/cache/init/override/adopt,
  stacks, schema/app_validate, and desired-state `packages_list`/`packages_add`/
  `packages_remove`/`providers_prefer`/`search`/`install_package`/`apply`). stdio mutates require `yes: true`; HTTP keeps bearer auth.
- Per-app `provider`, `local`, and `external` overrides in
  `$STACKR_DIR/config/apps/<id>.yml`, managed by `stackr override` and shown by
  app status/list output and `stackr info`. Override files reject shell and unknown fields.
- Linux host profiles cached at `$STACKR_DIR/cache/host.json` (`0600`), `stackr host
  scan`, provider policy in `stackr.yml`, and schema-2 ordered multi-provider app
  sources with host-aware preference resolution. Schema-1 `source:` apps remain
  compatible.
- `install.sh` source mode: set `STACKR_SOURCE=1` to clone and install the CLI
  with Cargo. It supports an HTTPS `STACKR_REPO`, optional `STACKR_BRANCH` and
  commit-pinning `STACKR_REF`, prints the resolved SHA with an unsigned warning,
  and installs only the CLI.

### Changed

- `stackr adopt` now detects apt and Nix profile package ownership, records the
  detected owner even when it differs from the recipe source, and routes adopted
  app checks/updates through that owner. Adopted uninstall releases the claim only;
  apt owner upgrades need `apt` in `providers.allow_sudo`.
- `state.json` now uses schema 2 ownership records with `how` and optional
  provider/package/ref details while retaining `installed_by_stackr` for older readers.
  Schema-1 claims migrate conservatively; unknown newer schemas are never rewritten.
- Internally route existing install sources through a `Provider` trait and registry,
  without changing schema-1 app YAML or resolved commands.
- Human docs, README, and the website homepage now describe desired-state packages
  (`search` / `packages:` / `apply`) as the default path; Markdown recipes remain for
  custom tools.

### Fixed

- Desktop GUI **Save stackr.yml** no longer drops the `packages:` list (the form rewrote the
  file without it).
- `pacman` recipe update no longer runs `pacman -Syu` (full system upgrade). Install and
  update both use `pacman -S --noconfirm --needed <pkg>`.
- Web UI now requires a loopback `Host` (and same-origin `Origin` when sent) on every
  request, including GET `/api/**` and server-rendered pages, not only mutates. The
  bearer token is still required for mutates, WebSocket, and the SSE run stream.
- `stackr adopt` now refuses installs with unknown provenance unless `--reinstall` or
  `--allow-unmanaged` is used.
  Doctor reports stale ownership claims for unknown or foreign installs and can release the
  claim without removing the binary.
- Web UI release binary: public files (icon, `/_nuxt` scripts) are inlined into the
  bundle. `bun --compile` was looking for them at `/$bunfs/public`, returning a short
  JSON 404 with the real file's `Content-Length`, so the logo never loaded and filter
  chips did nothing.
- GitHub release titles now match the tag (e.g. `v0.6.2`) instead of the changelog heading.
- `rename-cli-archives.sh` completeness check also requires each CLI archive's `.sha256`
  sidecar (`install.sh` falls back to that file when minisign is missing).

### Security

- npm postinstall (`src/npm/install.js`) downloads and checks the release `SHA256SUMS`
  before extracting, refuses non-HTTPS / downgrade redirects, and caps redirect hops.
- `Platform::release_target` / `cli_archive_name` refuse unsupported OS/arch instead of
  silently mapping every non-macOS host to linux.

- Downloads now use a SHA-256 content-addressed cache under
  `$STACKR_CACHE_DIR` or the XDG cache directory. Cache reads and writes verify
  content, use atomic mode-`0600` files, enforce HTTPS redirects and a 10 GiB
  default blob cap, and admit only recipe-checksummed artifacts to `shared/`.
- Core Nix and Cursor installers no longer pipe network responses into shells. They use
  pinned release URLs, separately published SHA-256 files, and stackr-pinned checksums.
- Loopback control planes now use per-process 256-bit tokens stored mode `0600` under
  `$STACKR_DIR/run/`: HTTP MCP requires bearer auth, a loopback `Host`, and bounded
  request bodies; every Web UI request (GET, SSR, mutates, WS, SSE) requires a loopback
  `Host` and same-origin `Origin` when sent; mutates, WebSocket, and SSE also require the
  bearer token. Sudo passwords are WebSocket-only.

## [0.6.2] - 2026-12-08

Release [v0.6.2](https://github.com/jasenmichael/stackr/releases/tag/v0.6.2).
Compare [v0.4.2...v0.6.2](https://github.com/jasenmichael/stackr/compare/v0.4.2...v0.6.2).

This is the real publish for the cut that landed via PR #34. After earlier tag deletions, an
auto Version job briefly attempted `v0.5.0` (chore on `main`); that Release run was cancelled
and the remote `v0.5.0` tag was removed. crates.io `0.5.0` / `0.6.0` stay yanked; npm keeps
those versions published but this cut ships as **0.6.2**.

### Fixed

- CLI release assets are short names only (`stackr-<arch>-linux|darwin.tar.gz`):
  `rename-cli-archives.sh` refuses leftover musl / `stackr-cli-*` CLI archives;
  `install.sh`, npm, and `stackr update stackr` share `Platform::cli_archive_name` /
  matching helpers; `check-cli-archive-contract.sh` + npm/Rust tests lock the contract.
  Pre-short-name binaries must reinstall once via `install.sh` / npm / cargo.
- Fixed leftover CLI archive rename globs that also matched package archives such as
  `stackr-mcp-*.tar.gz` (leftover check is CLI names only:
  `stackr-{x86_64,aarch64}-<triple>.tar.gz` / `stackr-cli-*`).
- Require all four short CLI archives
  (`stackr-{x86_64,aarch64}-{linux,darwin}.tar.gz`) before publish, via shared
  `scripts/cli-archive-names.sh` (also sourced by `check-cli-archive-contract.sh`).
- Pin docs: `STACKR_VERSION` examples use `v0.6.2` or `latest`; `v0.5.0` and `v0.6.0`
  GitHub releases/tags were withdrawn and 404.

### Added / docs / website

- Docs audit for the cut (changelog/SPEC/ROADMAP/docs/agents/skills/AGENTS tip-accurate).
- Website: v0.6.x cut signal, post-0.4.2 guide topics (skills via `npx`, short CLI archives,
  structured `exposes`, nix/flatpak/apt), fit-content hero curl, equal See it shots
  (`agents.svg` 960×560).

## [0.6.0] - 2026-12-08

Release [v0.6.0](https://github.com/jasenmichael/stackr/releases/tag/v0.6.0) (PR #32).
Compare [v0.5.0...v0.6.0](https://github.com/jasenmichael/stackr/compare/v0.5.0...v0.6.0).

### Fixed

- GitHub Release notes: after renaming CLI archives to `stackr-<arch>-linux|darwin.tar.gz`,
  rewrite cargo-dist announcement links/labels (`scripts/rewrite-cli-release-notes.sh`) so
  the download table matches published assets (not dead `*-unknown-linux-musl` /
  `*-apple-darwin` URLs).

## [0.5.0] - 2026-12-07

Release [v0.5.0](https://github.com/jasenmichael/stackr/releases/tag/v0.5.0) (PRs #23, #31).
Compare [v0.4.2...v0.5.0](https://github.com/jasenmichael/stackr/compare/v0.4.2...v0.5.0).

### Added

- Agent skills **`stackr-create-issue`** (agent-escalated GitHub bugs with consent +
  code-level proposed fix) and **`stackr-migrate-apps`** (repair `$STACKR_DIR` after
  upgrade via `core sync`), plus **`stackr-troubleshoot`**. Content in repo `skills/`;
  install via `npx skills` / `stackr skills` (`jasenmichael/stackr`). Documented in
  `docs/skills.md`, SPEC §11.2, agents guide, CONTRIBUTING.
- Typed sources `flatpak` (`--user` + `~/.local/bin` shim) and `apt` (`sudo: true` system
  packages only). Core app `flatpak` (CLI via nix).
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

### Fixed

- Version bump runs in Node (`scripts/workspace/version-bump.mjs` + `version.yml`), not
  `stackr release` / stackr-core. Squash bodies with `* feat:` / `* fix:` / `* perf:`
  bullets publish; title-only `release vX.Y.Z` still does not.
- Core app `cursor`: version probe is `agent --version` (desktop AppImage does not answer
  `--version` reliably in headless/Docker). Agent CLI via `https://cursor.com/install`
  (was wrongly x.ai Grok unified installer).
- Core sync: a changed `version` / `version_regex` counts as a recipe change (so
  `--replace-all` / reinstall offers apply). Docker E2E: `core sync --yes --replace-all`;
  scopes enabled apps; installs explicit ids; adopts unowned PATH apps from **doctor**
  wording (not fragile `list --json` splits); doctor-clean only fails on nix + apps under
  test; aborts after first required fail + tails install log; quiet image rebuilds; prints
  `PHASE RESULT` / `E2E RESULT: PASS|FAIL`.

### Removed

- CLI `stackr release` / `stackr-core` `release_version` module. Maintainers and CI use
  `node scripts/workspace/version-bump.mjs` instead.
- Core apps `fzf`, `lazygit`, `neovim`, `tmux` (nix). SPEC §10.6, decisions catalog, and
  full E2E `NIX_APPS` updated. Existing `$STACKR_DIR/apps` copies are not deleted.

### Changed

- Contributor `pre-push` hook (`.githooks/pre-push`): `mise run setup` sets
  `core.hooksPath`. A push runs `mise run lint` (rustfmt + clippy) and `mise run test`
  (unit + integration). Docker E2E stays out of the hook.
- `source: nix`: use `nix profile add` (not deprecated `install` alias).
- **Skills:** repo-root `skills/`; `stackr.yml` `skills:` lists packages; `npx skills` or
  `stackr skills` (CLI/MCP/UI) installs them. CLI may surgically edit only `skills:`.
  Default package `jasenmichael/stackr`. Needs Node. Docs/SPEC/ADR 0005.
- Webui/gui interface pass: mobile sticky nav, denser layout, Dashboard metric deep-links
  (`?filter=`), Settings entry-points card, a11y polish (focus, Escape closes run log).
- GitHub release CLI archives use short names `stackr-<arch>-linux.tar.gz` /
  `stackr-<arch>-darwin.tar.gz` (no `-cli` in the asset; Linux build is still musl; rename
  runs before signing). crates.io package stays `stackr-cli`; binary stays `stackr`.
  `install.sh`, npm, self-update, E2E layout, and docs updated.
- **Remove Devbox:** `source: nix` (`nix profile add nixpkgs#…`) replaces `source: devbox`; core app `devbox` deleted; implicit depend is `nix` only; docs/SPEC/E2E/skills updated. Existing Devbox profiles are not auto-migrated — reinstall / adopt.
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

## [0.4.2] - 2026-12-02

Patch on the 0.4 line (signing / release packaging). Details:
[v0.4.2](https://github.com/jasenmichael/stackr/releases/tag/v0.4.2).

## [0.4.1] - 2026-12-02

Patch on the 0.4 line. Details:
[v0.4.1](https://github.com/jasenmichael/stackr/releases/tag/v0.4.1).

## [0.4.0] - 2026-12-01

gui ≡ webui, Services UI, brand theme, packages on the same tag. Behavior added
after the 0.4 line is listed under [0.5.0]. Details:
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

[unreleased]: https://github.com/jasenmichael/stackr/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/jasenmichael/stackr/compare/v0.6.2...v1.0.0
[0.6.2]: https://github.com/jasenmichael/stackr/compare/v0.4.2...v0.6.2
[0.4.2]: https://github.com/jasenmichael/stackr/releases/tag/v0.4.2
[0.4.1]: https://github.com/jasenmichael/stackr/releases/tag/v0.4.1
[0.4.0]: https://github.com/jasenmichael/stackr/releases/tag/v0.4.0
[0.3.0]: https://github.com/jasenmichael/stackr/releases/tag/v0.3.0
[0.0.1]: https://github.com/jasenmichael/stackr/tree/71bfb0b
