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

`list` prints TSV: `id\tstatus\tkind` where `kind` is `core` | `host` | `app`.

## Three kinds

### 1. Core services

Built into `stackr-services` (always listed by the CLI for agents/scripts).

| id | What |
| --- | --- |
| `mcp-server` | HTTP MCP (`stackr-mcp-server`). Config: `$STACKR_DIR/mcp-server.yml`. Status: `run/mcp-server.yml`. |

**UI:** Start/Stop and edit `mcp-server.yml` on **Settings only** (gui and webui). The
Services page does not show `mcp-server`. More core packages can join the CLI list later
(same Start/Stop path).

### 2. Standalone services

Not a stackr app — only the process. Folder per id:

```text
$STACKR_DIR/services/<id>/
  service.yml
```

```yaml
name: my-api
start: my-api --port 8080
cwd: ~/projects/my-api
port: 8080
pre_start: echo preparing   # optional
post_start: curl -sf http://127.0.0.1:8080/health || true
pre_stop: echo draining
post_stop: echo cleaned     # after kill — preferred name for “after stop”
```

### 3. App services (markdown SoT)

`exposes` is the **catalog**; `services:` holds the **process**. They are linked.

- PATH kinds (`cli` / `gui`, or a bare string) name binaries for humans/agents and
  for the installed probe. They do not start/stop anything.
- Service kinds (`webui` / `api` / `openapi` / `mcp`) are **link-only** — they must
  set `service:` to a `services:` id. Those links are what `stackr-services` uses
  to know which app processes exist and can be started/stopped on a port.
- Define the process (`start`, port, hooks, optional `label`) only under `services:`.
  List ids look like `app/svc`.

An app may declare **multiple** services (ports / processes):

```yaml
exposes:
  - myapp                              # shorthand: kind cli
  - { kind: webui, service: default }  # start/stop via stackr-services
  - { kind: api, service: api }
services:
  - id: default
    label: My App Web UI   # optional; UIs show this
    type: webui            # webui | api | openapi | mcp
    start: myapp ui --port 4096
    port: 4096
    url: http://127.0.0.1:4096/
  - id: api
    label: My App API
    type: api
    start: myapp api --port 4097
    port: 4097
    url: http://127.0.0.1:4097/
    pre_start: …
    post_start: …
    pre_stop: …
    post_stop: …
```

If a recipe only declares `services:`, load synthesizes matching `exposes`
links and `stackr app validate` warns. Core apps declare both sides explicitly.

List ids: `app/svc` (example: `pi-pocket/default`, `opencode/default`). User
overrides (port, cwd, `service_env`): `$STACKR_DIR/config/apps/<id>.yml` — see
[apps.md](apps.md).

### Lifecycle hooks

| Hook | When |
| --- | --- |
| `pre_start` | Before spawn |
| `post_start` | After successful spawn |
| `pre_stop` | Before kill |
| `post_stop` | After kill (cleanup) |

### Health

Optional `health: http://127.0.0.1:<port>/…` on app `services:` or standalone
`service.yml`. After start (and hooks), stackr-services polls with `curl -sf` until
success or timeout (~3s); failure kills the process and fails the start. While the
pid is alive, `status` returns `unhealthy` if the URL does not return 2xx, else
`running`.

## Runtime files

Pids / status under `$STACKR_DIR/run/`. Do not hand-edit.

## Agents

An agent with a shell can run the same `stackr services` commands. MCP tools for
services may be added later; until then use CLI. [agents.md](agents.md).

## Front ends

Both UIs share the Services + Settings contract
([.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md)):

| Action | Desktop | Web UI |
| --- | --- | --- |
| List app + standalone (hide `mcp-server`) | yes | yes |
| Start / Stop listed services | yes | yes |
| View / edit standalone `service.yml` | Config form + Save / Cancel / Delete; Open in editor optional | Config form + Save / Cancel / Delete |
| Create standalone service | Add service → form → Save (no disk until Save) | same |
| App service overrides | User config on Apps | User config on Apps |
| MCP (`mcp-server.yml` + Start/Stop + URL) | Settings only | Settings only |

## Status

Command-type **core** (CLI), **standalone**, and **app** services work today.
Docker/compose/systemd backends and richer dashboards are later (SPEC §12b / ROADMAP).
