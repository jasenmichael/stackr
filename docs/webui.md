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

Dark shell mirroring the desktop window nav: **Dashboard**, **Apps**, **Stacks**,
**Services**, **Doctor**, **Settings**. API routes shell out to the `stackr` CLI
(`STACKR_BIN`, then `~/.local/bin/stackr`, then `build/stackr/{debug,release}/stackr`,
then `PATH`). `stackr webui` via bun/pnpm sets `STACKR_BIN` to the running CLI.

From a git checkout, `stackr services|mcp|mcp-server` prefer workspace binaries under
`build/stackr/{debug,release}/` (and `cargo build -p …` if missing). They do **not**
download a GitHub Release unless you are not in a checkout.

**Apps:** click a row to expand details; Enable / Disable / Install / Update / Check /
Uninstall run via `POST /api/run` (`stackr … --yes`). Confirm in the browser first.

Services: start/stop host services. MCP status on the Services page. Websockets and
richer plan preview come later (SPEC §12b).

**Look:** same dark zinc + green brand as `stackr-gui` and the docs site (IBM Plex).

## Related

- [services.md](services.md) — host services and CLI  
- [packages.md](packages.md) — release install  
- [agents.md](agents.md) — MCP next to webui  
- [development.md](development.md) — package layout  
