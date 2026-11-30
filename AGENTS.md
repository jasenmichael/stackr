# AGENTS.md: working on stackr

stackr is a declarative, user-level tool manager written in Rust. `SPEC.md`
is the source of truth. `.agents/docs/decisions.md` records choices the spec left open.
`docs/` is the human guide and the docs website. Agent notes live in `.agents/docs/`.

## Layout

```
Cargo.toml                    workspace
SPEC.md                       the product as it should be today (source of truth)
VERSION                       the version, one semver line (CI writes it; do not edit by hand)
src/crates/stackr-core/       library: ALL behavior
  src/                        dirs, settings, app, frontmatter, source, registry, graph,
                              plan, planner, runner, pathenv, probe, version, check, state,
                              doctor, setup, coresync, stacks, events, exec, github,
                              selfupdate, skills, lock, platform, release_version
  core-apps/<id>/<id>.md      embedded core apps (all `enabled: false`)
  skills/                     bundled agent skills (embedded)
src/crates/stackr/            `stackr` binary (package `stackr-cli`, because crates.io `stackr` is taken): clap, prompts, tables
  tests/                      integration tests (fixture apps, temp HOME, no network)
src/crates/stackr-gui/        `stackr-gui` binary (crates.io and Linux release archives): gpui window, runs the `stackr` CLI, no `stackr-core`
src/npm/                      the `@jasenmichael/stackr` npm package
src/website/                  docs website (Docus): landing, docs/ pages, a page per core app; `npm run dev` serves MCP at /mcp
core-apps -> src/crates/stackr-core/core-apps    (symlink; real files live in the crate so it can be published)
skills    -> src/crates/stackr-core/skills
.agents/skills/               managed skill links (`mise run setup`); .claude/skills -> ../.agents/skills
.agents/workspace.json        workspace config: packages, skill profiles, root allowlist
docs/                         human guide, also the website's docs pages (guide, desktop, skills, development, release, docker)
ROADMAP.md                    where stackr is headed
.agents/docs/                 decisions, verify and testing notes, GUI and stacks specs,
                              adrs/, changes/<id>-<slug>/ (spec + plan per change), templates/
scripts/workspace/            vendored workspace tools (doctor, skills-sync, …); `mise run doctor`
mise.toml                     tool pins and tasks (lint, test, build, ci, doctor, setup)
tests/e2e/                    Docker E2E (real core apps, needs network)
build/                        all build output, git-ignored: build/target (cargo, via .cargo/config.toml), build/website
```

## Rules

- **Core does no terminal I/O and never prompts.** It returns `Plan`s and reports, and
  streams progress through an `EventSink`. Prompts, colors and tables live in `src/crates/stackr`.
  `src/crates/stackr-gui` draws its own window and runs the `stackr` binary. It does not link
  `stackr-core` and it does not run `sudo`.
- Errors: `thiserror` (`stackr_core::Error`) in core, `anyhow` in the binaries.
- No `unwrap()`/`expect()` outside tests, except `expect` on compile-time-constant regexes.
- stackr changes only the `enabled:` and `pin:` lines of an app file, through
  `frontmatter::set_field`. It never re-serializes YAML.
- "Installed" is always probed (`exposes` on the fresh-shell PATH), never read from `state.json`.
- Never hard-code binary locations. The one exception: `github-release` places bins in `~/.local/bin`.
- Core apps stay user-level: no `sudo` in any core app recipe.
- Tests never touch the network or run real installers. They use fixture apps in a temp HOME.

## App file schema

Run `stackr schema` (generated from `src/crates/stackr-core/src/app.rs` with schemars).
Use `stackr app validate [<id>]` as the feedback loop.

## Commands

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                      # unit + integration (no network); host needs: see .agents/docs/testing.md
cargo run -q -p stackr-cli -- --dir "$(mktemp -d)" app validate   # validates all core apps
```

Day-to-day loop is `cargo test`. It uses fixture apps and does not touch the network.
Do not run `tests/e2e/core-apps/run.sh` or the `tests/e2e/stack-example` Docker build while iterating.
Those download Nix or rebuild stackr inside Docker (many minutes). Run the quick
core-apps set only when install or persistence behavior changes, and reuse `tests/e2e/.data`
(no `--fresh`). `E2E_FULL=1` is not started by CI.
Work on the `development` branch and open a pull request into `main`. Do not push
feature work to `main`. A pull request runs fmt, clippy, and `cargo test`. Docker
E2E runs only when that pull request is merged into `main`, and that run is the
quick set, not every app.

## Definition of done

1. `cargo fmt --check` is clean
2. `cargo clippy --all-targets -- -D warnings` is clean
3. `cargo test` passes
4. `stackr app validate` passes for every core app (`first_run_copies_core_apps_disabled_and_they_validate` covers this)
5. every core app has `enabled: false` (the `core_apps_embedded_and_disabled` test covers this)
