# Web UI

`stackr webui` starts the local control plane (`stackr-webui`). It binds to loopback.
It shells out to the `stackr` CLI for every action — same commands as the desktop
window. It does not link `stackr-core` for mutate.

## Install / run

**Production** (bins on `PATH`):

```sh
stackr webui
```

After curl / cargo / npm put `stackr` on `PATH`, the first `stackr webui` installs the
matching release `stackr-webui` binary into `~/.local/bin` (same idea as `stackr gui`).
Open the URL it prints (loopback).

**Development** (project dir only — never a release binary / never on `PATH`):

```sh
cargo run -p stackr-cli -- webui
# or:
cd src/webui && pnpm install && pnpm run dev
```

Checkout always runs Nuxt from `src/webui` (bun or pnpm). It sets `STACKR_BIN` to the
running CLI. It does **not** use `~/.local/bin/stackr-webui` or download a release.

pnpm 10+ ignores package build scripts until allowlisted. This tree ships
`pnpm-workspace.yaml` with `allowBuilds.esbuild: true`. If you still see
`ERR_PNPM_IGNORED_BUILDS`, run `pnpm approve-builds --all` once.

```sh
pnpm run build        # → build/webui/
pnpm run preview
```

Optional: `STACKR_WEBUI_DIR`, `STACKR_DIR`, `STACKR_BIN`. `$STACKR_DIR/webui.yml` is
reserved for future settings.

## Pages (same as desktop)

| Page | What you can do |
| --- | --- |
| **Dashboard** | Metrics; attention list; Refresh versions; Update all; Install missing |
| **Apps** | Search + filters; expand for `info --json`; Enable / Disable / Install / Update / Check / Reinstall / Uninstall / Purge; Pin; **user config** form (`config/apps/<id>.yml`) |
| **Setup** | Pick enabled set by category; purge choices; Review plan → `stackr setup` |
| **Stacks** | Add (path/git, ref, subdir, name, enable, conflict); Sync / replace; Remove / purge files |
| **Services** | List; Start / Stop; expand for **service.yml** path + contents; MCP status |
| **Doctor** | List issues; run one fix after plan confirm |
| **Settings** | Directory + CLI; Check / Update stackr; **effective stackr.yml**; **config path inventory** |

### Settings / config APIs

| Endpoint | Role |
| --- | --- |
| `GET /api/settings` | dir, bin, effective `stackr.yml`, path exists flags |
| `GET /api/apps/:id` | `info --json`, recipe path, user config |
| `PUT /api/apps/:id/user-config` | write allowlisted `config/apps/<id>.yml` |
| `GET /api/services/:id` | `service.yml` path + raw + status |
| `POST /api/run` | allowlisted CLI argv (dry-run then `--yes`) |

`POST /api/run` roots: `enable`, `disable`, `install`, `uninstall`, `update`, `check`,
`setup`, `stack`, `core`, `app`, `doctor`.

Nav order: Dashboard → Apps → Setup → Stacks → Services → Doctor → Settings.

**Look:** same dark zinc + green brand as `stackr-gui` and the docs site (IBM Plex).

Desktop-only: preferred editor preference file, in-window sudo password, full-screen run
log. Web uses browser confirm + plan text; user config is an in-page form.

## Related

- [desktop.md](desktop.md) — same capabilities in the window  
- [apps.md](apps.md) — recipe + user config  
- [services.md](services.md) — host services and CLI  
- [packages.md](packages.md) — release install vs checkout  
- [agents.md](agents.md) — MCP next to webui  
- [development.md](development.md) — package layout  
