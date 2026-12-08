# Contributing to Stackr

Thanks for helping. The full guide is [docs/development.md](../docs/development.md); the short version:

1. Install [mise](https://mise.jdx.dev), then run `mise install` and `mise run setup`.
   Setup links skills and sets `core.hooksPath` to `.githooks`. `git push` then runs
   `mise run lint` and `mise run test` (fmt, clippy, node + release-script tests incl.
   `check-cli-archive-contract.sh`, unit/integration). Docker E2E is not in that hook.
2. Open or pick an issue. Larger changes get a spec in `.agents/docs/changes/<issue>-<slug>/` before code.
3. Day-to-day work lands on **`development`** (staging). Release is a **draft** PR
   `development` → `main` (long CI when the PR is marked ready). Prefer a **merge
   commit** for that cut; a squash is OK when the body keeps `feat:` / `fix:` /
   `perf:` lines (including GitHub `* …` bullets). Hotfixes from `main` are rare —
   prefer `development`.
4. Commit with [Conventional Commits](https://www.conventionalcommits.org), and add a
   line to `CHANGELOG.md` under `[Unreleased]` for anything user-facing.
5. `git push` already runs lint and unit tests. Run `mise run ci` before asking for review when you also want the workspace doctor.

Coding agents working **on this repo**: start from [AGENTS.md](../AGENTS.md).

## Agent-filed issues (agents *using* stackr)

End-user agents should sync skills (`stackr skills sync` / `add jasenmichael/stackr`) and use:

- **`stackr-troubleshoot`** / **`stackr-migrate-apps`** before escalating
- **`stackr-create-issue`** only for real bugs/errors/misconfiguration, with consent,
  a clear repro, and a **proposed fix in code** (see [docs/skills.md](../docs/skills.md))

Prefer that over vague “feature” issues. Humans may still use
[ISSUE_TEMPLATE](ISSUE_TEMPLATE/).
