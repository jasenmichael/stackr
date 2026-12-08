# Spec: stackr-gui

The window is in `src/stackr-gui` (`cargo run --manifest-path src/Cargo.toml -p stackr-gui`). This file started as the M5+ draft SPEC §14 asked for. SPEC.md stays the source of truth for the CLI and for `stackr-core`. The CLI behavior this window depends on is shipped: the window sets `STACKR_SUDO_PASSWORD_STDIN=1`. When that is set, stdin is a FIFO, and a plan needs sudo, the CLI prints `sudo needed: <id>` on stderr, reads one password line, passes it to the system `sudo -S -v`, and continues that same run. An empty read falls through to the old non-interactive preflight. Without the variable a pipe is never a password.

Checked against crates.io and the Zed repo on 2026-11-28. The crate links crates.io `gpui` 0.2.2, not Zed `main`.

## Shared capability contract

**gui ≡ webui** abilities live in [spec-ui.md](spec-ui.md). This file is window mechanics
only (gpui, sudo FIFO, keys). Do not list fewer product capabilities here than spec-ui.

## Current window

`stackr-gui` finds `stackr` via `STACKR_BIN`, else a sibling of its own executable, else `stackr` on `PATH`. `--dir` is the only argument. With neither `WAYLAND_DISPLAY` nor `DISPLAY`, it exits 1. When `WAYLAND_DISPLAY` is set, gpui uses Wayland. On start it installs a user `.desktop` + hicolor icons (`app_id` / `StartupWMClass` = `stackr-gui`) from embedded `assets/icon` art (same file as the webui favicon).

The window does not link `stackr-core` and does not run `sudo`. Confirm happens in the window. The command it then starts includes `--yes`, because the GUI stdin is a pipe and the CLI will not prompt there. Enable, disable, install, uninstall, and update first run the same command with `--dry-run --json` and show that plan. Enter runs it. Escape cancels. Run is not offered while the plan is loading. When the dry run itself fails, the page shows that error in red with only **Back**, and Enter does nothing. Check has no plan. A running command replaces the page with its output and follows the latest line. The view shows `Step n of m: <action> <app>` from the CLI's `==>` lines (m is the step count from the accepted plan), a progress bar, and the elapsed time. The sudo password field is in that view. When the process exits, the app list and doctor reload, and the view stays up as Done or Failed: the CLI's `n ok, n failed, n skipped` line, each `<app>: <action> failed` line, and **Open log** for the `log:` path. A nonzero exit or a failed step is Failed. Done or Escape returns to the page. **Show output** in the footer reopens the last run.

**Stop** (while a run is up) stops stackr and everything it started. Steps run in their own process group, so the window freezes stackr with SIGSTOP (it cannot start the next step), walks `/proc` for every descendant, sends SIGTERM to each and to its process group, SIGKILLs stackr, then SIGKILLs anything still alive after 1.5 s. Signals go through `kill(1)`, so the GUI adds no dependency. The CLI's lock is an flock and goes with the process. The run shows as Stopped, naming the step that was interrupted, which may be half done. A step already running as root under sudo cannot be signalled by the user's `kill`.

Pages:

- **Dashboard.** Same elements and order as webui: **Versions** (Refresh versions / Update all / Reload) → metric tiles **Apps**, **Enabled**, **Installed**, **Missing**, **Updates**, **Doctor**, **Services up** → attention list. **Needs attention** = enabled but not installed, or a broken app file (status footer says that in plain words). A count opens the matching page or Apps filter. Updates clears search and category. Doctor opens Doctor; Services up opens Services. **Refresh versions** is `stackr check --refresh`. **Update all** is `stackr update --refresh --yes`. **Reload** re-fetches list / doctor / services. **Install missing** is `stackr install --yes` with no ids. Each attention row has Install for that one id when applicable. An invalid file has no Install button. The row itself opens the app card.
- **Apps.** Same chrome as webui ([spec-ui.md](spec-ui.md)): header search + Refresh; filter bar stays put (status chips, Refresh versions, Update all, Category, Sort, Stack); card list scrolls. Filters: All, Installed, Enabled, Off, Updates, Pinned, plus category, plus Stack (core, each external stack, or Yours for apps no stack owns, from `stack list --json`). Pinned is any app with a non-empty pin. Sort by name, status, or version. Search matches id, label, and description. A card shows the description, the first validation error in red, "not this platform" in turquoise when `platform_ok` is false, and the primary actions that apply (Config always; Enable/Disable/Install/…). An installed app can **Reinstall** (`stackr install <id> --force --yes`) after the plan. An app that is not installed does not. An invalid file or one for another platform offers only Config, Disable, and Uninstall. Purge appears only when the app's `stackr info --json` has a purge command; the window learns that in the background, one `stackr info` per enabled or installed app. The dashboard uses that same error for an invalid file, and the platform line when the file is valid but not for this OS. A pin that matches the installed version (or is a prefix of it, such as `1.8` for `1.8.2`) is labeled and is not an update. **Pin current** runs `stackr app pin <id> <version>` for the installed version. **Unpin** runs `stackr app pin <id> --clear`. Config expands `stackr info --json` and adds Validate, Enable+install (when off and runnable), Diff core, Reset from core, Open recipe, User config form (cwd/env/service overrides; Open in editor optional), plus a version field. Enter or **Pin version** runs `stackr app pin <id> <typed>`. A blank value, whitespace, or a leading `-` is ignored. Pin waits for confirm; there is no dry-run plan; the page says the pin line will change. Typing does nothing while that page is up. **Open recipe** and optional **Open in editor** (user config / standalone service.yml) use the editor in `$XDG_CONFIG_HOME/stackr-gui/settings.json` (or `~/.config/stackr-gui/settings.json`). Blank uses `$VISUAL`, then `$EDITOR`, then `cursor`, `code`, `cosmic-edit`, `xdg-open`, then `vi`. Primary edits are in-window forms.
- **Setup.** SPEC §7.1 on one page. The apps setup offers (valid and for this platform), grouped by category, with All and None per group. The selection starts as the enabled apps and is kept across list reloads once edited; **Reset** puts it back. A summary shows what will be enabled, disabled, and uninstalled. Each app that will be uninstalled gets an "also purge" chip when its `stackr info --json` has a purge command; none is pre-selected. **Review plan** runs `stackr setup --apps <ids> [--purge <ids>] --dry-run --json` and shows the plan (dependencies added, installs for enabled apps that are missing), then Enter runs it with `--yes`.
- **Stacks.** `stackr stack list --json`: core first, then each external stack with its source, ref, subdir, commit, last sync, and its app ids (an id opens that card). **Add a stack** takes a directory or git URL, optional ref, subdir, and name, Enable (none, stack default, all), Install them (only with Enable), and On conflict (refuse, keep, replace). A value that starts with `-` is refused. Enter or **Preview add** shows `stack add … --dry-run --json` as new, changed, unchanged, collisions, and gone-upstream lines, plus what `--enable` / `--install` will do after the copy. **Sync** is `stack sync <name> --yes` (changed apps are kept). **Sync, replace changed** adds `--replace-all`. **Remove** is `stack remove <name> --yes`, and **Remove and delete its app files** adds `--purge-files`. **Sync all** is `stack sync --yes` (external stacks). Each shows its dry run first.
- **Services.** `stackr services list` (TSV `id\\tstatus\\tkind`) for app (`app/svc`) and standalone (`$STACKR_DIR/services`). The page **hides** core `mcp-server` (MCP lives on Settings). **Start** / **Stop** confirm then run `stackr services start|stop <id>` (no dry-run plan). Standalone Config is the in-window form (Save / Cancel / Delete; Open in editor optional); app rows open User config on Apps. **Add service** is draft → Save. Badge on the nav is the running count. Ctrl+5.
- **Doctor.** One issue per row from `stackr doctor --json`, with the kind and the `stackr` argv the button will run. **Show app** opens that card. Forget-record has no standalone command, so it stays text. Ctrl+6.
- **Settings.** The resolved directory; **edit/save stackr.yml** (form fields + Save; Open in editor optional); **edit/save mcp-server.yml** (host/port) with **Start/Stop mcp-server**; skills list/add/remove/update/sync; **config path inventory** (Open/Create); preferred editor (desktop-only); stackr CLI Check/Update. **Check stackr** is `stackr check stackr`. **Update stackr** is `stackr update stackr --yes`. That release does not replace `stackr-gui`. Apps **User config** form (`config/apps/<id>.yml`, Open in editor optional). Services **Add service** / standalone Config form (`service.yml`, Open in editor optional). MCP on Settings only. Ctrl+7. Matches the web UI settings surfaces ([spec-ui.md](spec-ui.md)).

Until the first `stackr list --json` answers, the dashboard and Apps say "Loading apps…". When it fails, both show the error, the binary the window runs, and **Retry**; the metrics are hidden, so the window never reports zero apps it did not see. An empty `apps/` says so on Apps.

The sidebar shows the brand mark (sync `RenderImage` from embedded `stackr-48.png`) and a panel-layout toggle at the top, then Dashboard → Apps → Setup → Stacks → Services → Doctor with SVG icons. **Settings** (cog) and **GitHub** sit in the footer (GitHub opens the repo), then the path from `stackr dir` (resolved, not created) and the app counts line. Drag the thin edge strip to resize (must not cover nav hit targets). Width ≤ 148px is icon rail (centered); drag release snaps ≤148 → 56 or 148–180 → default. The Apps badge opens Apps on Updates. The Services badge is the running count. The Doctor badge is the issue total. Expanded app Config includes Validate, Enable+install (when applicable), Diff core, Reset from core, Open recipe, User config form (+ Open in editor). Services host Config form is editable on Services (Field::HostSvc). Keys only edit a text field that is on screen (search and the pin / user-config / host-service fields on Apps/Services, the Add form on Stacks, stackr.yml / mcp / preferred-editor fields on Settings, the sudo password), so typing on Dashboard, Setup, or Doctor does nothing. Ctrl+1 … 7 open Dashboard, Apps, Setup, Stacks, Services, Doctor, Settings. Ctrl+F opens Apps with search focused. Ctrl+R reloads the list (and stacks/services). Tab and Shift+Tab move between the page's fields. Escape on search clears it. Settings lists the keys. Below 960 px wide the sidebar, search box, and metrics narrow and the header wraps; the window cannot be made smaller than 640 × 440. Ctrl+V pastes one clipboard line into the focused field. Ctrl+W deletes a word. Ctrl+U clears it. Those keys do nothing while a plan is on screen. The password field appears only after `sudo needed:`. The password is not stored and not written to the log.

`libc` is pinned to `0.2.189` because gpui 0.2.2's xattr names `ENOATTR`, which later libc dropped. The release uploads a glibc `stackr-gui` archive next to the musl CLI archives. `stackr gui` downloads that archive. `scripts/install-gui.sh` is only the from-source build.

## Capability note

One binary, one spec. Three jobs share the same confirm-then-`execute` path, so splitting them into separate specs would copy that contract:

| Slice | What a tester can verify on its own | Needs |
|---|---|---|
| shell | Open the user's stackr dir, list apps, enable or disable after confirm | — |
| progress | Install, update, and uninstall stream `Event`s into the window | shell's confirm path |
| doctor | List `Issue`s, apply a `FixChoice`, reuse confirm and progress | shell, and progress when the fix is a `Plan` |

Build and review in that order. Do not write a second spec for each row.

## Objective

`stackr-gui` is a Linux desktop window for Jasen, who already uses the `stackr` CLI. The window runs that CLI. It does not link `stackr-core` and it does not install anything itself. The web UI runs the same CLI the same way. Success is the window doing the everyday jobs: list, enable, disable, install, update, uninstall, and doctor, by starting `stackr` and showing its output.

The reserved app id `gui` stays reserved (`app::RESERVED_IDS`). The GUI is a frontend, not an app file.

Out of this window: webui/mcp/services packages (SPEC §12b / §13), macOS window builds, new install recipes, replacing the `stackr-gui` binary (`stackr update stackr` replaces the CLI only; run `stackr gui` again for the window), skills, and app authoring (`app new` / `edit` / `validate`).

## Tech Stack

- Rust workspace already at edition 2024, `rust-version` 1.89, license `GPL-3.0-only`. Crate `stackr-gui`, binary `stackr-gui`, published to crates.io at the workspace version (dist does not build it; the release's `build-packages` job does). Path: `src/stackr-gui`. It depends on `gpui`, `anyhow`, `serde`, and `serde_json`. It does not depend on `stackr-core`. It finds `stackr` via `STACKR_BIN`, else a sibling of its executable, else `stackr` on `PATH`.
- Errors: `anyhow` in this binary, `thiserror` stays in core. Same split as `src/stackr`.
- UI toolkit: crates.io crate `gpui` **0.2.2** (published 2025-10-22, crate index `updated_at` 2026-10-30, `max_version` 0.2.2). Apache-2.0. Homepage <https://gpui.rs>. Repository <https://github.com/zed-industries/zed>.
- `gpui` 0.2.2 default features, from the crates.io API: `font-kit`, `wayland`, `x11`, `windows-manifest`. Linux windowing is in the default feature set. `rust_version` on that release is `null`. Edition is 2024.
- Constraint that matters, quoted from the 0.2.2 README on <https://crates.io/crates/gpui> (fetched 2026-11-28):

  > GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions. You'll also need to use the latest version of stable Rust and be on macOS or Linux.

  Linking shape in that README and on <https://gpui.rs>: `gpui = { version = "*" }` (this draft pins `0.2.2` instead of `*`), then `Application::new()`, `Application::run()`, and `App::open_window()` for the root view. This draft does not copy the homepage example's `unwrap()`.

- Linux compositor selection in the published crate (`docs.rs` source for `gpui` 0.2.2 `platform.rs`): if `WAYLAND_DISPLAY` is set, Wayland; else if `DISPLAY` is set, X11; else headless. A window needs a real Wayland or X11 session. macOS is also a supported gpui target. Nothing in these sources says a Linux-only binary is impossible, so macOS stays a non-goal for this slice.
- Zed `main` has already moved. <https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md> (fetched 2026-11-28) still says pre-1.0 and breaking changes, and tells apps to add `gpui_platform` with features `wayland` and `x11`, then call `gpui_platform::application()`. <https://crates.io/api/v1/crates/gpui_platform> returned 404 on the same day. This draft links the published 0.2.2 crate, not Zed `main`.
- Docs are thin. The crates.io metadata `documentation` field is `null`. Both READMEs say the practical guide is the Zed source (and Discord). `gpui.rs` has a hello-world and a short link list, and it does not name a version. Do not treat the search hit `gpui-ce` / `gpui_ce_platform` as this dependency. That is a different crate.
- The GUI does not add `inquire`, `axum`, or a webview. It does not depend on `stackr-core`.

### What the GUI runs

The GUI and the web UI are frontends. Each starts the `stackr` binary and talks to it on stdin and stdout. Neither links `stackr-core`. Neither runs `sudo` itself.

List, enable, disable, install, update, uninstall, and doctor are the same CLI commands a person would type, including `--json` where the CLI already prints it. The window shows that output. Confirm still happens in the UI before it starts the command.

Sudo, for both UIs:

- In a terminal, `stackr` runs `sudo -v` and sudo asks there. That stays as it is.
- When the front end sets `STACKR_SUDO_PASSWORD_STDIN=1`, stdin is a FIFO, and a step needs sudo, the CLI writes `sudo needed: <id>` on stderr, then reads one line from stdin. That line is the password. The CLI passes it to the system `sudo -S -v` and continues the same run. It does not start a second install. An empty read falls through to the non-interactive preflight. The window sets the variable on the command it runs.
- The UI shows a password field when it sees `sudo needed:`. It writes the password and a newline to the CLI's stdin. The web UI does the same: the page collects it, the server writes it to the CLI process.
- A wrong password fails that step. The password is not stored and not written to the log.
- Apps that do not declare `sudo: true` never produce that line. The handshake is shipped. Stdin must be a FIFO (`stdin_is_pipe`). An empty read falls through to the non-interactive preflight. A terminal is unchanged.

## Commands

```sh
cargo build --manifest-path src/Cargo.toml -p stackr-gui
cargo run --manifest-path src/Cargo.toml -p stackr-gui
cargo run --manifest-path src/Cargo.toml -p stackr-gui -- --dir /path/to/stackr-dir
cargo test --manifest-path src/Cargo.toml -p stackr-gui
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- --dir "$(mktemp -d)" app validate
```

`--dir` is the only argument. It is the same flag the CLI already understands. The window has no `--json`, `--yes`, or `--dry-run` of its own. Closing the plan without accepting starts nothing.

The crate is a workspace member. `cargo test` and clippy stay free of a display server and of the network.

## Project Structure

```
src/Cargo.toml                     # workspace (member stackr-gui)
src/stackr-gui/
  Cargo.toml                       # bin stackr-gui, gpui 0.2.2, no stackr-core
  build.rs                         # Linux: link the versioned libxkbcommon sonames
  src/main.rs                      # gpui window, CLI processes, --dir
  src/present.rs                   # CLI JSON to rows; unit tests, no window
.agents/docs/spec-gui.md            # this file
```

`src/stackr-core` stays as it is. The CLI adds `stackr dir`, which prints the resolved directory (§2.2) and does not create it, so the window can show the path without a first-run sync. Prompts, colors, and gpui views live only in `src/stackr-gui`. Core still returns `Plan`s and reports and still streams through `EventSink`.

`present.rs` owns no gpui types and no `Stackr`. That is what `cargo test` covers without a window.

## Code Style

Match the CLI binary. `rustfmt`. Clippy `-D warnings`. No `unwrap` or `expect` outside tests. Do not re-serialize app YAML. Enabled and pin edits happen only inside core (`set_enabled` / `set_pin` via `execute` or `forget_record` / core sync). One run at a time: while a command is running, the window will not start another. It says to wait.

```rust
// Confirm happens before this. Cancel never reaches it.
// The window starts the CLI. A `sudo needed:` line is the only time it writes to stdin.
fn sudo_reply(child_stdin: &mut impl std::io::Write, password: &str) -> anyhow::Result<()> {
    writeln!(child_stdin, "{password}")?;
    Ok(())
}
```

The snippet is the stdin reply, not a widget tree. Window bootstrap is published gpui 0.2.2: `Application::new().run`, then `open_window`.

## Testing Strategy

- Framework: Rust `#[test]`, same rules as the rest of the workspace. Temp `HOME`, fixture apps whose commands do not touch the network, no real installers.
- Presenter tests parse `sudo needed:` and assert the id. They do not open a window. The password field is drawn when that line arrives on stderr.
- A CLI test in `m1_lifecycle` runs `stackr install` with a piped stdin against a fixture app marked `sudo: true`. Without `STACKR_SUDO_PASSWORD_STDIN=1` it does not print `sudo needed:` and does not pass `-S` to sudo. With the variable set, stderr contains `sudo needed:`, stdout stays JSON, and the password is not in the log. Debug builds use `STACKR_TEST_SUDO` instead of the system sudo. No real sudo password and no real installer.
- `cargo test` and clippy must pass with no `DISPLAY` and no `WAYLAND_DISPLAY`. Do not depend on gpui `test-support` for the default suite until someone proves that feature works headless for this crate. The published README points that macro at Zed's own tests and says docs are incomplete.
- One manual check, on a Linux session where `WAYLAND_DISPLAY` or `DISPLAY` is set: `cargo run --manifest-path src/Cargo.toml -p stackr-gui` opens a window, the list matches `stackr list` for that dir, and one fixture or already-enabled app streams step output while it runs. Record the session type (Wayland or X11) in the PR.
- Coverage bar: every success criterion below has either an automated test or that manual window check. No percentage gate.

## Boundaries

- Always: run the `stackr` CLI for list, enable, disable, install, update, uninstall, and doctor. Show the plan and wait for confirm before starting the command. On `sudo needed:`, ask in the UI and write the password to that process's stdin. Leave `enabled: false` on embedded core apps. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` before a commit of GUI work.
- Ask first: any change to `stackr-core`'s public API, exporting core test helpers, raising the workspace `rust-version`, pinning gpui to a git rev or to Zed `main`, macOS work, putting `stackr-gui` in the musl dist archives, or a dependency other than `gpui` 0.2.2, `anyhow`, `serde`, and `serde_json`.
- Never: link `stackr-core` from the GUI or the web UI. Run `sudo` in the UI. Store the password. Re-serialize app YAML in the GUI. Add install recipes. Treat `gpui-ce` as `gpui`. The window described above is already in the repo. Further GUI behavior still gets written here before it is built.

## Success Criteria

1. `cargo build --manifest-path src/Cargo.toml -p stackr-gui` produces `stackr-gui` on Linux against crates.io `gpui` 0.2.2 with its default features.
2. On a Linux desktop with `WAYLAND_DISPLAY` or `DISPLAY` set, that binary opens one window. With neither variable set, the process must not pretend a window opened; exiting with a clear error is enough.
3. The window lists the apps `stackr list --json` returns for the resolved dir. The manual check agrees with `stackr list` on the same dir.
4. Enable, disable, install, uninstall, and update show the CLI's plan and do nothing until the user accepts. Accept starts that `stackr` command. Cancel does not start it.
5. Install, update, and uninstall stream the CLI's output into the window in order.
6. Doctor shows `stackr doctor` output. A chosen fix starts the matching `stackr` command only after confirm.
7. When the CLI writes `sudo needed: <id>`, the GUI and the web UI show a password field and write the password to that process's stdin. The same CLI process continues. A plan that needs no sudo never shows the field. The password is not stored.
8. The GUI and the web UI do not link `stackr-core` and do not run `sudo` themselves.
9. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` pass. `stackr app validate` still passes for every core app. Embedded core apps stay `enabled: false`.
10. The crate is not inside the musl CLI archive. The release uploads `stackr-gui-<arch>-unknown-linux-gnu.tar.gz` beside it. `stackr gui` downloads that file.

## Decided

No open product questions. The success criteria above are the choices.

- The toolkit is the published `gpui` crate, version 0.2.2. Not a checkout of Zed.
- Build with the latest stable Rust and its cargo. As of 2026-11-28 that is 1.100.1. Rust has no LTS channel. The workspace minimum stays 1.89.
- Linux package names are written down only after a compile asks for them.
- The window shows the app list. The Setup page is the setup wizard (SPEC §7.1) as one page; it runs `stackr setup --apps … --purge … --yes` after the plan.
- The GUI and the web UI run the `stackr` CLI. A sudo password goes from the UI to that process's stdin, and the same install continues.
- Doctor shows `stackr doctor` and starts the matching CLI command.
- A GUI installer is out of this slice. It stays on the roadmap.
