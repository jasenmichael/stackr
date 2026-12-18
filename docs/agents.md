# Agents: CLI, MCP, and services

Coding agents (Cursor, Claude Code, and similar) should drive stackr the same way a human
does: through the **`stackr` CLI**, optionally via **MCP**. Front ends never link
`stackr-core` for install/update/uninstall — they shell out.

```text
Agent  ──skills──►  writes/edits app md, runs stackr …
       ──stdio──►  stackr mcp        ──►  stackr --json …
       ──HTTP───►  stackr mcp-server ──►  stackr --json …
       ──CLI────►  stackr services …     (lifecycle)
```

## 1. Skills (agents using stackr)

```sh
stackr skills sync                    # stackr.yml skills: + npx skills (needs Node)
# or: stackr skills add jasenmichael/stackr
```

Ask in plain language (“add ripgrep to stackr”, “improve the jq app”, “apps broke
after update”, “file an upstream issue for this error”). stackr’s skills cover
authoring (**new-app** / **app-improve**), diagnosis (**troubleshoot**), upgrade
repair (**migrate-apps**), and consented GitHub escalation (**create-issue**).
Details: [skills.md](skills.md).

When MCP or CLI returns a hard error: investigate → tell the session → offer
ignore / local fix / migrate / create issue. Do **not** open GitHub issues or
rewrite `$STACKR_DIR` without consent.

## 2. Plain CLI (any agent with a shell)

Give the agent `stackr` on `PATH` and prefer `--json` / `--yes` / `--dry-run`:

```sh
stackr --json list
stackr --json info jq
stackr --dry-run --json install jq      # show plan, no changes
stackr install jq --yes                 # apply
stackr --json doctor
stackr services --dir ~/.stackr list
```

Good standing instructions for an agent:

- Never invent install commands for tools stackr already manages; use `stackr install <id>` for recipe apps, or `stackr search` / `install-package` / `apply` for desired-state package names.
- Preview with `--dry-run` before `--yes` when the plan is large.
- Use `--json` when parsing output.
- Do not edit `enabled:` / `pin:` by hand if `stackr enable` / `app pin` exist.
- Edit `packages:` with `stackr packages add|remove` (or MCP `packages_add` / `packages_remove`), not by rewriting `stackr.yml` wholesale unless you are a UI Save.

## 3. stdio MCP (`stackr mcp`)

Agents that spawn an MCP server process should use the stdio package:

```sh
stackr mcp
# or: stackr-mcp
```

Example MCP config (Cursor / Claude-style):

```json
{
  "mcpServers": {
    "stackr": {
      "command": "stackr",
      "args": ["mcp"],
      "env": {
        "STACKR_DIR": "/home/you/.stackr"
      }
    }
  }
}
```

Or `"command": "stackr-mcp"` if that binary is on `PATH` / `STACKR_MCP`.

**Tools** (shared `stackr_core::cliwrap::mcp_tools` catalog; CLI via `cliwrap`):

| Tool | Behavior |
| --- | --- |
| `list_apps` / `info_app` / `status` / `doctor` / `check` | Read-only inspect (`status` filters `list` JSON; no `stackr status` CLI) |
| `plan` | Always `--dry-run` for install/update/uninstall/enable/disable |
| `install` / `update` / `uninstall` / `enable` / `disable` | Mutate; **stdio** needs `yes: true` (or `dry_run: true`); **HTTP** bearer auth implies `--yes` |
| `host_scan` / `cache_status` / `schema` / `app_validate` | Host/cache/schema/validate |
| `init` | Provider preferences; dry-run unless `yes: true` |
| `override` / `adopt` | Per-app override / claim PATH installs (mutate gated like install) |
| `skills_*` | `stackr skills …` (needs Node) |
| `stacks_*` | `stackr stack list\|add\|sync\|remove` (mutate gated) |
| `packages_list` / `search` | Read desired-state `packages:` / search PMs and custom recipes |
| `packages_add` / `packages_remove` | Edit `stackr.yml` `packages:` only (no install/uninstall); mutate gated |
| `providers_prefer` | No `order`: read `providers.prefer`. With `order`: set it (mutate gated) |
| `install_package` / `apply` | Install one package by name (optional `provider` pins the manager) / every `packages:` entry via preferred PMs (mutate gated) |

stdio and HTTP MCP expose the **same** tool names. HTTP still requires loopback `Host` +
bearer token. MCP does **not** collect sudo passwords; for `sudo: true` apps prefer CLI /
gui / webui.

The process speaks MCP JSON-RPC on stdin/stdout. No long-lived port.

If the binary is missing, `stackr mcp` downloads the matching release archive (same tag as
the CLI), same as `stackr gui`.

## 4. HTTP MCP (`stackr mcp-server`)

For agents or UIs that want a URL instead of spawning stdio:

```sh
stackr mcp-server
# listens on http://127.0.0.1:3921/mcp by default
```

Optional `$STACKR_DIR/mcp-server.yml`:

```yaml
host: 127.0.0.1
port: 3921
```

Non-loopback hosts are refused. With `--dir` / `STACKR_DIR`, status lands under
`$STACKR_DIR/run/`. Each server start replaces `run/mcp-server.token` with a random
256-bit token and mode `0600`. Send its value as an HTTP bearer token:

```sh
TOKEN=$(cat "${STACKR_DIR:-$HOME/.stackr}/run/mcp-server.token")
curl -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  --data '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' \
  http://127.0.0.1:3921/mcp
```

Requests with a missing or non-loopback `Host` are rejected. Webui can show the URL;
it does not embed MCP code.

Point an HTTP MCP client at that URL. Both UIs edit/save `mcp-server.yml` and
Start/Stop the server from **Settings only** (not the Services page).
Contract: [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md).

## 5. Services from an agent

```sh
stackr services --dir ~/.stackr list
stackr services --dir ~/.stackr start <id>
stackr services --dir ~/.stackr status <id>
stackr services --dir ~/.stackr stop <id>
```

Stopping the **manager** does not stop managed processes; they re-attach on the next
`start` / status. Read each app’s **`exposes`** catalog for CLIs/GUIs and which
service kinds exist; start/stop details live under `services:` (linked by
`{ kind: webui|…, service: <id> }`) plus optional `config/apps/<id>.yml`. Host-only
services live under `$STACKR_DIR/services/<id>/`. See [services.md](services.md) and
[apps.md](apps.md).

## 6. Web UI + agents

`stackr webui` is a local dark control plane (same pages as `stackr gui`, including
app user config and settings paths) that shells out to the CLI. Prefer MCP or CLI for
unattended agent loops; use webui when a human is watching. [webui.md](webui.md).

## Checklist

1. `curl …/install.sh | sh` (or cargo/npm) so `stackr` exists  
2. `stackr skills sync` for authoring  

3. Add `stackr mcp` to the agent’s MCP config **or** run `stackr mcp-server` for HTTP  
4. Teach the agent to use `--json` / `--yes` / `--dry-run`  
5. For long-running app processes, use `stackr services`  
6. Recipe `check:` = latest version (shorthand or shell); `version` / PATH = installed — [apps.md](apps.md#check-latest-version)

Packages and binaries overview: [packages.md](packages.md). Library crate for
embedding logic in Rust tools: `stackr-core` (CLI already depends on it; UIs should not
link it for mutate).
