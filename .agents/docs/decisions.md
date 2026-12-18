# Decisions

Choices the spec left open (§16), or places where the implementation departs from it.

## Open questions (§16)

1. **macOS in v1?** Supported in code (platform detection, `macos-*` platforms,
   release targets, `$SHELL` PATH refresh). CI tests Linux first, plus a macOS build/test job.
2. **Uninstalling apps stackr didn't install** requires `--force`. Without it, an explicitly
   named app is an error, and an app pulled in by `--cascade` is skipped with a note.
   `doctor --fix` never uninstalls these unless chosen at its prompt ("run uninstall anyway").
3. **Core-app list:** 45 apps, listed in SPEC §10.6 and chosen in "Core apps: nix profile and
   npm" below (includes `brew`, `flatpak`). Every core app is user-level, except the four with `sudo: true`:
   - `nix`: creating `/nix` needs root, even for a single-user install. The owner approved
     this. Pre-create `/nix` owned by the user and it needs no sudo at all.
   - `docker`, `ollama`, `tailscale`: system services (daemon, systemd unit) that need host
     integration. They use the official install scripts.
   - For `sudo: true` apps in a non-interactive run (`--yes` or no TTY), stackr runs
     `sudo -n true` before the step. If that fails, the step fails right away with
     "sudo needs a password … run `sudo -v` first" instead of hanging at a password prompt.
     Exception: a front end that sets `STACKR_SUDO_PASSWORD_STDIN=1` and whose
     stdin is a FIFO. The CLI prints `sudo needed: <id>` on stderr, reads one
     password line, and passes it to the system `sudo -S -v`. An empty read
     falls through to that same preflight. A real terminal is unchanged. The
     password is not logged. Gui and webui set that variable (webui password dialog →
     authenticated `/ws/run` `sudoPassword`, scrubbed, not stored). MCP stays read-only — no
     sudo password over MCP. See "sudo" under
     Implementation choices.
4. **Running as root:** stackr warns and continues.

## Desktop window

`stackr-gui` runs the `stackr` CLI. It does not link `stackr-core`, and it does
not run `sudo`. The toolkit is crates.io `gpui` 0.2.2, not Zed's current `main`
(`gpui_platform` was not published when this was chosen). The window confirms
first, then passes `--yes`, because its stdin is a pipe and the CLI will not
prompt there. It sets `STACKR_SUDO_PASSWORD_STDIN=1` on that command and reads
`sudo needed:` from stderr. The plan on screen is `stackr <command> --dry-run --json`.
`stackr dir` prints the resolved directory and does not create it, so the window
can show the path without a first-run sync. `stackr update stackr` replaces
the CLI binary only. `stackr gui` downloads `stackr-gui` from the same release tag
as the running CLI, verifies the release signature, and opens it. The window is a
glibc build because it links the desktop libraries. The CLI archives stay musl.
Details: `spec-gui.md`.

## Implementation choices

- **YAML:** `serde-saphyr` (maintained, panic-free, deserialize-first). `serde_yaml` is
  archived. See `verify-notes.md`.
- **Names: `stackr` everywhere users look.** `stackr` is taken on crates.io (an unrelated
  2023 crate) and npm (an unrelated old module). So:
  - The binary crate is `stackr-cli` (`src/stackr`), because crates.io already has a
    different crate named `stackr`. Its binary is `stackr`: `cargo install stackr-cli`.
    The owner chose this on 2026-11-30. GitHub release CLI archives are named
    `stackr-<arch>-linux.tar.gz` / `stackr-<arch>-darwin.tar.gz` (no `-cli` in the
    GitHub asset; Linux is still musl; `scripts/rename-cli-archives.sh` shortens
    cargo-dist triples to short names only before signing, refuses leftover **CLI**
    rust-triple / `stackr-cli-*` names (not package archives), and requires all four
    short CLI archives from `scripts/cli-archive-names.sh`; install.sh / npm /
    self-update share that contract (`scripts/check-cli-archive-contract.sh`);
    `scripts/rewrite-cli-release-notes.sh` rewrites the announcement table to match).
    crates.io stays `stackr-cli`. `stackr-core`,
    `stackr-cli`, and `stackr-gui` are published at the same version. The workspace
    pins `stackr-core` with `=X.Y.Z`.
  - Versions stay matched per install path (owner, 2026-11-30). A cargo install gets
    `stackr-cli` and, on Linux, `stackr-gui` from crates.io at exactly the release
    version (`cargo install <crate> --locked --force --version X.Y.Z`). The shell
    installer and npm get the release binaries of that same version.
  - npm: the scoped package `@jasenmichael/stackr` (installs `stackr`). The files live in
    `src/npm/`. `src/npm/package.json` and `selfupdate::NPM_PACKAGE` must agree; a test checks it.
    Confirmed by the owner (2026-11-28). The release job publishes `src/npm/`.
    `dist-workspace.toml` has no `npm-scope`/`npm-package`, because with them dist builds
    a second npm tarball into the release.
  - Shell installs use our own POSIX `scripts/install.sh`, published as the `install.sh`
    release asset (dist `extra-artifacts`). It replaces dist's generated
    installer script. It picks the Linux (`…-linux`) or macOS (`…-darwin`) archive, verifies its sha256,
    installs into `~/.local/bin` (`STACKR_INSTALL_DIR`), honors `STACKR_VERSION`, uses curl or
    wget, and never uses sudo. `STACKR_INSTALL_BASE_URL` overrides the base URL for tests.
- **Reserved ids:** `stackr`, `webui`, `gui`, `mcp`, `mcp-server`, `services`. Packages
  ship as separate packages (SPEC §12b / §13); `app validate` rejects those ids in user apps.
- **HTTP:** `ureq` (blocking, rustls) instead of `reqwest` + `tokio`. stackr's checks are a few
  small JSON GETs run on a thread pool, so an async runtime adds weight without benefit.
  Front ends (gui/webui/mcp) call the CLI; they do not link `stackr-core` for mutate. Tests use
  `wiremock` against the `RegistryClient` HTTP implementation.
- **Brand / theme:** Dark zinc ink shared by `stackr-gui`, `stackr-webui`, and the docs
  site (`src/stackr-website/app.css`): bg `#09090b`, panel `#0c0c0e`, card `#18181b`, border
  `#27272a`, text `#fafafa` / muted `#a1a1aa`, accent ginger `#D9621C`, soft pink
  `#F3C6B6`, alert turquoise `#2EC4B6` (replaces amber/yellow), fonts IBM Plex; dark
  default with optional light mode. Prior green `#4ade80` and amber `#fbbf24` retired.
  Sans + Mono. Docs/site prefer dark but allow light toggle. Owner, 2026-11-30 / 2026-12-01.
- **Brand mark:** Crop past JPEG matte/neon rim, then recolor stack top→bottom pink
  `#F3C6B6`, turquoise `#2EC4B6`, ginger `#D9621C` (`assets/icon/README.md`).
  Tray/favicon/gui brand must use those rasters. Gui paints via `ImageSource::Render`
  (gpui URI trap on `img("icon.png")`). Owner, 2026-12-01.
- **Sidebar chrome:** Panel-layout toggle at top (no “Collapse” text). Icon rail when
  width ≤ 148px; drag release snaps ≤148 → 56 or 148–180 → default so labels never wrap
  vertically; resizer must not overlap nav hits. Same thresholds in gui and webui.
  Owner, 2026-12-01.
- **License:** `GPL-3.0-only`. One root [`LICENSE`](../../LICENSE) (GNU GPL v3). Crates
  (`Cargo.toml` workspace `license`) and `@jasenmichael/stackr` match. Dual MIT/Apache and
  `LICENSE-MIT` / `LICENSE-APACHE` were removed (owner, 2026-11-30).
- **Naming: packages, not companions.** Gui, mcp, mcp-server, services, and webui are
  workspace packages / independent release binaries (SPEC §12b / §13). Historical change
  folder `0008-companions-…` and ADR `0004-companions-…` keep those path ids.
- **Layout:** packages under `src/<name>/` (no `src/crates/`). The **Cargo workspace lives in
  `src/`** (`src/Cargo.toml`, `src/Cargo.lock`, `src/.cargo/config.toml` with
  `target-dir = ../build/stackr`). The git root is not a Cargo project — use
  `--manifest-path src/Cargo.toml` or `mise run …` from the root. `dist-workspace.toml`
  stays at the git root and points at `cargo:src`. **`.dockerignore` lives under
  `docker/`**; builds keep context `.` and pass `--ignorefile docker/.dockerignore`.
  All Dockerfiles live under `docker/`. Build outputs mirror src: `build/stackr`,
  `build/stackr-website`, `build/stackr-webui`, and `build/<package>` for release package builds.
  Owner, 2026-12-01 (overrides earlier “Cargo/.dockerignore must stay at repo root”).
- **`mise.toml` is contributor-only.** Pins Rust/Node and wraps doctor/lint/test/website
  tasks for this checkout. End users never need mise to run stackr (curl / cargo / npm);
  mise is also an optional core app. Owner, 2026-12-01.
- **stackr package listen ports leave 3000 free.** `stackr-webui` defaults to **7437**
  (dev + prod, `PORT` / `NITRO_PORT` override). Local docs site `stackr-website` uses
  **7438**. MCP HTTP stays **3921**. Core-app webuis keep their own ports (e.g. pi-pocket
  8787). Owner, 2026-12-01.
- **PR `cargo test` = one Linux + one macOS host.** Matrix `ubuntu-latest` +
  `macos-latest` (fail-fast false). Lint / clippy / MSRV stay Linux-only. Release still
  builds every cargo-dist target (both musl + both apple-darwin) on its own runners —
  a red/cancelled PR macOS job does **not** stop apple-darwin artifacts from shipping.
  Keep the PR macOS job: Darwin-only paths exist (`sudo`, platform tests). When GitHub
  cancels it for runner capacity (no steps), `.github/workflows/ci-macos-retry.yml`
  re-queues that job (capped). **Docker E2E is local-only** (removed from Actions):
  stage quick then `E2E_FULL=1` before merge; `.data` mounts reuse installs; `E2E_FULL`
  no longer auto-wipes or auto-uninstalls. Owner, 2026-12-01.
- **Release cut PR title/body (agents on `development`).** The `development` → `main` PR
  stays draft until the owner wants CI. Title is always `release vX.Y.Z` (planned tag).
  Body always has Summary, Merge when, local E2E copy-paste + checkboxes, Changelog.
  Lives in `AGENTS.md`, not `docs/release.md` (that file is how artifacts ship). **Merge:**
  prefer merge commit (like #11). Squash bodies with `feat:`/`fix:`/`perf:` lines or
  `* feat:` bullets also publish (`version-bump.mjs` scans every line). Title alone is
  not enough. Version bump is Node CI tooling, not the stackr CLI. Owner, 2026-12-07.
- **Locking:** `std::fs::File::try_lock` (stable since Rust 1.89) instead of `fs4`/`fd-lock`.
- **Embedded assets:** core apps live in `src/stackr-core/core-apps` (root `core-apps/`
  symlink). Agent skills live at repo-root `skills/` (ADR 0005).
- **Integration tests** live in `src/stackr/tests/` (cargo needs them inside a package), not
  in the root `tests/` shown in §10.1.
- **`.core-version`** holds the version on line 1, followed by the ids of the core apps synced.
  The id list is how "core apps removed upstream" are detected.
- **CLI writes to `stackr.yml`:** surgical `skills:` edits from `stackr skills`
  (ADR 0005), plus the surgical `providers:` initialization block from `stackr init`
  (ADR 0006). Gui/webui Settings may save intentional full-file edits.
- **Skills:** root `skills/`; `stackr.yml` `skills:` lists packages; install with `npx skills`
  or `stackr skills` (CLI/MCP/UI; drives `npx skills`). Default package
  `jasenmichael/stackr`. Needs Node. ADR 0005.
- **User skills (agents using stackr):** `stackr-new-app`, `stackr-app-improve`,
  `stackr-troubleshoot`, `stackr-migrate-apps` (post-upgrade `core sync` repair),
  `stackr-create-issue` (consent + repro + code-level proposed fix on
  `jasenmichael/stackr`). Migrate before filing when the failure is schema/version drift.
- **Non-interactive confirmations:** a plan that needs confirmation and runs without a TTY or
  `--yes` exits 2 with "re-run with --yes". Multi-selects take their documented defaults.
- **Extra command:** `stackr app pin <id> <version>|--clear` exposes `set_pin` (§10.2) on the CLI.
- **Pin matching:** `current == pin` also counts as satisfied when the pin is a version
  prefix (`pin: "14"` matches `14.1.0`).
- **`state.json` records files** placed by `github-release` installs (`files`), so uninstall
  removes exactly those files.
- **Exit code 3** whenever any step failed or was skipped because a dependency failed.

## Stacks (M3b, spec-stacks.md)

- **Tracking file:** `$STACKR_DIR/stacks.json` (machine-managed JSON, written atomically), not
  `apps/.stacks.yml`. Reasons: CLI does not auto-write `stackr.yml` except surgical `skills:`
  (§3 / ADR 0005) and never re-serializes app YAML (§4.1); bookkeeping stays out of a
  user's `apps/` git repo; and it sits next to `state.json`. Trade-off: cloning an `apps/`
  repo on a new machine doesn't carry stack provenance. Re-run `stack add`, which treats
  identical existing files as collisions; `--on-conflict replace` adopts them.
- **Source syntax:** `<git-url>#<ref>:<subdir>` (`#:subdir` for a subdir only). A bare
  `:subdir` suffix would be ambiguous with `user@host:path` and `host:port`.
- **Fetching:** a fresh `git clone --depth 1 --branch <ref>` into `cache/stacks/`, with a full
  clone + `checkout --detach` fallback for commit hashes. `GIT_TERMINAL_PROMPT=0`.
- **Collisions** are strict: any existing id owned by core, another stack or the user is a
  collision, even when the content is identical. Ownership: `stacks.json` `apps` lists,
  core = `.core-version` ids. Core sync skips ids owned by a stack.
- **Backups:** `apps/<id>/<id>.md.bak` (§9.2) unless `apps/.git` exists. Then they go to
  `$STACKR_DIR/backups/<id>.md.<ts>.bak`, so a git-managed `apps/` never gets untracked files.
- **`stack remove --purge-files`** deletes only owned apps that are neither enabled nor
  installed. The rest are kept and reported.
- **Invalid apps in a stack** (bad id, unparseable frontmatter) fail the whole add/sync before
  anything is written. Semantic validation runs afterwards via `stackr app validate`.

## Security review follow-ups (Flint review of feat/stackr-v1)

- **Symlinks in stacks** are refused outright: the app dir, `<id>.md`, and any helper file or
  dir, including a dir symlink to `..`. Allowing "symlinks that stay inside the stack" would
  need a canonicalize per entry and buys little, so stacks must contain real files.
- **`github-release` bins** must be one plain file name (no `/`, `\`, `..`, leading `.` or `-`),
  checked at load and again before placing or removing files. Uninstall refuses any recorded
  `state.json` path that isn't directly inside `~/.local/bin`. Placing a bin warns when it
  shadows, or is shadowed by, an existing PATH command.
- **Checksums:** a checksum file that exists but doesn't list the asset is an error. sha256 and
  sha512 are supported (`<asset>.sha256`, `<asset>.sha512`, `checksums*`, `sha256sums`,
  `sha512sums`). `require_checksum` in `stackr.yml`: `true` = always, `false` = never, unset
  (default) = required for apps owned by an external stack. Self-update always requires one.
- **Release provenance:** dist emits GitHub artifact attestations
  (`github-attestations = true`); stackr doesn't verify those in-binary (a Sigstore verifier is
  a large dependency). **Authenticity comes from minisign instead (owner's choice):** the
  release workflow signs a `SHA256SUMS` over every release file, and `stackr update stackr`
  verifies it with a public key embedded in the binary (`src/stackr-core/minisign.pub`)
  before checking the archive's sha256 against it. The trusted comment `stackr-release <tag>`
  binds the signature to the release, and a signed release older than the running binary is
  refused. A missing or bad signature, a different key or a mismatch stops the update.
  `install.sh` verifies the same signature when `minisign` is installed and otherwise falls
  back to the `.sha256` file with a warning. While `minisign.pub` is the placeholder,
  self-update refuses and the release build fails. Setup and rotation: docs/release.md.
- **Downloads** stream into a unique temp file while hashing, with a 15s connect, a 60s
  first-response and a 60s per-read idle timeout, and no overall cap. API calls keep the 60s
  global timeout.
- **Step timeout:** `step_timeout` (default `1h`, `0` = none) in `stackr.yml`, and `timeout:`
  per app. On timeout stackr kills the process group. A non-interactive step that gets stopped
  by SIGTTIN (reading the terminal) is killed and reported. Output reading stops 2s after the
  command exits, so daemons that keep the pipes open can't hang a run.
- **Sync prompts show `env:` changes.** When core sync or stack sync would replace a changed
  app, it prints the `+`/`-` lines its `env.sh` contribution would change (they run in every
  new shell) and marks the app "env.sh lines change" in the replace prompt. `--json` carries
  them as `env_diff`.
- **npm install scripts:** an `npm` app, core or from a stack, is installed with
  `npm i -g --allow-scripts=<package>`, so **that package's install scripts run** as the user
  (npm's default runs dependencies' scripts too, with a warning). Enabling a stack app with an
  npm source means trusting that package's install-time code. See verify-notes.md for npm's
  policy.
- **sudo:** the plan states that one cached ticket covers every step of the run. Interactive
  runs call `sudo -v` before the first sudo step and `sudo -k` at the end. Non-interactive runs
  require an existing ticket (`sudo -n true`) and never drop the user's own ticket.
  stackr runs only the system sudo: the first of `/usr/bin/sudo`, `/bin/sudo`,
  `/run/wrappers/bin/sudo` (Linux, NixOS) or `/usr/local/bin/sudo` (macOS only) that exists,
  and it must be root-owned and not group/other-writable, or stackr refuses. It is never
  looked up on stackr's augmented PATH, where installers write. A `github-release` app may not
  place a bin named `sudo`, `su` or `doas`. A piped stdin is read as the sudo password only
  when the front end sets `STACKR_SUDO_PASSWORD_STDIN=1`; the `sudo needed: <id>` line goes to
  stderr, so `--json` stdout stays clean. (Debug builds honour `STACKR_TEST_SUDO` for tests.)
  Non-interactive runs put a `sudo` shim first on each step's PATH that runs the system sudo
  with `-n`, so a nested sudo fails instead of waiting at a prompt (stop detection only sees
  the direct child). The ticket from `sudo -v` is a guard: `sudo -k` runs on drop (early
  return, panic) and from a SIGINT/SIGTERM/SIGHUP handler.
- **git:** sources and refs starting with `-` are rejected; `--` separates the url and dest;
  refs are resolved with `rev-parse --end-of-options`. The protocol allowlist is https, ssh and
  file; http/git are enabled only when the source itself uses them, with a warning.
  `GIT_SSH_COMMAND="ssh -oBatchMode=yes"` is set unless the user set one, and each git
  command has a 600s timeout.
- **Locking:** every mutating command takes the lock, `app pin` included, then compares a
  fingerprint of `apps/`, `state.json` and `stacks.json` with what it planned from (stale plan =
  refuse, nothing done). Stack fetches happen under the lock.
- **Temp files:** all atomic writes use `create_new` unique names, rename, and a parent-dir fsync.
- **Frontmatter edits** refuse files that contain a spaced or quoted variant of the key
  (`enabled :`, `"enabled":`), because stackr would edit a line YAML ignores. `yaml_quote`
  escapes every C0 control and DEL.

## Core apps: nix profile and npm

Owner direction: core apps install through Nix (`nix profile add nixpkgs#…`) or as
global npm packages, because both persist in containers and VMs when `/nix` and `$HOME`
are mounted. **Devbox is removed** (no core app, no `source: devbox`).

- **`source: nix`:** defaults use `nix --extra-experimental-features "nix-command flakes"
  profile add "nixpkgs#{package}"`, update = remove-by-regex then install, uninstall =
  `profile remove --regex`. `check` defaults to `nixhub:<package>` (latest from
  `search.devbox.sh` / `STACKR_NIXHUB_API`). Version defaults to the first PATH `exposes`
  `--version`. Pin skips update when current == pin; install always takes current nixpkgs
  (node keeps custom `nodejs_$v` install). No implicit env — the `nix` app's `nix.sh` puts
  `~/.nix-profile` on PATH.
- **Implicit dependencies:** a `source: nix` app depends on the `nix` app when it exists,
  so `stackr install jq` plans Nix then jq.
- **One rc edit for all of stackr: `$STACKR_DIR/env.sh`.** Apps declare the lines they need
  in new shells (`env:`). After each successful install, update or uninstall, stackr
  rewrites `env.sh` from the apps it installed, dependencies first, and drops an app's
  lines when it's uninstalled. `~/.bashrc` and `~/.profile` (plus `~/.bash_profile`/
  `~/.zshrc` if they exist) get one guarded line that sources it. Recipes never edit rc
  files; Nix installs with `--no-modify-profile`. Why `~/.profile` too: Debian's `.bashrc`
  returns early in non-interactive shells. The `nix` line also sets `$USER` when missing
  (Docker). Fish: companion `env.fish` imports new exports from `env.sh` via bash; one
  guarded line in `~/.config/fish/config.fish`.
- **`source: repo`:** git clone into `$STACKR_DIR/repos/<id>` (or `source.path`). URL from
  `source.url` or frontmatter `repo:`. Optional `ref` (defaults to `pin`). Use `setup:` for
  build/link steps after clone — not a second `install`.
- **`pre_install` / `setup` / `post_install`:** Install order is pre → install → setup →
  PATH/`env.sh` → post. Update runs update → setup → PATH (no pre/post). `setup` is for
  checkout builds (`npm install`); `post_install` sees refreshed PATH.
- **`exposes` ↔ `services`:** `exposes` is the typed **catalog** (often many entries).
  `services:` is the only place a long-running process is defined. Service-kind
  exposes are link-only (`{ kind: webui|api|openapi|mcp, service: id }`) and select
  what `stackr-services` starts/stops. PATH kinds are bare names or
  `{ kind: cli|gui, name }` (installed probe when present). Orphan `services:` get a
  synthesized expose (validate warning) for user/stack migration; core apps declare
  both sides. Bare YAML-boolish/`number` expose names are parse errors (quote them).
  See SPEC §1.1 / §4.2.1 / §6.4.
- **Service hooks:** `pre_start` / `post_start` / `pre_stop` / `post_stop` on app
  `services:` and host `service.yml`. `post_stop` is the after-stop hook (not `post_start`).
- **Core services:** `stackr services` always lists built-ins (`mcp-server` first) so
  CLI/agents share one Start/Stop path. **Both UIs put MCP on Settings only** (Services
  page lists app + standalone services; it hides `mcp-server`).
- **`post_install`:** a shell command run after a successful install, once `env.sh` and PATH
  are refreshed, so it sees what the install put on PATH. `node` uses it for the npm prefix
  instead of overriding its whole `install`.
- **Nix is single-user** on Linux (`nixos.org/nix/install --no-daemon`) so `/nix` + `$HOME`
  persist in containers without nix-daemon. macOS uses `--daemon`.
- **npm globals:** the `node` app (nixpkgs `nodejs_*`) runs `npm config set prefix ~/.npm-global`
  in `post_install` (only while the prefix is still in the read-only Nix store, so an
  existing prefix is kept). Global packages land in `~/.npm-global/lib/node_modules` and
  their commands in `~/.npm-global/bin`, which node's `env:` line puts on PATH.
- **rust → rustup + cargo:** `rustup` is a `source: nix` app (proxies); `cargo` is a script
  app depending on `rustup` that installs the stable toolchain. `cargo` catalogs PATH CLIs;
  installed requires PATH **and** successful `version` (SPEC §6.4). `ripgrep` is plain nix.
- **`RUSTUP_HOME` is `~/.rustup`.** The rustup app's `env:` pins that and appends
  `~/.cargo/bin`.
- **node defaults to LTS major attr `nodejs_26`.** `STACKR_NODE_VERSION` or a pin overrides
  it. The default moves when the next LTS line starts.
- **Recipe-change detection ignores pins.** Core sync compares resolved commands with the
  user's `pin` cleared; otherwise pinning any npm or nix app looked like a recipe change.

| Kind | Apps |
|---|---|
| nix (nixpkgs profile) | age, bun, cloudflared, deno, direnv, fd, ffmpeg, flatpak, gh, git, go, herdr, jq, just, mise, node (`nodejs_*`), python (`python313`), ripgrep, rustup, sops, uv, yq (`yq-go`) |
| appimage (typed; orca keeps sha512 in explicit install) | `orca` |
| script (official download + `stackr download` cache) | `cursor` (desktop AppImage/`.deb`/`.dmg` + agent CLI installer) |
| npm | claude-code, codex, gemini-cli, omniroute, openclaw, opencode, paperclip (`paperclipai`), pi, pi-pocket, pnpm |
| exceptions | nix (official script: bootstrap), brew (Homebrew official script; Linux home `--path` without root), docker / ollama / tailscale (official scripts, `sudo: true`), cargo (rustup toolchain), hermes (official script), orca (`source: appimage` + sha512 install override) |

**Removed from core** (owner trimmed the catalog; local copies under `$STACKR_DIR/apps`
are untouched — delete or keep as user apps):
- `fzf`, `lazygit`, `neovim`, `tmux` (were `source: nix`).

**Researched but not added** (no official source the owner can be confident in):
- `pi-durable`: `@earendil-works/pi-durable` is a runtime library with no CLI; `pi-pocket`
  bundles it.
- `grokbot`: only candidate is npm `grokbot` (samihalawa/grokbot, 1 star), an unofficial
  Grok CLI, not an xAI project.
- `openbot`: ambiguous. npm `openbot` has no repository. GitHub candidates: CopilotKit/OpenBot,
  nightly-labs/openbot, meetopenbot/openbot, ob-f/OpenBot (robotics). The owner should pick one.
