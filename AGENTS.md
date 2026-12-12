# AGENTS.md: working on stackr

stackr is a declarative, user-level tool manager written in Rust. `SPEC.md`
is the source of truth. `.agents/docs/decisions.md` records choices the spec left open.
`docs/` is the human guide and the docs website. Agent notes live in `.agents/docs/`.

## Layout

```
LICENSE                       GNU GPL v3 (`GPL-3.0-only`); GitHub detects this name
dist-workspace.toml           cargo-dist (points at cargo:src); stays at git root
SPEC.md                       product as it should be today (source of truth)
VERSION                       one semver line (CI writes it; do not edit by hand)
src/Cargo.toml + Cargo.lock   Rust workspace (packages are siblings under src/)
src/.cargo/config.toml        target-dir = ../build/stackr
src/stackr-core/              library: ALL behavior (+ embedded core-apps/)
src/stackr/                   `stackr` binary (package `stackr-cli`); clap, prompts, tables
  tests/                      integration tests (fixture apps, temp HOME, no network)
src/stackr-gui/               Linux window (gpui); runs CLI; no stackr-core
src/stackr-mcp/               stdio MCP package
src/stackr-mcp-server/        HTTP MCP package
src/stackr-services/          service manager package
src/stackr-webui/                    Nuxt stackr-webui
src/stackr-website/                  docs site (Docus); brand in app.css (pink/turquoise/ginger; dark default)
src/npm/                      @jasenmichael/stackr
core-apps -> src/stackr-core/core-apps
skills/                       agent skills (repo root; installed via npx / `stackr skills`)
docker/                       Dockerfiles + compose + .dockerignore (docs/docker.md)
.agents/skills/               managed skill links (`mise run setup`)
.agents/workspace.json        packages, skill profiles, root allowlist
docs/                         human guide (website generates from these pages)
ROADMAP.md / .agents/docs/    roadmap; decisions; ADRs; changes/; templates/
scripts/                      install, sign-release, rename-cli-archives, cli-archive-names, check-cli-archive-contract, pack-webui, workspace tools
mise.toml                     tool pins and tasks; lint runs CLI archive contract checks
tests/e2e/                    Docker E2E (real core apps, needs network)
build/                        git-ignored; mirrors src/ (stackr, stackr-website, stackr-webui, packages)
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
- The CLI never auto-writes `stackr.yml` **except** surgical `skills:` edits from
  `stackr skills add|remove|sync` (ADR 0005) and the surgical `providers:` block from
  `stackr init` (ADR 0006). Gui and webui Settings may Save intentional full-file edits.
  Do not claim “stackr never edits config” in UI copy.
- **Docs stay tip-accurate.** Every user-facing commit updates `CHANGELOG.md` `[Unreleased]`,
  human `docs/` / SPEC / ADR / ROADMAP as needed, and refreshes the open draft release PR
  (`development` → `main`, `release vX.Y.Z`; v0.6.2 is the current release PR): summary, changelog bullets,
  commit list through tip. Do not leave bookkeeping for “later.”
- "Installed" is always probed (PATH `exposes` on fresh-shell PATH **and** `version` when a version probe exists; or `version` alone when no PATH exposes), never read from `state.json`. `exposes` is the catalog (PATH + service-kind links); see SPEC §1.1 / §4.2.1 / §6.4.
- Never hard-code binary locations. The exception: `github-release` / `appimage` / `deb` place bins in `~/.local/bin`.
- Core apps stay user-level: no `sudo` in any core app recipe.
- Tests never touch the network or run real installers. They use fixture apps in a temp HOME.
- **UI changes:** before editing anything a person sees or touches (`src/stackr-webui`, `src/stackr-gui`,
  website chrome), load `better-interface` and the matching component skill (`shadcn` /
  `shadcn-vue` for Vue/Nuxt). Run `better-interface` again before marking the UI work done.
  Prefer existing Nuxt / gpui patterns; do not introduce a second component stack mid-change.

## App file schema

Run `stackr schema` (generated from `src/stackr-core/src/app.rs` with schemars).
Use `stackr app validate [<id>]` as the feedback loop.

## Commands

```sh
mise run setup                  # once per clone: link skills + core.hooksPath=.githooks
mise run doctor                 # workspace layout check (scripts/workspace/doctor.mjs)
cargo fmt --check --manifest-path src/Cargo.toml
cargo clippy --manifest-path src/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src/Cargo.toml   # unit + integration; see .agents/docs/testing.md
# or: mise run lint / mise run test
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- --dir "$(mktemp -d)" app validate
```

Day-to-day loop is `mise run test` (or cargo with `--manifest-path src/Cargo.toml`).
After `mise run setup`, `git push` runs `mise run lint` and `mise run test` and refuses
the push on failure. Docker E2E is not part of that hook.
From the git root set `CARGO_TARGET_DIR=build/stackr` (mise does this) so output does
not land in `src/target/`. It uses fixture apps and does not touch the network.
Do not run `tests/e2e/core-apps/run.sh` or the `tests/e2e/stack-example` Docker build while iterating.
Those download Nix or rebuild stackr inside Docker (many minutes). Before a release,
stage local E2E: quick then `E2E_FULL=1` (reuse `tests/e2e/.data`; no `--fresh` unless
you want a clean-room). Docker E2E is **not** in CI. PR `cargo test` runs on
`ubuntu-latest` and `macos-latest` (one arch each); lint/msrv stay Linux-only.
Work on the `development` branch. Do not push feature work to `main`. Do **not** open
a PR into `main` until you want the long CI run. Pushes to `development` do not start
CI. Non-draft PRs into `main` (and pushes to `main`) run fmt, clippy, and `cargo test`
(Linux + macOS). Draft PRs skip CI until marked ready.

**Release cut PR (`development` → `main`) — agent standard:** keep it **draft** until the
owner wants Actions. Title every cut the same way: `release vX.Y.Z` (next tag from
`node scripts/workspace/release.mjs plan` / commits since the last `v*`). Body always
includes Summary, Merge when, copy-paste local E2E commands, Test plan checkboxes
(**Local E2E quick** / **Local E2E full**), and Changelog (Added/Changed + commit list).
Do not mark Ready (and do not burn CI minutes) unless asked. Product release mechanics
live in `docs/release.md`; this PR naming/body rule is for agents managing `development`.

**Merge for the release cut (overrides Ship-phase “squash-merged” default below):** prefer a
**merge commit** (same as PR #11). A squash is OK when the body keeps `feat:` /
`fix:` / `perf:` lines (plain or GitHub `* …` bullets) —
`scripts/workspace/version-bump.mjs` (Version workflow) scans those. Title-only
`release vX.Y.Z` with no such body lines does **not** publish. Feature PRs may still squash.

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

`stackr-app-improve`, `stackr-create-issue`, `stackr-migrate-apps`, `stackr-new-app`, `stackr-troubleshoot`, `workspace-continue`

### Precedence

- workspace-* skills decide paths, branches, commits, PRs, changelog and versions. Where another skill says where to write a file or how to branch, follow workspace-*.
- addyosmani/agent-skills decide method: how to specify, plan, build, test, review and ship.
- better-* skills decide UI specifics; better-accessibility wins over accessibility-engineering on UI details.
- shadcn / shadcn-vue decide component APIs and composition; better-* decide how the result looks, reads and behaves.
<!-- workspace:routing:end -->
