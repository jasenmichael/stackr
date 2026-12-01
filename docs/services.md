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

- **Desktop:** Services page in `stackr gui` (Ctrl+5). List + Start / Stop via the CLI.
- **Web UI:** Services section on the home page; API routes under `/api/services`.

## Status

Command-type host services work in the current scaffold. Docker/compose/systemd backends
and a richer dashboard are later (SPEC §12b / ROADMAP).
