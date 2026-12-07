# 0005. Skills via npx skills and stackr.yml

- Status: Accepted
- Date: 2026-12-03
- Change: `.agents/docs/changes/archive/0024-skills-via-npx` · Issue #24 · PR #25

## Context

Agents need stackr skill packages on a user’s machine. Skill content for this repo lives
in root `skills/`. Users and tools already use `npx skills` for multi-agent sync.

## Decision

1. Repo-root `skills/` holds stackr’s skill trees.
2. `stackr.yml` `skills:` is the source of truth for desired packages (e.g.
   `jasenmichael/stackr`).
3. Install/update with `npx skills`, or with `stackr skills` (CLI/MCP/UI), which runs
   `npx skills` under the hood. Missing Node → offer `stackr install node`.
4. **CLI exception:** the CLI may surgically edit only the `skills:` field of
   `stackr.yml`. Gui/webui Settings may Save full intentional edits as before.

## Consequences

- Skill content ships with the GitHub / `npx skills` package path for this repo.
- Skill ops need Node on PATH (installable via stackr’s `node` app).
- Tests mock/`--dry-run` plan shapes; they never hit the network or real `npx skills`.

## Alternatives considered

### Embed skills in the CLI binary
- Rejected: couples skill updates to CLI releases; blocks third-party packages.

### Hand-roll copies into agent dirs only
- Rejected: duplicates `npx skills` multi-agent sync.
