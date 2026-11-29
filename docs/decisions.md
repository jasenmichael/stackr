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
