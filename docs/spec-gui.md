# Spec: stackr-gui

DRAFT. Not approved. This is the M5+ GUI spec SPEC §14 asked for. It does not change v1 CLI behavior. SPEC.md stays the source of truth for the CLI and for `stackr-core`.

Checked against crates.io and the Zed repo on 2026-11-28. No local `gpui` build was run for this draft.

## Capability note

One binary, one spec. Three jobs share the same confirm-then-`execute` path, so splitting them into separate specs would copy that contract:

| Slice | What a tester can verify on its own | Needs |
|---|---|---|
| shell | Open the user's stackr dir, list apps, enable or disable after confirm | — |
| progress | Install, update, and uninstall stream `Event`s into the window | shell's confirm path |
| doctor | List `Issue`s, apply a `FixChoice`, reuse confirm and progress | shell, and progress when the fix is a `Plan` |

Build and review in that order. Do not write a second spec for each row.

## Objective

`stackr-gui` is a Linux desktop window for Jasen, who already uses the `stackr` CLI. It drives the same library the CLI drives. Success is that window performing the CLI's everyday jobs: list apps, enable or disable them, install, update, and uninstall them with live progress, and run doctor. It is not a new package manager, not a web UI, and not `stackr serve`.

The reserved app id `gui` stays reserved (`app::RESERVED_IDS`). The GUI is a frontend, not an app file.

Out of this draft: `stackr serve` and the web UI (SPEC §13.1), companion installers (SPEC §13.3), macOS, new install recipes, a sudo password dialog, the setup wizard, self-update of the `stackr` binary, stacks, skills, and app authoring (`app new` / `edit` / `validate`).

## Tech Stack

- Rust workspace already at edition 2024, `rust-version` 1.89, license `MIT OR Apache-2.0`. Crate `stackr-gui`, binary `stackr-gui`, `publish = false`, depending on `stackr-core` 0.1.0 (path).
- Errors: `anyhow` in this binary, `thiserror` stays in core. Same split as `crates/stackr`.
- UI toolkit: crates.io crate `gpui` **0.2.2** (published 2025-10-22, crate index `updated_at` 2026-10-30, `max_version` 0.2.2). Apache-2.0. Homepage <https://gpui.rs>. Repository <https://github.com/zed-industries/zed>.
- `gpui` 0.2.2 default features, from the crates.io API: `font-kit`, `wayland`, `x11`, `windows-manifest`. Linux windowing is in the default feature set. `rust_version` on that release is `null`. Edition is 2024.
- Constraint that matters, quoted from the 0.2.2 README on <https://crates.io/crates/gpui> (fetched 2026-11-28):

  > GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions. You'll also need to use the latest version of stable Rust and be on macOS or Linux.

  Linking shape in that README and on <https://gpui.rs>: `gpui = { version = "*" }` (this draft pins `0.2.2` instead of `*`), then `Application::new()`, `Application::run()`, and `App::open_window()` for the root view. This draft does not copy the homepage example's `unwrap()`.

- Linux compositor selection in the published crate (`docs.rs` source for `gpui` 0.2.2 `platform.rs`): if `WAYLAND_DISPLAY` is set, Wayland; else if `DISPLAY` is set, X11; else headless. A window needs a real Wayland or X11 session. macOS is also a supported gpui target. Nothing in these sources says a Linux-only binary is impossible, so macOS stays a non-goal for this slice.
- Zed `main` has already moved. <https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md> (fetched 2026-11-28) still says pre-1.0 and breaking changes, and tells apps to add `gpui_platform` with features `wayland` and `x11`, then call `gpui_platform::application()`. <https://crates.io/api/v1/crates/gpui_platform> returned 404 on the same day. This draft links the published 0.2.2 crate, not Zed `main`.
- Docs are thin. The crates.io metadata `documentation` field is `null`. Both READMEs say the practical guide is the Zed source (and Discord). `gpui.rs` has a hello-world and a short link list, and it does not name a version. Do not treat the search hit `gpui-ce` / `gpui_ce_platform` as this dependency. That is a different crate.
- The GUI does not add `inquire`, `axum`, or a webview. It does not spawn the `stackr` binary for the jobs in this spec.

### What the GUI calls

These types and methods already exist. This spec does not add core APIs.

- Directory: `dirs::DirInputs::from_env` and `dirs::resolve_stackr_dir` (flag, then `STACKR_DIR`, then the exe `.env`, then `~/.stackr`). `Stackr::open`.
- List: `Stackr::status` → `AppStatus` (id, label, description, category, enabled, installed, installed_by_stackr, version, pin, latest from cache, platform_ok, valid, errors, notes). `Stackr::ids` for the full set. Empty ids means all apps.
- Enable / disable: `plan_enable`, `plan_disable(ids, cascade)`. Enable-and-install and install use `plan_install` with `planner::InstallOpts` (`force`). Uninstall uses `plan_uninstall` with `planner::UninstallOpts` (`purge`, `cascade`, `force`).
- Update: `Stackr::check(ids, refresh)` → `check::CheckResult`. Offer rows where `CheckResult::has_update()` is true. Build the plan with `plan_update(selected, ignore_pin)`.
- Run: after confirm, `Stackr::lock_checked`, then `Stackr::execute(plan, lock, sink, opts)` with `exec::ExecOpts`. The sink implements `events::EventSink`. Variants already on `events::Event`: `StepStarted`, `Output`, `PathRefreshed`, `StepFinished`, `Warning`, `PlanFinished`. The report is `plan::RunReport`.
- `execute` is synchronous and invokes the sink on the caller thread. Call it off the gpui UI thread. `status`, `check`, and `doctor` block on probes too; same rule.
- Doctor: `Stackr::doctor` → `(Vec<Issue>, Option<String>)` for the path-refresh warning. Each `Issue` has `message`, `kind` (`IssueKind`), and `choices` (`FixChoice`, labels from `FixChoice::label`). `Stackr::fix_plan` → `Fix` (`Plan`, `ForgetRecord`, `CoreSync`, `Nothing`). `ForgetRecord` calls `Stackr::forget_record`. `CoreSync` calls `core_sync_preview` and `apply_core_sync` with `coresync::CoreSyncChoices`. If `CoreSyncOutcome.recipe_changed` is non-empty, a separate confirm may run `plan_reinstall_after_replace`.
- Plans: `plan::Plan` (`enable`, `disable`, `steps`, `notes`, `sudo_apps`, `is_empty`). Steps use `Action` (`Install`, `Update`, `Uninstall`, `Purge`). The GUI renders these fields. It does not build its own install order.
- `runner` stays inside core. The GUI does not call `runner::run_streaming` or shell out. `registry` is reached through `Stackr` (`status`, `app`, `validation_errors`), not by reimplementing load or probe.

`Plan.sudo_apps` is the only sudo surface. Core already runs `sudo -v` / `sudo -k` when it executes a plan. This slice does not add a password field. `ExecOpts.interactive` is `false` (no terminal stdin). The confirm screen shows the same fact the CLI states for a non-interactive run: a cached sudo ticket has to exist before the run, and that ticket covers every later step.

## Commands

```sh
cargo build -p stackr-gui
cargo run -p stackr-gui
cargo run -p stackr-gui -- --dir /path/to/stackr-dir
cargo test -p stackr-gui
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -q -- --dir "$(mktemp -d)" app validate
```

`--dir` is the only new process argument in this slice. It is the same flag `dirs::DirInputs` already understands. There is no `--json`, `--yes`, or `--dry-run`. Closing the confirm view without accepting is the dry run: nothing is locked and nothing is written.

The workspace `cargo test` and clippy invocations gain this crate once it is a member. They stay free of a display server and of the network.

## Project Structure

```
Cargo.toml                         # add member crates/stackr-gui
crates/stackr-gui/
  Cargo.toml                       # bin stackr-gui, depends on stackr-core + gpui 0.2.2
  src/main.rs                      # gpui Application::run, window, --dir
  src/session.rs                   # background calls into Stackr; EventSink bridge
  src/present.rs                   # pure mapping of AppStatus, Plan, Event, Issue to rows
  tests/                           # temp HOME, fixture apps, no display, no network
docs/spec-gui.md                   # this draft
```

`crates/stackr-core` and `crates/stackr` stay as they are unless a later, approved change has to extend core. Prompts, colors, and gpui views live only in `crates/stackr-gui`. Core still returns `Plan`s and reports and still streams through `EventSink`.

`present.rs` owns no gpui types and no `Stackr`. That is what `cargo test` covers without a window.

## Code Style

Match the CLI binary. `rustfmt`. Clippy `-D warnings`. No `unwrap` or `expect` outside tests. Do not re-serialize app YAML. Enabled and pin edits happen only inside core (`set_enabled` / `set_pin` via `execute` or `forget_record` / core sync). One run at a time: the window refuses a second `execute` while the lock is held, and it surfaces lock errors as text.

```rust
// Confirm happens before this. Cancel never reaches it.
// execute() blocks and calls the sink on this thread, so this runs off the UI thread.
fn run_confirmed(sx: &mut stackr_core::Stackr, plan: &stackr_core::plan::Plan) -> anyhow::Result<stackr_core::plan::RunReport> {
    let lock = sx.lock_checked()?;
    let mut sink = ChannelSink::new();
    let opts = stackr_core::exec::ExecOpts {
        interactive: false,
        label: "gui".into(),
    };
    Ok(sx.execute(plan, &lock, &mut sink, &opts)?)
}
```

`ChannelSink` is GUI code: it implements `EventSink` and sends `events::Event` values to the window. The snippet is the boundary, not a widget tree. Window bootstrap follows published gpui 0.2.2: `Application::new().run`, then `open_window`. Exact view types get checked against that crate when implementation starts; this draft does not invent a widget API past what the README and <https://gpui.rs> show.

## Testing Strategy

- Framework: Rust `#[test]`, same rules as the rest of the workspace. Temp `HOME`, fixture apps whose commands do not touch the network, no real installers.
- `present` tests feed `AppStatus`, `Plan`, `Event`, and `Issue` values and assert the rows. They do not open a window.
- Session tests call `Stackr::open` on a fixture dir, build a plan, confirm in the test (no UI), `execute` with a sink, and assert `Output` lines arrived before `PlanFinished`, enable/disable left every other frontmatter line byte-identical, and cancel-before-lock left the dir unchanged.
- Doctor tests cover one of each `Fix` variant the fixture can produce: a `Plan`, `ForgetRecord`, and `Nothing`. `CoreSync` uses the fixture core-sync files already used by core tests, through the public preview/apply methods, without a display.
- `cargo test` and clippy must pass with no `DISPLAY` and no `WAYLAND_DISPLAY`. Do not depend on gpui `test-support` for the default suite until someone proves that feature works headless for this crate. The published README points that macro at Zed's own tests and says docs are incomplete.
- One manual check, on a Linux session where `WAYLAND_DISPLAY` or `DISPLAY` is set: `cargo run -p stackr-gui` opens a window, the list matches `stackr list` for that dir, and one fixture or already-enabled app streams step output while it runs. Record the session type (Wayland or X11) in the PR.
- Coverage bar: every success criterion below has either an automated test or that manual window check. No percentage gate.

## Boundaries

- Always: call `stackr-core` in-process for list, enable, disable, install, update, uninstall, and doctor. Show the `Plan` and wait for an explicit confirm before `lock_checked`. Render `Event`s as they arrive. Keep gpui and every prompt out of core. Leave `enabled: false` on embedded core apps. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` before a commit of GUI work.
- Ask first: any change to `stackr-core`'s public API, exporting core test helpers, raising the workspace `rust-version`, pinning gpui to a git rev or to Zed `main`, adding Linux package names to the README, macOS work, putting `stackr-gui` in the musl dist archives or `scripts/install-gui.sh`, a sudo password UI, or a dependency other than `gpui` 0.2.2 and `anyhow`.
- Never: shell out to the `stackr` binary for the jobs in this spec. Require `stackr serve`. Re-serialize app YAML in the GUI. Add install recipes. Implement from this draft before it is approved. Treat `gpui-ce` as `gpui`.

## Success Criteria

1. `cargo build -p stackr-gui` produces `stackr-gui` on Linux against crates.io `gpui` 0.2.2 with its default features.
2. On a Linux desktop with `WAYLAND_DISPLAY` or `DISPLAY` set, that binary opens one window. With neither variable set, the process must not pretend a window opened; exiting with a clear error is enough.
3. The window lists every app `Stackr::status(&[])` returns for the resolved dir. Each row shows id, label, enabled, installed, version, pin, cached latest, and notes (`platform n/a`, `invalid`). A presenter test asserts those fields. The manual check agrees with `stackr list` on the same dir.
4. Enable, disable, install, uninstall, and update each show the `Plan` (`notes`, `steps` with action and reason, `sudo_apps`) and do nothing until the user accepts. Accept then runs `execute`. A presenter or session test shows a rejected plan leaves files and `state.json` unchanged.
5. Enable uses `plan_enable` (enabled lines only, plus the existing "not installed" note in the window). Enable-and-install and install use `plan_install`. Disable uses `plan_disable`. Disable-and-uninstall and uninstall use `plan_uninstall`. Purge, cascade, and force are visible on the confirm screen and map to `UninstallOpts` / `InstallOpts`. They are off unless the user turns them on.
6. Update calls `check` with `refresh: true`, lists `CheckResult` rows, defaults the selection to `has_update()`, and plans with `plan_update` and `ignore_pin: false`. An "ignore pin" control on that confirm screen is the only way to pass `true`. Pinned behavior stays whatever core already does.
7. During `execute`, each `Output` line is visible in the window before `PlanFinished`. The summary shows `RunReport` counts for ok, failed, and skipped, plus `log_file` when core set one. A session test records that order on a fixture app.
8. Doctor lists each `Issue.message` and each `FixChoice::label`. The path-refresh warning from `Stackr::doctor` is visible when present. Choosing a choice calls `fix_plan`. A `Plan` reuses criteria 4 and 7. `ForgetRecord` calls `forget_record` only after confirm. `CoreSync` shows `CoreSyncReport` (new, changed, `removed_upstream`, `owned_by_stack`) and applies only the replace set the user picked. `recipe_changed` asks separately before `plan_reinstall_after_replace`. `Nothing` and `Leave` change nothing.
9. If `sudo_apps` is non-empty, the confirm screen shows those ids and states that this run will not prompt for a password. There is no password widget. `ExecOpts.interactive` is false.
10. The GUI process does not spawn `stackr` for these jobs. A test can assert the session type has no `std::process::Command` program named `stackr`.
11. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` pass. `stackr app validate` still passes for every core app. Embedded core apps stay `enabled: false`.
12. The crate is not in the musl release archives and there is no `scripts/install-gui.sh` in this slice.

## Open Questions

Human answers these before any plan.

1. Pin crates.io `gpui` 0.2.2, as this draft does, or a Zed git revision? Published 0.2.2 uses `Application::new`. Zed `main` documents `gpui_platform`, and that crate is not on crates.io. No local compile of 0.2.2 was run here.
2. `gpui` 0.2.2 has `rust_version = null` and the README requires "the latest version of stable Rust." The workspace is 1.89. Keep 1.89 until a build fails, or raise only the GUI crate's `rust-version`?
3. The 0.2.2 README lists macOS/Xcode setup and does not list Linux system packages. `gpui.rs` does not either. Which distro packages should the first build doc, after the compiler names them? Do not copy the `gpui-ce` apt list; that is a different crate.
4. Is an empty window enough when `Stackr::is_first_run` is true (no core-app copy, no setup wizard)? Jasen's existing dir is the success case this draft assumes.
5. Is `ExecOpts.interactive = false` plus the sudo warning the right reading of "no sudo UI beyond what core returns," or does this slice need a terminal so `sudo -v` can ask for a password?
6. Doctor's `CoreVersionBehind` fix is full core sync (replace/keep per changed app, then a possible recipe reinstall). Keep that inside the first slice, or stop doctor at listing issues plus `Plan` and `ForgetRecord` fixes?
7. Confirm companion installers, `stackr gui`, and musl/dist artifacts stay on ROADMAP Later (SPEC §13.3) and out of this spec.
