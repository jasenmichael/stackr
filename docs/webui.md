# Web UI

`stackr webui` starts the local control plane (`stackr-webui`). Loopback only. Shells
out to the `stackr` CLI — same commands as the desktop window.

**UI contract (gui ≡ webui):** [.agents/docs/spec-ui.md](../.agents/docs/spec-ui.md).
Same pages, same Dashboard elements (Versions + Apps/Enabled/Installed/Missing/Updates/Doctor/Services up), same actions. This page is the install/run guide.

Browser tab icon: `/favicon.ico` + `/favicon.png` + `/icon.png` (pink/turquoise/ginger stack mark
— bump `?v=` after regenerating). Sidebar matches desktop: brand + panel toggle at top;
SVG nav icons; drag-resize; icon rail when narrow (≤148px, snap on release); **Light/Dark**
toggle + Settings + GitHub footer; dir + app counts. Dark default; brand pink / turquoise
`#2EC4B6` / ginger `#D9621C` (alerts use turquoise).

## Install / run

**Production:** `stackr webui` (release binary on `PATH`).

**Development:**

```sh
cargo run -p stackr-cli -- webui
# or: cd src/webui && pnpm install && pnpm run dev
```

Checkout always runs `src/webui` (bun/pnpm); never a PATH release binary.
`pnpm-workspace.yaml` allowlists `esbuild` builds.

## Pages

Same order and abilities as desktop: Dashboard → Apps → Setup → Stacks → Services →
Doctor → Settings.

| Page | Notes |
| --- | --- |
| **Dashboard** | Same tiles and Versions controls as desktop |
| **Apps** | Same as desktop: search/Refresh; status chips; Refresh versions / Update all; Category; Sort; Stack; always-visible card actions; expand for info / Validate / Enable+install / Diff/Reset / pin / user-config form |
| **Services** | New host stub; host Config form (name/start/cwd/port/hooks); Start/Stop; core → MCP settings; app → User config on Apps |
| **Settings** | Edit/save `stackr.yml`; MCP host/port save + **Start/Stop mcp-server**; skills install; path inventory (`webui.yml` reserved/unused); appearance note (theme toggle in sidebar). Same contract as desktop (gui also offers Open in editor) |

### APIs

| Endpoint | Role |
| --- | --- |
| `POST /api/run` | Allowlisted CLI argv + dry-run |
| `GET /api/settings` | dir, bin, effective stackr.yml, paths |
| `PUT /api/config/stackr-yml` | save user-edited stackr.yml |
| `GET/PUT /api/config/mcp-server` | mcp-server.yml |
| `POST /api/mcp-server` | start/stop HTTP MCP |
| `GET/PUT /api/apps/:id` (+ `user-config`) | info + overrides |
| `GET/PUT /api/services/:id` | service.yml + status |

## Related

[desktop.md](desktop.md) · [apps.md](apps.md) · [services.md](services.md) ·
[agents.md](agents.md) · [packages.md](packages.md) · [development.md](development.md)
