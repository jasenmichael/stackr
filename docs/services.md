# Services

`stackr-services` manages long-running processes. **Stopping the manager does not stop
services**; they keep running and can be re-adopted on the next command.

```sh
stackr services --dir ~/.stackr list
stackr services --dir ~/.stackr start <id>
stackr services --dir ~/.stackr status <id>
stackr services --dir ~/.stackr stop <id>
```

`--dir` / `STACKR_DIR` is required (the manager needs a stackr directory).

## Two kinds

### 1. Host services

Folder per id:

```text
$STACKR_DIR/services/<id>/
  service.yml
```

```yaml
name: my-api
start: my-api --port 8080
cwd: ~/projects/my-api
port: 8080
```

### 2. App services (markdown SoT)

In an app’s frontmatter:

```yaml
services:
  - id: default
    type: webui          # webui | api | openapi | mcp
    start: opencode serve --hostname 127.0.0.1 --port 4096
    port: 4096
    url: http://127.0.0.1:4096/
```

User overrides (port, cwd, `service_env`): `$STACKR_DIR/config/apps/<id>.yml` —
see [apps.md](apps.md).

## Runtime files

Pids / status under `$STACKR_DIR/run/`. Do not hand-edit.

## Agents

An agent with a shell can run the same `stackr services` commands. MCP tools for
services may be added later; until then use CLI. [agents.md](agents.md).

## Front ends

Both UIs share the Services page (desktop Ctrl+5):

| Action | Desktop | Web UI |
| --- | --- | --- |
| List / Start / Stop | yes | yes (`/api/services`) |
| Show `service.yml` path | on card | expand row |
| Open / view `service.yml` | Open service.yml (editor) | expand shows raw file |
| MCP status | Settings / docs | Services card + `run/mcp-server.yml` |

App-declared services: edit overrides on the **Apps** page → user config
(`config/apps/<id>.yml`). See [apps.md](apps.md) and [desktop.md](desktop.md) /
[webui.md](webui.md).

## Status

Command-type host services work today. Docker/compose/systemd backends and richer
dashboards are later (SPEC §12b / ROADMAP).
