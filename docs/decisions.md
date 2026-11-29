# Decisions

Choices the spec left open (§16), or places where the implementation departs from it.

## Open questions (§16)

1. **macOS in v1?** Supported in code (platform detection, `macos-*` platforms,
   release targets, `$SHELL` PATH refresh). CI tests Linux first, plus a macOS build/test job.
2. **Uninstalling apps stackr didn't install** requires `--force`. Without it, an explicitly
   named app is an error, and an app pulled in by `--cascade` is skipped with a note.
   `doctor --fix` never uninstalls these unless chosen at its prompt ("run uninstall anyway").
3. **Core-app list:** the §10.6 list (node via fnm, bun, rust, ripgrep, claude-code,
   devbox, nix). Every core app is user-level, with one exception:
   - devbox uses the `github-release` source into `~/.local/bin` instead of Jetify's
     script, which writes to `/usr/local/bin` through sudo.
   - nix is the only core app with `sudo: true`, because creating `/nix` needs root even for
     a single-user install. The owner approved this exception.
   - For `sudo: true` apps in a non-interactive run (`--yes` or no TTY), stackr runs
     `sudo -n true` before the step. If that fails, the step fails right away with
     "sudo needs a password … run `sudo -v` first" instead of hanging at a password prompt.
4. **Running as root:** stackr warns and continues.

## Implementation choices

- **YAML:** `serde-saphyr` (maintained, panic-free, deserialize-first). `serde_yaml` is
  archived. See `docs/verify-notes.md`.
- **Package names:** `stackr` is taken on both crates.io and npm, and `@stackr/cli` on npm.
  Crates: `stackr-core` (lib) and `stackr-cli` (installs a binary named `stackr`).
  npm package: `stackr-cli`. `cargo install stackr-cli --locked` is the cargo install command.
- **HTTP:** `ureq` (blocking, rustls) instead of `reqwest` + `tokio`. stackr's checks are a few
  small JSON GETs run on a thread pool, so an async runtime adds weight without benefit.
  The future `stackr serve` (axum) can call core from `spawn_blocking`. Tests use
  `wiremock` against the `RegistryClient` HTTP implementation.
- **Locking:** `std::fs::File::try_lock` (stable since Rust 1.89) instead of `fs4`/`fd-lock`.
- **Embedded assets live in the core crate** (`crates/stackr-core/{core-apps,skills}`), so
  `cargo publish` can include them. The root-level `core-apps/` and `skills/` from §10.1
  are symlinks to them.
- **Integration tests** live in `crates/stackr/tests/` (cargo needs them inside a package), not
  in the root `tests/` shown in §10.1.
- **`.core-version`** holds the version on line 1, followed by the ids of the core apps synced.
  The id list is how "core apps removed upstream" are detected.
- **`stackr skills install --dir <path>`:** `--dir` is a global flag (the stackr dir). For
  `skills install` alone it means the skills destination, as §7 specifies.
  `skills install` never touches the stackr dir.
- **Non-interactive confirmations:** a plan that needs confirmation and runs without a TTY or
  `--yes` exits 2 with "re-run with --yes". Multi-selects take their documented defaults.
- **Extra command:** `stackr app pin <id> <version>|--clear` exposes `set_pin` (§10.2) on the CLI.
- **Pin matching:** `current == pin` also counts as satisfied when the pin is a version
  prefix (`pin: "14"` matches `14.1.0`).
- **`state.json` records files** placed by `github-release` installs (`files`), so uninstall
  removes exactly those files.
- **Exit code 3** whenever any step failed or was skipped because a dependency failed.

## Stacks (M3b, docs/spec-stacks.md)

- **Tracking file:** `$STACKR_DIR/stacks.json` (machine-managed JSON, written atomically), not
  `apps/.stacks.yml`. Reasons: stackr never writes YAML (§3, §4.1); bookkeeping stays out of a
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
- **Release provenance:** dist now emits GitHub artifact attestations
  (`github-attestations = true`). **Follow-up, not done:** `stackr update stackr` does not yet
  verify them. Doing it in-binary needs a Sigstore bundle verifier (`sigstore-rs`, a large
  dependency tree with its own TUF root handling). The alternatives are shelling out to
  `gh attestation verify --repo jasenmichael/stackr` when `gh` exists, or minisign with a
  pinned public key, which needs a key-management decision from the owner. Until then
  self-update checks only the sha256 published in the same release: integrity, not authenticity.
- **Downloads** stream into a unique temp file while hashing, with a 15s connect, a 60s
  first-response and a 60s per-read idle timeout, and no overall cap. API calls keep the 60s
  global timeout.
- **Step timeout:** `step_timeout` (default `1h`, `0` = none) in `stackr.yml`, and `timeout:`
  per app. On timeout stackr kills the process group. A non-interactive step that gets stopped
  by SIGTTIN (reading the terminal) is killed and reported. Output reading stops 2s after the
  command exits, so daemons that keep the pipes open can't hang a run.
- **sudo:** the plan states that one cached ticket covers every step of the run. Interactive
  runs call `sudo -v` before the first sudo step and `sudo -k` at the end. Non-interactive runs
  require an existing ticket (`sudo -n true`) and never drop the user's own ticket.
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
