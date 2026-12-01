# Companions

Companions are separate programs that ship on the **same GitHub Release** as the CLI
(same `VERSION` / tag). You do not need Cargo to run them. The CLI starts them and,
when the binary is missing, downloads the matching signed archive into `~/.local/bin`
(same pattern as `stackr gui`).

| Command | Binary | Role |
| --- | --- | --- |
| `stackr gui` | `stackr-gui` | Linux desktop window (gpui). [desktop.md](desktop.md) |
| `stackr webui` | `stackr-webui` | Local web UI (Nuxt). Scaffold today. |
| `stackr mcp` | `stackr-mcp` | stdio MCP for agents (spawn this process). |
| `stackr mcp-server` | `stackr-mcp-server` | HTTP MCP on loopback (default `127.0.0.1:3921`). |
| `stackr services` | `stackr-services` | Service manager. Stopping it does **not** kill managed services. |

Reserved app ids: `stackr`, `gui`, `webui`, `mcp`, `mcp-server`, `services`.

Front ends call the `stackr` CLI for installs and updates. They do not link `stackr-core`
for mutate. Details: SPEC §12b and [ADR 0004](../.agents/docs/adrs/0004-companions-use-cli-wrappers-md-is-sot-for-services-user-config-is-overrides-only.md).

## Quick use

```sh
stackr gui                         # Linux window
stackr webui                       # browser UI on 127.0.0.1
stackr mcp                         # stdio MCP (agents configure this command)
stackr mcp-server                  # HTTP MCP; see URL on stderr
stackr services --dir ~/.stackr list
```

`--dir` / `STACKR_DIR` apply the same way as for other commands. `--dry-run` on
`gui` / companions prints the installed path or the release URL it would download.

Override a binary without installing from the release:

```sh
export STACKR_GUI=/path/to/stackr-gui
export STACKR_WEBUI=/path/to/stackr-webui
export STACKR_MCP=/path/to/stackr-mcp
export STACKR_MCP_SERVER=/path/to/stackr-mcp-server
export STACKR_SERVICES=/path/to/stackr-services
```

## Web UI

```sh
stackr webui
```

Host path (first match wins):

1. Installed release `stackr-webui` (or `STACKR_WEBUI`)
2. Else download that release binary; if that fails, **bun** on PATH against a source tree
3. Else **pnpm** on PATH (`pnpm install` then `pnpm run dev`)
4. Else print how to install pnpm (`stackr install pnpm --yes`) and stop

Dev checkout without a release binary:

```sh
# from a stackr git clone
export STACKR_WEBUI_DIR=/path/to/stackr/src/webui   # optional; CLI also walks up from the stackr binary
stackr webui
# or:
cd src/webui && pnpm install && pnpm run dev
# or: bun install && bun run dev
```

Nuxt binds `127.0.0.1` in the `dev` script. Open the URL Nuxt prints (usually
`http://127.0.0.1:3000`). Production output from `pnpm run build` goes to `build/webui/`.

The UI is a **scaffold**: health, apps list via CLI, mcp-server status. Full dashboard
work is still in progress.

## MCP (stdio)

Agents spawn `stackr-mcp` (or `stackr mcp`). It speaks MCP over stdin/stdout and shells
out to `stackr --json` for tools such as `list_apps` and `info_app`.

Example Cursor / Claude-style config shape:

```json
{
  "mcpServers": {
    "stackr": {
      "command": "stackr",
      "args": ["mcp"]
    }
  }
}
```

Or point `command` at `stackr-mcp` on `PATH` / `STACKR_MCP`.

## MCP (HTTP)

```sh
stackr mcp-server
# listens on http://127.0.0.1:3921/mcp by default
```

Optional `$STACKR_DIR/mcp-server.yml`:

```yaml
host: 127.0.0.1
port: 3921
```

Non-loopback hosts are refused. Status is written under `$STACKR_DIR/run/` when
`STACKR_DIR` / `--dir` is set. Webui can show the URL; it does not embed the MCP code.

## Services

```sh
stackr services --dir ~/.stackr list
stackr services --dir ~/.stackr start <id>
stackr services --dir ~/.stackr stop <id>
stackr services --dir ~/.stackr status <id>
```

Host services live under `$STACKR_DIR/services/<id>/` (for example `service.yml` with a
`start:` command). App recipes may declare `services:` in the markdown SoT; user overrides
go in `$STACKR_DIR/config/apps/<id>.yml`. Manager exit does not stop running services;
re-adopt on the next start. Runtime is early: command-type host services first.

## Desktop window

See [desktop.md](desktop.md). Same release tag as the CLI; glibc Linux only.

## Developing companions

Build, run, and test from a checkout: [development.md](development.md).
