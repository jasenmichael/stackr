# Agent skills

stackr ships **bundled agent skills** inside the binary. A skill is a `SKILL.md` of
instructions that an AI coding agent (Claude Code, Cursor, and others that read skills)
follows when a request matches it. Skills are for **agents using stackr on a machine**,
not for humans clicking through GitHub by hand (though humans may install the same files).

For MCP (stdio / HTTP) and driving installs from an agent, see [agents.md](agents.md).
For contributors developing stackr itself, see [.github/CONTRIBUTING.md](../.github/CONTRIBUTING.md)
and the section **Agent-filed issues** below.

## Install

```sh
stackr skills install
```

That copies **every** bundled skill to **two** default homes (Claude Code and agents/Cursor):

```text
~/.claude/skills/stackr-*/SKILL.md
~/.agents/skills/stackr-*/SKILL.md
```

`~/.agents/skills` is the same place tools like `npx skills` use. To write only one
directory, pass `--dir` (for example Cursor’s older `~/.cursor/skills`):

```sh
stackr skills install --dir ~/.cursor/skills
```

The command overwrites older copies of these bundled skills and leaves other skills in
that folder alone. Run it again after `stackr update stackr` (or after switching to a
newer binary) so agents get new skills. `--json` prints the files it wrote.

The agent also needs `stackr` on `PATH` (and `gh` on `PATH` for **`stackr-create-issue`**).

## Bundled skills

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

1. Install skills: `stackr skills install`.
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
