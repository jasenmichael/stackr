# 0005. Skills via npx skills and stackr.yml

- Status: Accepted
- Date: 2026-12-03
- Change: `.agents/docs/changes/archive/0024-skills-via-npx` · Issue #24 · PR #25

## Context

Skills used to be `include_dir!`-embedded in `stackr-core` and copied by
`stackr skills install` into `~/.claude/skills` and `~/.agents/skills`. That tied skill
updates to CLI releases, blocked third-party packages, and duplicated what `npx skills`
already does for multi-agent sync. End users still need a first-class way to declare and
reconcile desired packages without a git checkout of this monorepo.

## Decision

1. Repo-root `skills/` is the real skill tree (`src/stackr-core/skills` → symlink). Skills
   are **not** embedded in the release binary.
2. `stackr.yml` `skills:` is the source of truth for desired packages (e.g.
   `jasenmichael/stackr`).
3. Management goes through `npx skills` (add / remove / update / list / sync). Core builds
   Plans; CLI/MCP/UI run them. Missing Node → offer `stackr install node`.
4. **CLI exception:** the CLI may surgically edit only the `skills:` field of
   `stackr.yml` (append/remove packages). It still does not auto-write other keys. Gui/webui
   Settings may Save full intentional edits as before.

## Consequences

- Skill content updates ship with the GitHub/`npx skills` package, not a new stackr tag.
- Users need Node on PATH for skill ops (installable via stackr’s `node` app).
- Tests mock/`--dry-run` plan shapes; they never hit the network or real `npx skills`.
- Docs must not say skills are “embedded in the binary.”

## Alternatives considered

### Keep embedding skills in the binary
- Pros: offline install of the five stackr skills with no Node.
- Cons: couples skill edits to releases; cannot declare third-party packages.
- Rejected: duplicates `npx skills` and blocks the package model.

### Hand-roll dual copy into `~/.claude` / `~/.agents` only
- Pros: no npm dependency.
- Cons: fights Cursor/Claude ecosystem tooling; harder multi-agent sync.
- Rejected: prefer driving `npx skills` as the shared convention.
