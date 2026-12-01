# AGENTS.md: working on stackr

stackr is a declarative, user-level tool manager written in Rust. `SPEC.md`
is the source of truth. `.agents/docs/decisions.md` records choices the spec left open.
`docs/` is the human guide and the docs website. Agent notes live in `.agents/docs/`.

## Layout

```
Cargo.toml                    workspace
SPEC.md                       the product as it should be today (source of truth)
VERSION                       the version, one semver line (CI writes it; do not edit by hand)
src/stackr-core/       library: ALL behavior
  src/                        dirs, settings, app, frontmatter, source, registry, graph,
                              plan, planner, runner, pathenv, probe, version, check, state,
                              doctor, setup, coresync, stacks, events, exec, github,
                              selfupdate, skills, lock, platform, release_version
  core-apps/<id>/<id>.md      embedded core apps (all `enabled: false`)
  skills/                     bundled agent skills (embedded)
src/stackr/            `stackr` binary (package `stackr-cli`, because crates.io `stackr` is taken): clap, prompts, tables
  tests/                      integration tests (fixture apps, temp HOME, no network)
src/stackr-gui/        `stackr-gui` binary (crates.io and Linux release archives): gpui window, runs the `stackr` CLI, no `stackr-core`
src/npm/                      the `@jasenmichael/stackr` npm package
src/website/                  docs website (Docus): landing, docs/ pages, a page per core app
src/webui/                    stackr-webui (Nuxt); local control plane UI
src/stackr-mcp/        stdio MCP CLI for agents
src/stackr-mcp-server/ HTTP MCP server (loopback)
src/stackr-services/   service manager (command services; re-adopt)
core-apps -> src/stackr-core/core-apps    (symlink; real files live in the crate so it can be published)
skills    -> src/stackr-core/skills
.agents/skills/               managed skill links (`mise run setup`); .claude/skills -> ../.agents/skills
.agents/workspace.json        workspace config: packages, skill profiles, root allowlist
docs/                         human guide, also the website's docs pages (guide, desktop, skills, development, release, docker)
ROADMAP.md                    where stackr is headed
.agents/docs/                 decisions, verify and testing notes, GUI and stacks specs,
                              adrs/, changes/<id>-<slug>/ (spec + plan per change), templates/
scripts/workspace/            vendored workspace tools (doctor, skills-sync, …); `mise run doctor`
mise.toml                     tool pins and tasks (lint, test, build, ci, doctor, setup)
tests/e2e/                    Docker E2E (real core apps, needs network)
build/                        all build output, git-ignored; mirrors src/:
                              build/stackr (cargo workspace target-dir), build/<companion>,
                              build/website, build/webui
```

## Rules

- **Core does no terminal I/O and never prompts.** It returns `Plan`s and reports, and
  streams progress through an `EventSink`. Prompts, colors and tables live in `src/stackr`.
  `src/stackr-gui` draws its own window and runs the `stackr` binary. It does not link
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

Run `stackr schema` (generated from `src/stackr-core/src/app.rs` with schemars).
Use `stackr app validate [<id>]` as the feedback loop.

## Commands

```sh
mise run setup                  # once per clone: links agent skills into .agents/skills (incl. skills/ here)
mise run doctor                 # workspace layout check (scripts/workspace/doctor.mjs)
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

## Skill routing

<!-- workspace:routing:start -->
<!-- Generated by `node scripts/workspace/skills-sync.mjs routing --write` from .agents/workspace.json. Edit the config, not this block. -->

### Lifecycle

Work moves through these phases in order. Each phase names the skills to load and where its output goes.

| Phase | Command | Skills | Output |
|---|---|---|---|
| Define | /spec | `interview-me`, `idea-refine`, `spec-driven-development`, `constraint-driven-development`, `workspace-changes` | .agents/docs/changes/<id>-<slug>/spec.md |
| Plan | /plan | `planning-and-task-breakdown` · paths/git: `workspace-changes` | .agents/docs/changes/<id>-<slug>/plan.md |
| Build | /build | `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development`, `frontend-ui-engineering`, `workspace-git` | commits on feat/<id>-<slug>, draft PR |
| Verify | /test | `browser-testing-with-devtools`, `debugging-and-error-recovery` | passing tests; bugs fixed with a failing test first |
| Review | /review | `code-review-and-quality`, `code-simplification`, `security-and-hardening`, `performance-optimization`, `accessibility-engineering` · paths/git: `workspace-git` | review findings fixed; PR ready |
| Ship | /ship | `ci-cd-and-automation`, `deprecation-and-migration`, `documentation-and-adrs`, `shipping-and-launch`, `workspace-release` | squash-merged PR; spec merged into SPEC.md; release when due |

### Task tags

Every plan task carries tags. Before building a task, load the skills for its tags; before ticking it, run the review skills.
The plan already lists them per task (`skills:` and `review:`); this table is how they were chosen.

| Tag | Use when the task… | Load while building | Run before marking done |
|---|---|---|---|
| `[ui]` | Creates or changes something a person sees or touches. | `better-layout`, `better-ui`, `better-typography`, `better-colors`, `better-writing`, `better-accessibility`, `better-motion`, `frontend-ui-engineering`, `build-design` | `better-interface`, `interface-review` · `browser-testing-with-devtools` |
| `[a11y]` | Accessibility work. | `better-accessibility`, `accessibility-engineering` | `better-interface` |
| `[copy]` | Interface text. | `better-writing` | `better-interface` |
| `[motion]` | Animation and transitions. | `better-motion`, `better-ui` | `better-interface` |
| `[api]` | Public API, endpoint or module interface. | — | `code-review-and-quality` |
| `[security]` | Auth, input handling, secrets, permissions. | `security-and-hardening` | `security-and-hardening` |
| `[perf]` | Performance-sensitive work. | `performance-optimization` | `performance-optimization` |
| `[data]` | Schema, migrations or data shape changes. | `deprecation-and-migration` | `code-review-and-quality` |
| `[docs]` | Human docs in docs/ or README. | `documentation-and-adrs` | — |
| `[infra]` | CI, build, deploy, docker. | `ci-cd-and-automation` | `code-review-and-quality` |

### Other installed skills

`stackr-app-improve`, `stackr-new-app`

### Precedence

- workspace-* skills decide paths, branches, commits, PRs, changelog and versions. Where another skill says where to write a file or how to branch, follow workspace-*.
- addyosmani/agent-skills decide method: how to specify, plan, build, test, review and ship.
- better-* skills decide UI specifics; better-accessibility wins over accessibility-engineering on UI details.
- shadcn / shadcn-vue decide component APIs and composition; better-* decide how the result looks, reads and behaves.
<!-- workspace:routing:end -->
