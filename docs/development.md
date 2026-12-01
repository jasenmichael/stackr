# Development

How to run stackr **from source**, work on each package, test, and contribute back.
Users who only install releases can ignore this page — use [guide.md](guide.md).

## Clone and tools

```sh
git clone https://github.com/jasenmichael/stackr.git
cd stackr
```

| Need | Version / notes |
| --- | --- |
| Rust | 1.89+ ([rustup](https://rustup.rs)) |
| Node | 22+ for docs site; 18+ enough for webui |
| pnpm or bun | webui (and bun optional for release compile) |
| Linux desktop libs | only if you build `stackr-gui` |

Optional: `mise run setup` links agent skills; `mise run doctor` checks workspace layout.

Work on branch `development`. Open PRs into `main`. Do not push feature work to `main`.

## Repository map

```text
src/stackr-core/     library (all behavior; no TTY/prompts)
src/stackr/          stackr CLI (package stackr-cli)
src/stackr-gui/      Linux window
src/stackr-mcp/      stdio MCP
src/stackr-mcp-server/
src/stackr-services/
src/webui/           Nuxt package UI
src/website/         this docs site (Docus)
src/npm/             @jasenmichael/stackr
docker/              all Dockerfiles + compose
docs/                human docs (copied into the site)
build/               outputs: stackr, website, webui, …
```

Cargo workspace root: `Cargo.toml` (must stay at repo root). Target dir: `build/stackr`
(`.cargo/config.toml`). `dist-workspace.toml` and `.dockerignore` also stay at the repo root
(cargo-dist / Docker context). License: root [`LICENSE`](../LICENSE) — **GPL-3.0-only**.

## CLI (`stackr-cli`)

```sh
cargo build -p stackr-cli
cargo run -q -p stackr-cli -- list
cargo run -q -p stackr-cli -- --dir "$(mktemp -d)" app validate
./build/stackr/debug/stackr --help
```

Release binary: `cargo build --release -p stackr-cli` → `build/stackr/release/stackr`.

## Library (`stackr-core`)

```sh
cargo test -p stackr-core
cargo doc -p stackr-core --no-deps --open
```

No binary. Core apps and skills are embedded from `src/stackr-core/core-apps` and
`skills/` (root `core-apps` / `skills` are symlinks).

## Desktop (`stackr-gui`)

Linux only for the window. Headers:

```sh
sudo apt install build-essential pkg-config libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev mesa-vulkan-drivers
```

```sh
cargo run -p stackr-gui
cargo run -p stackr-gui -- --dir /path/to/stackr-dir
cargo test -p stackr-gui          # no window
```

Finds CLI via `STACKR_BIN`, sibling of the gui binary, then `PATH`.
`scripts/install-gui.sh` installs from this checkout into `~/.local/bin`.

## MCP stdio (`stackr-mcp`)

```sh
cargo run -q -p stackr-mcp
cargo test -p stackr-mcp
# smoke: echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | cargo run -q -p stackr-mcp
```

## MCP HTTP (`stackr-mcp-server`)

```sh
cargo run -q -p stackr-mcp-server -- --dir ~/.stackr
# → http://127.0.0.1:3921/mcp
```

## Services (`stackr-services`)

```sh
cargo run -q -p stackr-services -- --dir ~/.stackr list
cargo test -p stackr-services
```

## Web UI (`src/webui`)

```sh
cd src/webui
pnpm install                 # or bun install
pnpm run dev                 # http://127.0.0.1:3000
pnpm run build               # → build/webui/
```

Via CLI from a checkout (after `cargo build -p stackr-cli`):

```sh
export PATH="$PWD/build/stackr/debug:$PATH"
stackr webui                 # uses src/webui or STACKR_WEBUI_DIR
```

## Docs website (`src/website`)

Edit files under `docs/` (and `CHANGELOG.md`). The site **generates** `content/docs` on
dev/build — do not edit that tree by hand.

```sh
cd src/website
npm install
npm run dev                  # http://localhost:3000 — regenerates content first
npm run generate             # → build/website/public
```

Landing page: `src/website/content/index.md`. Brand theme (dark zinc + green, IBM Plex):
`src/website/app.css` + `src/website/app.config.ts` — same ink as gui/webui.

## npm package (`src/npm`)

Published by the release job. Version locksteps with `VERSION`. Local changes: edit
`src/npm/package.json` and keep `selfupdate::NPM_PACKAGE` in sync (test covers name).

## Tests

PR checks:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Host needs for `cargo test`: [.agents/docs/testing.md](../.agents/docs/testing.md).

Docker E2E (slow; after merge to `main`, not while iterating):

```sh
docker build -f docker/stack-example/Dockerfile -t stackr-stack-example .
tests/e2e/core-apps/run.sh debian:bookworm
```

## Mock release artifacts

See earlier sections in git history / release docs for `dist build` and package packs.
Package pack script: `scripts/pack-webui-release.sh`. Signing: [release.md](release.md).

## Contribute

1. Branch from `development`.  
2. Keep changes small; match existing style (`rustfmt`, clippy `-D warnings`).  
3. Add/adjust tests with behavior changes. No network in unit/integration tests.  
4. Update `docs/` when user-facing behavior changes (this site reads those files).  
5. Open a PR into `main`. CI: fmt, clippy, `cargo test`.  
6. Squash-merge is the workspace default; version bumps come from conventional commits
   via `.github/workflows/version.yml` on merge to `main`.

Do not commit secrets. Do not edit `VERSION` by hand. Definition of done: AGENTS.md.
Contributions are under the same **GPL-3.0-only** license as the project.

## Package quick reference

| Package | Dev command | Output |
| --- | --- | --- |
| stackr-cli | `cargo run -p stackr-cli -- …` | `build/stackr/…/stackr` |
| stackr-core | `cargo test -p stackr-core` | (lib) |
| stackr-gui | `cargo run -p stackr-gui` | `build/stackr/…/stackr-gui` |
| stackr-mcp | `cargo run -p stackr-mcp` | binary |
| stackr-mcp-server | `cargo run -p stackr-mcp-server` | binary |
| stackr-services | `cargo run -p stackr-services -- --dir …` | binary |
| webui | `cd src/webui && pnpm run dev` | `build/webui` on build |
| website | `cd src/website && npm run dev` | `build/website` on generate |
