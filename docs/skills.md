# Agent skills

stackr ships two agent skills inside the binary. A skill is a `SKILL.md` file of instructions that an AI coding agent (Claude Code, Cursor, and others that read skills) follows when a request matches it. With these, an agent can add tools to stackr and improve existing app files.

For MCP (stdio / HTTP) and driving installs from an agent, see [agents.md](agents.md).

## Install

```sh
stackr skills install
```

That copies both skills to **two** default homes (Claude Code and agents/Cursor):

```text
~/.claude/skills/stackr-new-app/SKILL.md
~/.claude/skills/stackr-app-improve/SKILL.md
~/.agents/skills/stackr-new-app/SKILL.md
~/.agents/skills/stackr-app-improve/SKILL.md
```

`~/.agents/skills` is the same place tools like `npx skills` use. To write only one
directory, pass `--dir` (for example Cursor’s older `~/.cursor/skills`):

```sh
stackr skills install --dir ~/.cursor/skills
```

The command overwrites older copies of these two skills and leaves other skills in that folder alone. Run it again after `stackr update stackr` to get the skills from the new version. `--json` prints the list of files it wrote.

The agent also needs `stackr` on `PATH`, because both skills run stackr commands.

## Use

Ask the agent in plain words. You do not name the skill. The agent picks it from the request.

```text
add ripgrep to stackr
add lazygit to stackr, docs are at https://github.com/jesseduffield/lazygit
improve the stackr app jq
```

### stackr-new-app

Adds a new tool. Give it the tool name, and optionally a docs URL or the install instructions.

The agent:

1. Runs `stackr list --json` and stops if the tool is already there.
2. Reads the tool's official docs or repository for the install method.
3. Picks the simplest source: `npm`, `nix` (anything in nixpkgs), `github-release`, `appimage`, `deb`, `cargo`, `repo` (git clone + optional `setup:`), and only then a custom `script`.
4. Runs `stackr app new <id>` and fills in the file: label, description, **`exposes` catalog** (PATH `cli`/`gui` names and/or `{ kind: webui|api|openapi|mcp, service }` links — often several), `services:` when the tool has a local webui/api (process defs only), `uninstall`, `check` (shorthand or shell — see [apps.md](apps.md#check-latest-version)), and the rest. The app stays `enabled: false`.
5. Runs `stackr app validate <id>` until it reports `ok`, then checks `stackr info <id>`.
6. Tells you the file path and the command `stackr install <id>`. It installs only if you asked it to.

It uses official install sources only, always writes an `uninstall`, prefers installs under your home directory, and sets `sudo: true` only when the tool really needs root.

### stackr-app-improve

Fills in what an existing app file is missing. Give it the app id.

The agent reads the file (`stackr app path <id>`) and the tool's official docs, then adds missing `check`, `purge`, `exposes` (structured `{ kind, name }` / service links), `docs`, and `platforms`. If the tool is installed, it runs the version command and adds a `version_regex` when the default would pick the wrong number. It validates with `stackr app validate <id>` and tells you what it changed.

It never changes `enabled` or `pin`. It keeps your comments and formatting and edits only the lines it needs.

## Your own app files

Both skills write to your stackr directory (`~/.stackr/apps/<id>/<id>.md`, or `$STACKR_DIR`). To check a file by hand:

```sh
stackr app validate <id>
stackr schema
```

`stackr schema` prints every field an app file can have.
