# Web UI

`stackr webui` starts the local control plane (`stackr-webui`). It binds to loopback. It
runs the `stackr` CLI for app data; it does not link `stackr-core` for mutate.

## Run (users)

```sh
stackr webui
```

Host path (first win):

1. Installed release binary / `STACKR_WEBUI`
2. Download matching release binary; on failure try **bun** against source
3. Else **pnpm** (`pnpm install` then `pnpm run dev`)
4. Else tell you to `stackr install pnpm --yes`

Open the URL Nuxt prints (dev default `http://127.0.0.1:3000`).

## Run from source

```sh
cd src/webui
pnpm install          # or: bun install
pnpm run dev          # or: bun run dev
```

pnpm 10+ ignores package build scripts until allowlisted. This tree ships
`pnpm-workspace.yaml` with `allowBuilds.esbuild: true` (Nuxt/Vite need it).
If you still see `ERR_PNPM_IGNORED_BUILDS`, run `pnpm approve-builds --all`
once, or set that key yourself.

```sh
pnpm run build        # output → build/webui/
pnpm run preview
```

Point the CLI at a tree without installing a release binary:

```sh
export STACKR_WEBUI_DIR=/path/to/stackr/src/webui
stackr webui
```

Optional `$STACKR_DIR/webui.yml` for future settings. `STACKR_DIR` selects which stackr
directory the API routes query.

## What it does today

Scaffold: health check, apps list via CLI, mcp-server status / copy URL, and a
**Services** section (`GET /api/services`, `POST /api/services/:id` with
`{ "action": "start"|"stop" }`) that shells out to `stackr services`. Full dashboard
and live websockets are in progress (SPEC §12b).

## Related

- [services.md](services.md) — host services and CLI  
- [packages.md](packages.md) — release install  
- [agents.md](agents.md) — MCP next to webui  
- [development.md](development.md) — package layout  
