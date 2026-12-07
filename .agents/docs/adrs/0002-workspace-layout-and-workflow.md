# 0002. Workspace layout and workflow

- Status: Accepted
- Date: 2026-11-30

## Context

The repository is worked on by people and coding agents. Both need the same answers to: where does this file go, how do I branch and commit, how does a version get released, and which skills apply to this task.

## Decision

Adopt the layout and workflow of the [workspace skills](https://github.com/jasenmichael/skills):

- **Layout** as described in AGENTS.md, with an allowlisted root checked by `mise run doctor`.
- **One folder per change** in `.agents/docs/changes/<issue>-<slug>/` holding `spec.md` and `plan.md`; tasks are checkboxes in the plan. Shipped specs are merged into `SPEC.md` and the folder is archived.
- **Squash merges.** The PR title is a Conventional Commit and becomes the commit on `main`.
- **Changelog** in Keep a Changelog format, written in the same commit as the change. `CHANGELOG.md merge=union` avoids conflicts between parallel PRs.
- **`VERSION`** is the single version source; every package is released together (lockstep).
- **Agent skills** are installed once per machine (`~/.agents/skills`) and linked per project. Links are git-ignored; `.agents/workspace.json` and `.agents/skills.lock.json` are committed so any machine can recreate them with `mise run setup`. That same setup sets `core.hooksPath` to `.githooks`, so `git push` runs fmt, clippy, and unit/integration tests (`mise run lint` + `mise run test`). Docker E2E stays manual.
- **Tools and tasks** are pinned and defined in `mise.toml`. CI runs `mise run ci`. Node files are at the root only when every package is a node package (project.node = "packages").
- **License** is a single root `LICENSE` (`GPL-3.0-only`). Workspace crates and the npm package declare the same SPDX.

## Consequences

- Per-task commits are visible on the PR but collapse into one commit on `main`.
- The union merge driver applies only to local merges and rebases, so open PRs are synced locally (workspace-git), not with GitHub's "Update branch" button.
- Adding a root file requires adding it to `root.allow` in `.agents/workspace.json`.
