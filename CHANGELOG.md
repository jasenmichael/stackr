# Changelog

All notable changes to stackr. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Unreleased lists each commit,
newest first, then the behavior those commits leave in place. A tagged version
links to that tag's commit history.

`v0.0.1` is tag [`71bfb0b`](https://github.com/jasenmichael/stackr/commit/71bfb0b).
GitHub has no Release for that tag. A merge to `main` creates the next tag from
the commits. Signing is in [docs/release.md](docs/release.md).

## [Unreleased]

### Added

- **Core services + hooks.** `stackr services` lists kind `core`|`host`|`app`. Core `mcp-server` Start/Stop from both UIs. App/host optional `pre_start` / `post_start` / `pre_stop` / `post_stop`. Apps may declare multiple `services:` (ports).
- **`source: repo` + install hooks.** Git clone source; optional `pre_install` / `setup` / `post_install` lifecycle on apps.
- **GUI ↔ web UI parity.** Single contract [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md): same pages and config for apps, services, MCP, stackr.yml, skills. Web: human `info` labels, filters/stack ownership, validate/diff/reset, MCP start/stop + mcp-server.yml, service create/edit, stackr.yml save. Gui: Save stackr.yml + mcp-server.yml forms, Start/Stop mcp on Settings, Open user config / service.yml / editor, Install skills.
- **Services UI.** `stackr-gui` Services page (Ctrl+5): list / start / stop via `stackr services`.
- **Web UI shell.** Dark shell mirroring the desktop; finds CLI via `STACKR_BIN` / build output; mutate through `POST /api/run`.
- **Brand theme.** Docs site forced dark with the same zinc/green/IBM Plex tokens as gui and webui (`src/website/app.css`). Landing “See it” SVGs (`gui.svg`, `agents.svg`, `cli.svg`) use those surfaces — not the old mint mockups.
- **Packages on the release.** Same tag as the CLI ships `stackr-gui`, `stackr-mcp`, `stackr-mcp-server`, `stackr-services`, and `stackr-webui` archives (`*-unknown-linux-gnu.tar.gz`). Prod `stackr webui|mcp|mcp-server|services|gui` download onto `PATH` like the CLI installers (curl / cargo / npm).
- **Packages (runtime).** `stackr-mcp`, `stackr-mcp-server`, `stackr-services`, and `src/webui` Nuxt UI.
- **App services + user config.** App markdown may declare `services:` (webui/api/openapi/mcp). Optional `$STACKR_DIR/config/apps/<id>.yml` overrides port/url/cwd and sets `service_env` without rewriting the recipe.
- **App icon.** Brand mark is the cropped orange/purple/blue stack on navy (`assets/icon/`, inset past JPEG neon rim + rounded alpha) → Linux `.desktop` + hicolor + webui favicon/`icon.png`. Gui brand uses sync `RenderImage`. Prod `stackr gui` installs the desktop entry and prefers `gio`/`gtk-launch`; dev / `--dir` exec the binary.
- **Sidebar chrome (gui ≡ webui).** Brand + panel-layout toggle at top; SVG nav icons; drag-resize without covering nav; icon rail ≤148px with snap; Settings + GitHub + path + app counts in the footer.
- **`skills install`.** Default target is both `~/.claude/skills` and `~/.agents/skills` (Cursor / agents). `--dir` still writes one place only.

### Changed

- **Settings edit/save (both UIs).** Desktop Settings edits/saves `stackr.yml` and `mcp-server.yml` in-window (Open in editor still available). MCP Start/Stop on Settings matches webui. Path inventory clarifies reserved `webui.yml` and CLI-owned `env.sh`. Docs/SPEC say CLI never auto-writes `stackr.yml`; UIs may save intentional edits.
- **License.** Single [GNU GPL v3](LICENSE) (`GPL-3.0-only`). Removed dual `MIT OR Apache-2.0` / `LICENSE-MIT` / `LICENSE-APACHE`. Crates + npm match.
- **Naming.** “Companions” → **packages** (libs + independent binaries). Docs path `docs/packages.md`; release job `build-packages`.
- **Layout.** Packages live under `src/<name>/` (no `src/crates/`). Build outputs mirror that: `build/stackr`, `build/website`, `build/webui`, and `build/<package>` for release package builds. Cargo / dist / `.dockerignore` stay at repo root (tooling).
- **Docs site.** Landing page with install one-liner, screenshots, GPL note; guide pages for CLI, apps, packages, agents/MCP, services, webui, stacks, docker, development, release, changelog.
- **Docs alignment.** SPEC §10.1 / §10.5 / §13, ROADMAP, AGENTS.md, decisions, README, and docker docs match packages + flat `src/` + GPL-3.
- **Docker layout.** All Dockerfiles and compose files live under `docker/` (E2E scripts/data stay in `tests/e2e/`).
- **Prod vs dev.** Prod installers put bins on `PATH`. Dev checkout runs packages from the project (`cargo` / `src/webui`) and never installs those package bins onto `PATH`.

### Fixed

- **Apps page parity (gui ≡ webui).** Same header blurb, search/Refresh, status chips, Refresh versions / Update all, Category / Sort / Stack, always-visible card actions, expand extras (Validate / Enable+install / Diff / Reset / pin / user config).
- **Sidebar hit targets + icon rail.** Mid-width no longer wraps labels vertically; icons centered on the rail; resizer strip does not steal nav clicks; drag snaps out of the dead zone.
- **Tray/favicon rim.** Regenerated mark without gray matte / neon rim so dock and tab icons match the in-app brand.
- **Dashboard parity.** Gui Dashboard matches webui: Versions (Refresh versions / Update all / Reload) then tiles Apps, Enabled, Installed, Missing, Updates, Doctor, Services up. Sidebar Settings sits in the same nav order. Fresh-shell PATH baseline so doctor / installed counts agree across gui, webui, and CLI.
- **Dev packages.** From a checkout, `stackr gui|services|mcp|mcp-server|webui` use workspace builds / `src/webui` (never a prod `~/.local/bin` or missing GitHub Release).
- **Webui JSON.** Apps/doctor/stacks parse the first JSON value when CLI notices share stdout.
- **Webui pnpm.** `allowBuilds.esbuild: true` so pnpm 11 install/dev works (`ERR_PNPM_IGNORED_BUILDS`).
- **Cargo metadata.** Workspace `homepage` is the docs site, so it is not the same URL as `repository` (silences `redundant_homepage` in CI).
- **Release signing.** Host job installs Rust and signs with the `sign_release` example (no apt `minisign`). Fixes the v0.1.0/v0.1.1 host failure (`Unable to locate package minisign`).

### Commits

- [`577a14a`](https://github.com/jasenmichael/stackr/commit/577a14a) style(website): match gui/webui dark zinc brand
- [`acd2901`](https://github.com/jasenmichael/stackr/commit/acd2901) feat(webui): real dark shell mirroring the desktop GUI
- [`037a7e1`](https://github.com/jasenmichael/stackr/commit/037a7e1) fix(webui): allow esbuild builds for pnpm 11
- [`7c8e906`](https://github.com/jasenmichael/stackr/commit/7c8e906) feat(ui): Services section in stackr-gui and webui
- [`207bd91`](https://github.com/jasenmichael/stackr/commit/207bd91) docs: sync SPEC, guide, changelog, and site with GPL + packages
- [`e166ae4`](https://github.com/jasenmichael/stackr/commit/e166ae4) chore: relicense to GPL-3.0-only
- [`62ae5e5`](https://github.com/jasenmichael/stackr/commit/62ae5e5) refactor: rename companions to packages
- [`4f82dc1`](https://github.com/jasenmichael/stackr/commit/4f82dc1) docs: note why Cargo, dist, and .dockerignore stay at root
- [`3382ac9`](https://github.com/jasenmichael/stackr/commit/3382ac9) docs: full site — landing, agents/MCP, every package
- [`c6064d5`](https://github.com/jasenmichael/stackr/commit/c6064d5) refactor: keep all Dockerfiles under docker/
- [`cea9e78`](https://github.com/jasenmichael/stackr/commit/cea9e78) refactor: flatten src packages and mirror under build/
- [`20b3d6b`](https://github.com/jasenmichael/stackr/commit/20b3d6b) feat(release): ship all companions on the same tag
- [`d4ea320`](https://github.com/jasenmichael/stackr/commit/d4ea320) fix(cargo): set homepage to the docs site
- [`b9f99ab`](https://github.com/jasenmichael/stackr/commit/b9f99ab) fix(release): install Rust on host before signing checksums
- [`6499a6a`](https://github.com/jasenmichael/stackr/commit/6499a6a) fix(release): sign in Rust instead of installing minisign with apt
- [`056891f`](https://github.com/jasenmichael/stackr/commit/056891f) feat: publish the CLI to crates.io as stackr-cli
- [`3d19d37`](https://github.com/jasenmichael/stackr/commit/3d19d37) docs: add the agent skills page
- [`42e8e34`](https://github.com/jasenmichael/stackr/commit/42e8e34) docs: document local develop, test, and release
- [`bdb326a`](https://github.com/jasenmichael/stackr/commit/bdb326a) feat: install the Linux window with stackr
- [`7907e5c`](https://github.com/jasenmichael/stackr/commit/7907e5c) docs: serve install.sh from the docs site and shorten the cargo command
- [`14e1581`](https://github.com/jasenmichael/stackr/commit/14e1581) docs: set npm trust on the package after the first publish
- [`e88ddb5`](https://github.com/jasenmichael/stackr/commit/e88ddb5) ci: publish npm with OIDC and no GitHub environment
- [`dc8f222`](https://github.com/jasenmichael/stackr/commit/dc8f222) fix: keep the CLI crate named stackr
- [`9d409e3`](https://github.com/jasenmichael/stackr/commit/9d409e3) ci: publish npm with GitHub OIDC
- [`4ebf766`](https://github.com/jasenmichael/stackr/commit/4ebf766) docs: keep the roadmap at the repo root
- [`88c8cc2`](https://github.com/jasenmichael/stackr/commit/88c8cc2) docs: list the docs site commit in the changelog
- [`46c4e08`](https://github.com/jasenmichael/stackr/commit/46c4e08) docs: list the publish commits in the changelog
- [`d48e499`](https://github.com/jasenmichael/stackr/commit/d48e499) docs: add the docs site and keep agent notes out of docs/
- [`dd3a97d`](https://github.com/jasenmichael/stackr/commit/dd3a97d) feat: publish stackr-cli and the matching npm package
- [`3f8a7ef`](https://github.com/jasenmichael/stackr/commit/3f8a7ef) feat: publish the next version from commit messages
- [`e562026`](https://github.com/jasenmichael/stackr/commit/e562026) docs: record d2d9356 in the unreleased list
- [`d2d9356`](https://github.com/jasenmichael/stackr/commit/d2d9356) docs: record the changelog commit in the unreleased list
- [`d5b247f`](https://github.com/jasenmichael/stackr/commit/d5b247f) docs: list each unreleased commit in the changelog
- [`0e03549`](https://github.com/jasenmichael/stackr/commit/0e03549) feat: install the desktop window from the GitHub release
- [`43bb5b4`](https://github.com/jasenmichael/stackr/commit/43bb5b4) ci: run short tests on the pull request, Docker E2E on merge
- [`2fe3366`](https://github.com/jasenmichael/stackr/commit/2fe3366) ci: do not start the release build from a pull request
- [`18381a2`](https://github.com/jasenmichael/stackr/commit/18381a2) ci: run only when a pull request merges to main

`43bb5b4` replaces the merge-only rule in `18381a2`. A pull request runs the short
tests. Docker E2E stays on the merge into `main`.

### Changed

- **Layout.** The crates live in `src/crates/`, the npm package in `src/npm/`, and the
  Docker E2E suites in `tests/e2e/`.
- **`VERSION` file.** The root `VERSION` file holds the version. `stackr release --write`
  writes it, then copies it into `Cargo.toml`, `Cargo.lock`, and `src/npm/package.json`.
  A test fails when any of them does not match. It is one plain semver line.
- **Workspace layout.** `.agents/workspace.json` describes the packages, agent skill profiles
  and root allowlist; `node scripts/workspace/doctor.mjs` (`mise run doctor`) checks the repo
  against it. `SPEC.md` is back at the root, `CLAUDE.md` imports `AGENTS.md`, AGENTS.md routes
  each task to its skills, and `mise run setup` links the agent skills (including this repo's
  own `skills/`) into `.agents/skills`. Changes get a spec and plan in
  `.agents/docs/changes/<id>-<slug>/`; new decisions are ADRs in `.agents/docs/adrs/`.
  `mise.toml` pins the tools and wraps the CI commands (`mise run ci`).
- **License files.** [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE) for the
  declared `MIT OR Apache-2.0`.
- **Skills docs.** [docs/skills.md](docs/skills.md) explains the two bundled agent skills, how `stackr skills install` installs them, and how to ask an agent to use them.
- **Local development.** [docs/development.md](docs/development.md) covers the day-to-day build, the short test commands, and a mock release in `target/distrib`. The mock does not tag or publish.
- **A merge to `main` publishes the next version.** `fix:` and `perf:` raise the
  patch. `feat:` raises the minor. A breaking commit raises the major, or the
  minor while the version is `0.x`. `docs:`, `ci:`, `chore:`, `test:`, `style:`,
  and `refactor:` do not publish. The workflow writes `VERSION`, `Cargo.toml`,
  `Cargo.lock`, and `src/npm/package.json`, tags `vX.Y.Z`, and starts the release build.
- **crates.io and npm.** The release publishes `stackr-core`, `stackr-cli`, and
  `stackr-gui` to crates.io at the same version. `cargo install stackr-cli` installs
  the `stackr` command, because `stackr` on crates.io is a different crate.
  `stackr-cli` requires exactly that `stackr-core`. A cargo install gets the window
  from `stackr-gui` at the same version, and `stackr update stackr` updates both from
  crates.io. Release archives are `stackr-cli-<target>.tar.gz`.
  `@jasenmichael/stackr` lives in `src/npm/` and downloads that archive and the window
  from the same release. The release no longer carries an extra npm tarball made by
  dist. The release job publishes the crates with `CARGO_REGISTRY_TOKEN` and
  publishes npm with GitHub OIDC.
- **Docs site.** The site is a [Docus](https://docus.dev) app in `src/website`. It
  replaces the Python generator. Human pages stay in `docs/`, and the site builds its
  Guide pages from them. A Core apps section has an overview and one page per core app,
  built from the app files. The site is static (no MCP). The spec and decisions live in
  `.agents/docs/`. A merge to `main` publishes the site.
- **Build outputs.** Builds write to `build/`, which git ignores. Cargo uses
  `build/stackr`, and the site builds into `build/website`.
- **The window ships in the release.** `stackr gui` downloads
  `stackr-gui-<arch>-unknown-linux-gnu.tar.gz` for this CLI's version, checks the
  release signature, installs it, and opens it. Other commands do not install it.
  Users do not compile the window. This replaces the `0.0.1` behavior, where
  `stackr gui` built the checkout and the window was left out of the release.
- **CI.** A pull request runs fmt, clippy, and `cargo test`. Docker E2E runs only
  when that pull request is merged into `main` (the quick set, not every app).
  `actions/checkout` is v6, which runs on Node.js 24. The release workflow runs
  on a version tag, not on a pull request. The release job also builds the Linux
  window archives and adds them to the signed checksums.

### Fixed

- **Release signing.** Host job installs a Rust toolchain and signs with the `sign_release` example (no apt `minisign`). Fixes the v0.1.0/v0.1.1 host failure.
- **Release build.** The v0.1.0 release run failed before publishing anything: dist built the
  Linux musl CLI archives with `cargo build --workspace`, which also compiled `stackr-gui`
  (`gpui`, `freetype-sys`) without a musl C++ compiler. `precise-builds = true` in
  `dist-workspace.toml` builds only `stackr-cli` there. The window still comes from the
  `build-gui` jobs. `v0.1.0` has no GitHub Release.
- **Release signing.** The v0.1.1 release run failed before publishing anything: the signing
  step installed the `minisign` program with `apt`, and the runner had no such package.
  `scripts/sign-release.sh` now signs with the `sign_release` example (the `minisign` Rust
  crate) and checks the result with `verify_release`. `v0.1.1` has no GitHub Release either;
  0.1.2 is the first published version.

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
  `install.sh` verifies it too when `minisign` is installed. The GitHub environment
  secrets are `STACKR_SIGNING_KEY` and `STACKR_SIGNING_PASSWORD`: stackr's own key,
  read only by this repo's release job. See docs/release.md.
- **`stackr-gui`**: a desktop window (gpui). It runs the `stackr` CLI and does not
  link stackr-core. When a piped run needs sudo, the CLI prints `sudo needed: <id>`
  and reads one password line from stdin (`sudo -S -v`), then the same install continues.
  The CLI does this only when `STACKR_SUDO_PASSWORD_STDIN=1` is set, and prints the line on stderr.
  The window sets that variable on the command it runs.
  Dashboard is the overview. Apps is a filterable, sortable list (status and category);
  a row expands to the `stackr info` config and can open that file in the editor saved
  under Settings. A blank editor uses `$VISUAL`, `$EDITOR`, then a desktop editor on `PATH`.
  When a command exits, the window reloads the app list.
  Doctor lists each `stackr doctor --json` issue and runs the matching fix command.
  Apps are cards with config, enable, disable, purge, check, and update.
  Settings checks and updates the stackr CLI. The GUI binary is not part of that release.
  Confirm shows the dry-run plan before enable, disable, install, uninstall, and update.
  A running command replaces the page with its live output, then reloads the list.
  That output stays scrolled to the latest line. App cards can uninstall without purging.
  Each app card shows its description and only the actions that match its state.
  A pending command replaces the page with its plan. Enter runs it. Escape cancels.
  Doctor names each issue and shows the `stackr` command its button will run.
  Dashboard counts apps with a cached update. Those counts open the matching Apps filter.
  Refresh versions runs `stackr check --refresh` for every enabled app, then reloads that count.
  Update all runs `stackr update --refresh` for those apps and shows the plan before it installs.
  The sidebar counts cached updates and doctor issues. The focused field shows a caret.
  Install missing runs `stackr install` for every enabled app that is not installed, after the plan.
  A pin that matches the installed version is shown on the card and is not counted as an update.
  Doctor issues that name an app can open that app's card.
  Ctrl+V pastes one line into search, the editor, and the sudo password. Ctrl+W deletes a word. Ctrl+U clears the field.
- **`stackr dir`**: prints the resolved stackr directory and does not create it. The desktop window shows that path.
- The Apps sidebar count opens the Updates filter and clears search and category. The Updates metric does the same.
- Each enabled app that is not installed has an Install button on the dashboard. An invalid file does not.
- Apps can be filtered to those with a pin.
- An installed app can pin its current version, or clear a pin, after confirm. Config can pin a typed version.
- An invalid app shows its first validation error on the card and on the dashboard.
- An app that is not for this OS shows "not this platform" on the card and on the dashboard.
- The Apps list, dashboard, and doctor scroll inside the main pane. The header, sidebar, and filters stay put.
- Check stackr and Update stackr are on Settings. They update the CLI, not `stackr-gui`.
- An installed app can be reinstalled from its card. That runs `stackr install <id> --force` after the plan.
- `scripts/install-gui.sh` builds this checkout and copies `stackr` and `stackr-gui` to `~/.local/bin`. It does not download a release. The GUI binary is still not in the release archives.
- The run view stays up after a command exits. It shows the current step out of the
  plan's steps with a progress bar and elapsed time, then Done or Failed with the
  summary, the failed steps, and **Open log**. Done or Escape returns to the page, and
  **Show output** reopens it. Output is monospace, with steps, warnings, and errors
  marked. The sudo password field sits in that view.
- **Setup page** in `stackr-gui`: the setup wizard (SPEC §7.1) as one page. Check apps by
  category, see enable/disable/uninstall, choose purges, then review `stackr setup`'s plan
  and run it. App config now lists the purge command.
- **Stacks page** in `stackr-gui`: list, add (directory or git URL, ref, subdir, name,
  enable default/all, install, on-conflict), sync, sync with replace, sync all, and
  remove with or without the app files. Each shows the `--dry-run --json` preview first.
  A stack's app ids open their cards. Opening a card from elsewhere searches for its id,
  so a filter cannot hide it. A failed run's status line names the first error.
- Keyboard: Ctrl+1 … 6 pages, Ctrl+F search, Ctrl+R reload, Tab between fields, Escape
  clears search. Typing on a page without a field no longer filters Apps behind your back.
  Narrow windows wrap the header and shrink the sidebar, search, and metrics; minimum
  size 640 × 440.
- Apps can be filtered by stack: core, each external stack, or Yours (no stack owns it).
- Purge shows on a card only when the app has a purge command. Invalid or other-platform
  apps no longer offer Enable, Install, Check, or Update.
- **Stop** in the run view ends the running stackr and its whole process tree (steps run in
  their own process groups), releases the lock, and shows the run as Stopped with the
  interrupted step.
- A plan whose dry run fails shows the CLI's error with only Back. Run (and Enter) wait
  until the plan has loaded.
- When `stackr list --json` fails (for example, no `stackr` on `PATH`), the dashboard and
  Apps say so, name the binary the window runs, and offer Retry. Before the first list
  they say "Loading apps…" instead of reporting zero apps.
- **App files and core apps** (M0): workspace, `STACKR_DIR` resolution, embedded core
  apps copied in disabled, core sync, `list`, `info`, `app new/validate/path/edit`, `schema`.
- **Running things** (M1): the runner, the fresh-shell PATH refresh, plans with
  dependencies, locking, logs, `enable`/`disable`/`install`/`uninstall` (`--purge`,
  `--cascade`, `--dry-run`), and the `script`, `npm` and `cargo` sources.
- **Versions** (M2): version extraction, `check` shorthands and cache, `check`, `update`, pins.
- **`github-release` source** (M2b): checksum-verified release assets into `~/.local/bin`.
- **`doctor`** (with `--fix`) and the **`setup`** wizard (M3).
- **External stacks** (M3b) from directories and git repos: `stack add/list/sync/remove`.
- **Self-update** (`check stackr` / `update stackr`), `app diff/reset`, bundled agent
  skills (`skills install`), the dist release pipeline and the docs (M4).
- **`devbox` source**: any nixpkgs package via `devbox global add`, `nixhub:` version checks,
  and implicit `devbox` + `nix` dependencies.
- **One rc edit for all of stackr:** apps declare shell setup in `env:`, stackr keeps it in
  `$STACKR_DIR/env.sh`, and `~/.bashrc`/`~/.profile` get a single line that sources it.
- **`post_install`**: a command run after install, once PATH is refreshed.
- **44 core apps**, nearly all on `devbox global` or npm so they persist with `/nix` + `$HOME`:
  - CLI tools: age, cloudflared, direnv, fd, ffmpeg, fzf, gh, git, herdr, jq, just,
    lazygit, neovim, ripgrep, sops, tmux, yq
  - AI agents: claude-code, codex, cursor (CLI), gemini-cli, hermes, omniroute, openclaw,
    opencode, orca, paperclip, pi, pi-pocket
  - System services (`sudo: true`): docker, ollama, tailscale
  - Runtimes: node, bun, deno, go, python, uv, mise, pnpm, rustup, cargo, plus nix and devbox
- **`scripts/install.sh`**, our own POSIX installer, also published as the `install.sh`
  release asset. GitHub artifact attestations for every release artifact.
- Reserved app ids `webui` and `gui` for the planned packages.
- `STACKR_NODE_VERSION` picks the Node.js version (`nodejs@<v>`, default the LTS major 26);
  a pin still wins.
- A real core-apps Docker Compose E2E on Debian and Ubuntu. The image is only the base
  OS; `/home/dev` and `/nix` are host directories. It installs stackr with `install.sh`,
  rebuilds the image, and checks that stackr and the apps still work in the new container
  without being reinstalled. A quick set by default; every sudo-free app with `E2E_FULL=1`
  and on release tags.
- CHANGELOG, ROADMAP and a new README.

### Changed

- **The name is `stackr` everywhere:** the binary package is `stackr` (was `stackr-cli`),
  npm is `@jasenmichael/stackr`, and cargo installs from git. Release archives are
  `stackr-<target>.tar.gz`.
- **Core apps moved to Nix and npm.** `rust` became `rustup` (devbox) + `cargo` (the stable
  toolchain). `ripgrep` is a devbox app and no longer needs a Rust toolchain. `node`
  comes from nixpkgs with npm's prefix in `~/.npm-global` (was fnm). `nix` installs single-user
  with the official installer instead of through Devbox.
- **CI no longer runs Docker on every push.** A push runs fmt, clippy, and `cargo test`
  with a crate cache. The fixture-stack image and the real-installer E2E run on manual
  dispatch or a `v*` tag. The full app set runs only on a tag, or a manual run with `full`.

### Fixed

- **Stacks:** refuse symlinks, confine `subdir` to the checkout, validate ids from
  `stacks.json` before `--purge-files` deletes, and harden `git` fetches.
- **`github-release`:** validate bin names, warn on PATH shadowing, confine uninstall to
  `~/.local/bin`.
- **GitHub API:** strict `owner/repo` validation; the token is only sent over https.
- **Frontmatter:** refuse edits when a spaced or quoted key variant exists; escape C0 controls.
- **Files:** unique `create_new` temp files and a directory fsync on atomic writes.
- **Downloads:** stricter checksum rules, streaming with timeouts, unique temp paths.
- **Runner:** per-step timeout, detection of stopped children, no hang on daemons.
- **sudo:** explain the ticket scope, validate it up front, `sudo -k` afterwards.
- **Lock:** `app pin` takes the lock, plans are re-checked after locking, and stack
  fetches happen under the lock.
- **Core sync:** a user's `pin` no longer counts as a recipe change.
- **rustup/cargo:** terminals now find the toolchain stackr installed (`RUSTUP_HOME` is
  `~/.rustup` everywhere), and `cargo install` binaries are on PATH.
- **node:** the default is Node 26 (LTS); `nodejs@latest` resolved to a 27 alpha.
- **npm:** installs pass `--allow-scripts=<package>`, so npm 11 runs the install script
  that creates Claude Code's `claude` command.

[Unreleased]: https://github.com/jasenmichael/stackr/compare/v0.0.1...development
[0.0.1]: https://github.com/jasenmichael/stackr/tree/71bfb0b
