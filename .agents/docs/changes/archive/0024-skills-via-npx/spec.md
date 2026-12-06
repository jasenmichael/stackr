# Skills via npx skills + stackr.yml

- Change: `0024-skills-via-npx` · Issue: #24 · Type: refactor
- Branch: `development` (feat branch optional at build)
- Status: Approved
- Created: 2026-12-03

## Summary

Un-embed agent skills from the `stackr` binary. Repo-root `skills/` becomes the real
tree (replace today’s symlink into `src/stackr-core/skills`). Desired skill packages live
in `stackr.yml`; `stackr skills` (CLI), MCP, and gui/webui manage them by driving
`npx skills` under the hood (install Node via stackr when missing). stackr’s own skills
are just another package source from that repo path / GitHub.

## Problem

Today skills are `include_dir!`-embedded in `stackr-core` and `stackr skills install` only
copies those five folders into `~/.claude/skills` and `~/.agents/skills`. That couples
skill updates to CLI releases, cannot declare third-party skill packages, and duplicates
what `npx skills` already does for multi-agent sync. MCP is read-only; UIs only surface a
thin “install bundled” action.

## Goals

- Skills content lives at repo-root `skills/` (real directory).
- No skill trees embedded in the release binary.
- `stackr.yml` `skills:` is the source of truth for packages the user wants.
- All management goes through `npx skills` (add / remove / update / list / sync).
- Missing Node → prompt to install/enable via stackr, then continue.
- CLI, MCP, and gui/webui can list / add / remove / update / sync skills.
- stackr’s own skills remain the five `stackr-*` skills, installed from the repo/GitHub
  package like any other source.

## Non-goals

- Replacing or forking the `skills` npm CLI.
- Teaching Cursor/Claude a new skill format (still `SKILL.md`).
- Auto-writing unrelated `stackr.yml` keys (only surgical `skills:` edits from CLI/MCP/UI).
- Shipping a separate npm package solely for stackr skills (GitHub / path source is enough).
- Migrating every historical `~/.claude/skills/stackr-*` copy automatically beyond “next
  install/sync overwrites stackr-owned entries.”

## Requirements

- R1 **Layout:** Move skill trees to repo-root `skills/`. `src/stackr-core/skills` becomes
  a symlink to `../../skills` (or is removed if nothing in-crate needs it). Drop
  `include_dir!("…/skills")` and `stackr_core::skills::install*` copy-from-embed APIs
  (or replace with thin wrappers that call the new manager).
- R2 **Config:** `stackr.yml` gains `skills:` — a list of package refs understood by
  `npx skills add` (e.g. `jasenmichael/stackr` or a path/URL). Empty / missing = no
  managed packages until the user (or first-run UX) adds stackr’s own package.
- R3 **Default package:** Document and support adding stackr’s skills as
  `jasenmichael/stackr` (or the path that `npx skills` expects for this monorepo’s
  `skills/` tree). First `stackr skills install` / Settings affordance offers that
  package when the list is empty.
- R4 **Node prerequisite:** Before any `npx skills` invocation, ensure `node`/`npx` are
  usable. If not: interactive prompt (or UI dialog) to `stackr install node` (enable
  core app `node` as needed); `--yes` / non-TTY follows the same plan rules as other
  confirms (exit 2 without `--yes` when a prompt would be required).
- R5 **Under the hood:** Core builds a plan of `npx skills` commands (`add`, `remove`,
  `update`, `list`, `sync` / agent linking). Execution streams through `EventSink` /
  CLI runner like other shell steps. Prefer global scope unless project lock is
  explicitly in scope later.
- R6 **CLI:** Expand `stackr skills` beyond `install`:
  - `stackr skills list` — desired (config) + installed (from `npx skills list`)
  - `stackr skills add <package>` — append to `skills:`, run `npx skills add`, sync agents
  - `stackr skills remove <package|name>` — update config + `npx skills remove`
  - `stackr skills update [names…]` — `npx skills update`
  - `stackr skills sync` / `install` — reconcile config → installed + agent dirs
  - `--json` on list/status shapes
- R7 **Config writes:** CLI **may** surgically edit only the `skills:` field of
  `stackr.yml` (exception to “CLI never auto-writes stackr.yml”). Prefer line-preserving
  edit akin to `frontmatter::set_field`; if absent, append a `skills:` block. Gui/webui
  Settings continue to Save full intentional edits.
- R8 **MCP:** Add tools for skills list/add/remove/update/sync (via CLI wrappers, same
  pattern as `doctor`/`list_apps`). Skills mutations are allowed over MCP only as
  invocations of those CLI commands (no sudo password channel; still no general mutate
  surface beyond skills + existing read tools unless already present).
- R9 **UI:** Gui and webui Settings (or a Skills section) expose list + add/remove/update/
  sync using the same CLI. Empty state explains Node requirement and stackr’s package.
- R10 **Agent dirs:** After package changes, run the equivalent of `npx skills sync` /
  agent linking so `~/.agents/skills` and detected agents (Claude, Cursor, etc.) match
  what `npx skills` would do — not a hand-rolled dual copy of only stackr skills.
- R11 **Tests:** Fixture/`npx` mock or stub so unit/integration tests never hit the
  network; assert config edit, plan shape, and Node-missing behavior. No embed smoke
  tests for `include_dir` skills.
- R12 **Docs:** SPEC §3 / §11.2, `docs/skills.md`, `docs/cli.md`, agents guide, CHANGELOG;
  remove “embedded in the binary” language.

## Acceptance criteria

- [ ] R1: Binary / crate build has no `include_dir!` of skills; `skills/` at repo root holds
      the five `stackr-*` skills; validate with `rg include_dir.*skills` clean and tree layout.
- [ ] R2–R3: Given empty `skills:`, when user adds stackr’s package (CLI or UI), then
      `stackr.yml` lists it and `npx skills list` shows the stackr skills after sync.
- [ ] R4: Given no Node on PATH, when `stackr skills sync` runs interactively, then user is
      offered Node install via stackr; with `--yes` and Node missing, plan includes Node
      install or exits 2 per confirm rules.
- [ ] R5–R6: `stackr skills add|remove|update|list|sync` exercise mocked `npx skills` and
      update config as specified.
- [ ] R7: Adding a skill changes only `skills:` lines (or appends that block); other YAML
      keys/comments preserved where the surgical editor allows.
- [ ] R8: MCP `tools/list` includes skills tools; call add/list round-trips through CLI
      wrapper in tests.
- [ ] R9: Gui/webui can list and trigger add/remove/update/sync without a separate code path
      that bypasses the CLI.
- [ ] R10: Sync results in skills present under `~/.agents/skills` (temp HOME in tests) the
      same way a successful `npx skills` sync would.
- [ ] R11–R12: Tests green offline; human + SPEC docs match.

## Design notes

```mermaid
flowchart TD
  user[User_CLI_MCP_UI]
  yml["stackr.yml skills list"]
  core[stackr_core skills manager]
  nodeCheck{node_on_PATH}
  stackrNode[stackr install node]
  npx["npx skills add/remove/update/sync"]
  agents[".agents and other agent dirs"]

  user --> core
  core --> yml
  core --> nodeCheck
  nodeCheck -->|no| stackrNode
  stackrNode --> npx
  nodeCheck -->|yes| npx
  npx --> agents
  yml -->|reconcile| npx
```

- **ADR:** Record “skills managed via npx skills; not embedded” + “CLI may edit `skills:`
  only in stackr.yml”.
- **Package ref for stackr skills:** Prefer whatever `npx skills add` accepts for this
  GitHub repo’s `skills/` directory (confirm against current `skills` CLI during build;
  document the exact string in docs/skills.md).
- **Provenance:** Skills not in `skills:` but present on disk (user installed outside
  stackr) still appear in `list` as installed/external; remove only affects config-managed
  entries unless user explicitly removes by name via `npx skills remove`.
- **Core I/O rule:** Core returns Plans / reports; CLI/UI prompts for Node install and
  confirmation; MCP does not prompt (non-interactive → `--yes` or error).

## Impact on SPEC.md

- §3 Settings / `stackr.yml`: document `skills:`.
- §7 / CLI table: expand `stackr skills` subcommands; note `--dir` no longer means
  “copy embed here” (drop or redefine).
- §11.2: rewrite — not embedded; managed via `npx skills` + config; list skill names and
  management surfaces (CLI/MCP/UI).
- §10.1 layout: `skills/` real directory at repo root; symlink direction.
- Decisions / AGENTS: CLI exception for writing `skills:` in `stackr.yml`.

## Open questions

_(none — resolved with owner 2026-12-03: repo `skills/` real dir; `stackr.yml` SoT;
CLI+MCP+UI manage.)_
