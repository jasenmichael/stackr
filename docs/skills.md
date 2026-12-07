# Agent skills

stackr manages **agent skills** (folders with `SKILL.md`) for AI coding agents that use
stackr on a machine. This repo keeps them in root `skills/`. Desired packages live in
`stackr.yml` under `skills:`. Install with [`npx skills`](https://www.npmjs.com/package/skills)
directly, or with `stackr skills` (CLI / Settings / MCP), which runs `npx skills` under the
hood and links into agent homes (`~/.agents/skills`, Claude, Cursor, …).

For MCP (stdio / HTTP) and driving installs from an agent, see [agents.md](agents.md).
For contributors developing stackr itself, see [.github/CONTRIBUTING.md](../.github/CONTRIBUTING.md)
and **Agent-filed issues** below.

## Prerequisites

Skill commands need **Node / `npx` on PATH**. If missing:

```sh
stackr install node   # or enable + install the node core app
```

Interactive `stackr skills …` offers that path; non-TTY / `--yes` follows the same plan
rules as other confirms.

## Manage

```sh
stackr skills list                         # desired (config) + installed names
stackr skills add jasenmichael/stackr      # append skills: + npx skills add
stackr skills remove jasenmichael/stackr
stackr skills update                       # optional skill names
stackr skills sync                         # reconcile config → install + agent link
stackr skills install                      # alias of sync
```

Empty `skills:`: first sync/add can take the default package `jasenmichael/stackr` (this
repo’s `skills/` tree). Gui and webui Settings expose the same list / add / remove /
update / sync actions via the CLI. MCP tools: `skills_list`, `skills_add`,
`skills_remove`, `skills_update`, `skills_sync`.

Example `stackr.yml`:

```yaml
skills:
  - jasenmichael/stackr
```

The CLI may surgically edit **only** the `skills:` field (ADR 0005). Other keys stay
untouched unless you Save the full file in Settings.

## stackr’s skills

| Skill | Role |
| --- | --- |
| [`stackr-new-app`](#stackr-new-app) | Add a tool recipe under `$STACKR_DIR/apps/` |
| [`stackr-app-improve`](#stackr-app-improve) | Fill missing fields on an existing app |
| [`stackr-troubleshoot`](#stackr-troubleshoot) | Diagnose with doctor + logs (read-only until consent) |
| [`stackr-migrate-apps`](#stackr-migrate-apps) | Repair apps after a stackr upgrade / schema drift |
| [`stackr-create-issue`](#stackr-create-issue) | Escalate a real bug to GitHub (consent + solid repro) |

Ask in plain words. You do not have to name the skill; the agent picks from the request
(and from errors it hits while using MCP/CLI).

```text
add ripgrep to stackr
improve the stackr app jq
stackr install failed — diagnose
apps broke after I updated stackr
file an upstream issue for this validate error
```

### stackr-new-app

Adds a new tool. Give it the tool name, and optionally a docs URL or the install instructions.

The agent:

1. Runs `stackr list --json` and stops if the tool is already there.
2. Reads the tool's official docs or repository for the install method.
3. Picks the simplest source: `npm`, `nix` (nixpkgs), `github-release`, `appimage`, `deb`,
   `flatpak`, `apt` (system + sudo only), `cargo`, `repo`, then custom `script`.
4. Runs `stackr app new <id>` and fills in the file: label, description, **`exposes` catalog**
   (prefer `{ kind: cli|gui, name }`; service links `{ kind: webui|…, service }`), `services:`
   when needed, `uninstall`, `check`, etc. Stays `enabled: false`.
5. Loops `stackr app validate <id>` until `ok`, then `stackr info <id>`.
6. Tells you the path and `stackr install <id>` (installs only if you asked).

Rules: official install sources only; always write `uninstall`; prefer home-dir installs;
`sudo: true` only when required.

### stackr-app-improve

Fills in what an existing app file is missing. Give it the app id.

Reads the file and upstream docs; adds missing `check`, `purge`, structured `exposes`,
`docs`, `platforms`; may tighten `version_regex`. Never changes `enabled` or `pin`.
Validates with `stackr app validate <id>`.

### stackr-troubleshoot

Diagnose install/PATH/doctor problems. Runs `stackr doctor --json`, reads
`$STACKR_DIR/logs/`, narrows with `info` / `status` / `validate`, explains each issue with
evidence, and **mutates only with consent** (`--dry-run` first). Never sends sudo passwords
through MCP.

### stackr-migrate-apps

Use after a **stackr upgrade** (or a newer `STACKR_BIN`) when core recipes on disk are
stale: `unknown variant`, old `exposes` shape, or “core apps were synced by a different
stackr version”.

Typical flow: preview `stackr core sync` → ask → `stackr core sync --replace-all -y` →
`stackr app validate` / `doctor --json`. Keeps `enabled` / `pin`; writes `.bak` files.
If repair is not enough, hand off to **`stackr-create-issue`**.

### stackr-create-issue

For **agents** that hit a **real** bug/error/misconfiguration while using stackr (CLI, MCP,
gui/webui via CLI). Not for vague feature ideas.

Flow:

1. Investigate (version, command/MCP tool, error, doctor/validate, logs).
2. Prefer **`stackr-migrate-apps`** or a documented local fix when that is enough.
3. Explain the problem in-session.
4. **Ask** before doing anything: ignore / fix locally / **open a GitHub issue** (optional
   local workaround too).
5. If filing: search duplicates, draft a solid issue (repro, expected/actual, **proposed fix
   in code**), create on `jasenmichael/stackr` with `gh` only after approval, return the URL.

Never put secrets in issues. One problem per issue.

## Agent-filed issues (for users and contributors)

If your coding agent uses stackr and hits a defect:

1. Sync skills: `stackr skills sync` (or Settings → Sync skills).
2. Let the agent run **troubleshoot** / **migrate-apps** first.
3. If it still needs upstream work, allow **`stackr-create-issue`** so the report includes
   environment, repro, and a **code-level proposed fix** — that is far more useful than
   “stackr broke.”
4. Humans can still open issues by hand with
   [.github/ISSUE_TEMPLATE](../.github/ISSUE_TEMPLATE); the skill mirrors that bar.

Developing stackr in this repo: follow [CONTRIBUTING.md](../.github/CONTRIBUTING.md) and
work on `development` (staging); release is a draft PR `development` → `main`.

## Your own app files

Skills write under your stackr directory (`~/.stackr/apps/<id>/<id>.md`, or `$STACKR_DIR`).

```sh
stackr app validate <id>
stackr schema
```
