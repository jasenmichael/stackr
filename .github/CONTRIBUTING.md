# Contributing to Stackr

Thanks for helping. The full guide is [docs/development.md](../docs/development.md); the short version:

1. Install [mise](https://mise.jdx.dev), then run `mise install` and `mise run setup`.
2. Open or pick an issue. Larger changes get a spec in `.agents/docs/changes/<issue>-<slug>/` before code.
3. Branch from `main` (`feat/<issue>-<slug>`, `fix/…`, `hotfix/…`), commit with [Conventional Commits](https://www.conventionalcommits.org), and add a line to `CHANGELOG.md` under `[Unreleased]` for anything user-facing.
4. Run `mise run ci` before pushing. Open a PR whose title is a Conventional Commit.

Coding agents: start from [AGENTS.md](../AGENTS.md).
