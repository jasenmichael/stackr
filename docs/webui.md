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

**Production:** `stackr webui` (release binary on `PATH`) →
`http://127.0.0.1:7437` by default (`PORT` / `NITRO_PORT` override).

**Development:**

```sh
cargo run --manifest-path src/Cargo.toml -p stackr-cli -- webui
# or: cd src/stackr-webui && pnpm install && pnpm run dev
```

Same default port **7437** (not 3000). Checkout always runs `src/stackr-webui`
(bun/pnpm); never a PATH release binary. `pnpm-workspace.yaml` allowlists `esbuild`
builds.

## Pages

Same order and abilities as desktop: Dashboard → Apps → Setup → Stacks → Services →
Doctor → Settings.

| Page | Notes |
| --- | --- |
| **Dashboard** | Same tiles and Versions controls as desktop; attention = enabled but not installed, or a broken app file |
| **Apps** | Same as desktop: search/Refresh; status chips; Refresh versions / Update all; Category; Sort; Stack; always-visible card actions; expand for info / Validate / Enable+install / Diff/Reset / pin / user-config form |
| **Services** | Add service (form → Save); standalone Config form; Start/Stop; app → User config. MCP on Settings only |
| **Settings** | Edit/save `stackr.yml`; MCP host/port save + **Start/Stop mcp-server**; host profile, providers editor, cache; **Packages** list/add/remove (`stackr.yml` `packages:`), **Install now** (`stackr install-package`) and **Apply packages** (`stackr apply`), both behind a dry-run plan confirm; **Search** (`GET /api/packages/search?q=` → `stackr search --json`) lists hits by manager with **Add** (name to `packages:`) and **Install** (`install-package --provider <hit's manager>`, or `enable --install` for stackr app hits); skills list/add/remove/update/sync (`stackr.yml` `skills:` + npx); path inventory (`webui.yml` reserved/unused); appearance note (theme toggle in sidebar). Same contract as desktop (gui also offers Open in editor) |

### APIs

| Endpoint | Role |
| --- | --- |
| `POST /api/run` | Allowlisted CLI argv + dry-run. Requires bearer auth; never accepts `sudoPassword`. |
| `WS /ws/run` | Authenticated live mutate stream: client sends `{type:"run",args,sudoPassword?}`; server emits JSON `{type:"line"\|"done"\|"error",…}` (stdout/stderr lines). |
| `GET /api/run-stream` | Authenticated SSE fallback when WebSocket is blocked (`?args=` JSON array; no sudo password). |
| `GET /api/packages/search?q=` | `stackr --json search <q>` hits (query must look like a package name) |
| `GET /api/settings` | dir, bin, effective stackr.yml, `skills`, `packages`, `providers`, host, cache, paths |
| `PUT /api/config/stackr-yml` | save user-edited stackr.yml |
| `GET/PUT /api/config/mcp-server` | mcp-server.yml |
| `POST /api/mcp-server` | start/stop HTTP MCP |
| `GET/PUT /api/apps/:id` (+ `user-config`) | info + overrides |
| `GET/PUT /api/services/:id` | service.yml + status |

Mutating actions (`stackrRun`) stream CLI output into a fixed **Run log** panel (WebSocket
first, then SSE, then POST). Dry-run plans stay on `POST /api/run`.

At each Web UI start, stackr replaces `$STACKR_DIR/run/webui.token` with a random
256-bit token and mode `0600`. The server injects it into the same-origin SSR payload;
there is no token HTTP endpoint. The UI sends bearer auth on every non-GET `/api/**`
request and the SSE fallback. Browser WebSockets carry the token in a private
subprotocol because the WebSocket API cannot set custom headers. Every request (pages,
assets, and GET `/api/**` reads included) must carry a loopback `Host`
(`localhost`, `127.x.x.x`, `[::1]`); a supplied `Origin` must match it. Other hosts get
`403`, which blocks DNS-rebinding reads of settings or of the page that carries the
token. Same-user local clients may read the token file and send
`Authorization: Bearer <token>`.

### Sudo

Same contract as the desktop window. After you confirm a plan that lists `sudo_apps`, the
UI asks for your sudo password (`type=password`). The server runs the CLI with
`STACKR_SUDO_PASSWORD_STDIN=1` and feeds that one line when stderr shows `sudo needed:`.
The password is not stored and is scrubbed from captured output (never written to the live
log). It is sent once in the authenticated WebSocket `run` message. Plain HTTP POST and
SSE requests never accept it.

## Related

[desktop.md](desktop.md) · [apps.md](apps.md) · [services.md](services.md) ·
[agents.md](agents.md) · [packages.md](packages.md) · [development.md](development.md)
