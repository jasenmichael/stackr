# Development

How to run stackr **from source**, work on each package, test, and contribute back.
Users who only install releases can ignore this page — use [guide.md](guide.md).

## Prod vs dev

| | Production | Development |
| --- | --- | --- |
| How you get it | `curl` install script, `cargo install stackr-cli`, or `npm i -g @jasenmichael/stackr` | `git clone` + `cargo` / `pnpm` from the repo |
| `stackr` on `PATH` | Yes (`~/.local/bin` or cargo/npm bin dir) | No — run from the project (`cargo run --manifest-path src/Cargo.toml -p stackr-cli -- …` or `./build/stackr/debug/stackr`) |
| Packages (gui, webui, mcp, …) | First `stackr <name>` downloads the matching release into `~/.local/bin` (on `PATH`) | Checkout CLI cargo-builds into `build/stackr/` (or runs Nuxt from `src/stackr-webui`). Never installs those bins onto `PATH` |
| Must be in project dir | No | Yes |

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

Optional (contributors only): root [`mise.toml`](../mise.toml) pins Rust/Node and wraps
`doctor` / `lint` / `test` / website tasks. **Users never need mise to run stackr** —
releases are curl / cargo / npm, and mise is also an optional core app.

Work on branch `development`. Do not push feature work to `main`. Keep iterating on
`development` without a PR — that does **not** start CI. When you are ready for the
long check, open a **non-draft** PR into `main` (or mark a draft ready). Draft PRs
into `main` skip CI.

## Repository map

```text
src/stackr-core/     library (all behavior; no TTY/prompts)
src/stackr/          stackr CLI (package stackr-cli)
src/stackr-gui/      Linux window
src/stackr-mcp/      stdio MCP
src/stackr-mcp-server/
src/stackr-services/
src/stackr-webui/           Nuxt package UI
src/stackr-website/         this docs site (Docus)
src/npm/             @jasenmichael/stackr
docker/              all Dockerfiles + compose
docs/                human docs (copied into the site)
build/               outputs: stackr, stackr-website, stackr-webui, …
```

Cargo workspace root: [`src/Cargo.toml`](../src/Cargo.toml) (git root is not a Cargo
project). Target dir: `build/stackr` via [`src/.cargo/config.toml`](../src/.cargo/config.toml).
From the git root use `--manifest-path src/Cargo.toml` or `mise run …`.
`dist-workspace.toml` stays at the git root (`members = ["cargo:src"]`). Docker ignore
rules: [`docker/.dockerignore`](../docker/.dockerignore) with
`docker build … --ignorefile docker/.dockerignore`. License: root
[`LICENSE`](../LICENSE) — **GPL-3.0-only**.

## CLI (`stackr-cli`)

```sh
cargo build --manifest-path src/Cargo.toml -p stackr-cli
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- list
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- --dir "$(mktemp -d)" app validate
./build/stackr/debug/stackr --help
```

Release binary: `cargo build --release --manifest-path src/Cargo.toml -p stackr-cli` →
`build/stackr/release/stackr`.

Do **not** copy `build/stackr/*/stackr` onto `PATH` while developing — that mixes prod and
dev. Use `cargo run` or the path under `build/` explicitly.

## Library (`stackr-core`)

```sh
cargo test --manifest-path src/Cargo.toml -p stackr-core
cargo doc --manifest-path src/Cargo.toml -p stackr-core --no-deps --open
```

No binary. Core apps are embedded from `src/stackr-core/core-apps` (root `core-apps` is a
symlink). Agent skills live in repo-root `skills/` and are installed with `npx skills` or
`stackr skills` (which drives `npx skills`; ADR 0005).

## Desktop (`stackr-gui`)

Linux only for the window. Headers:

```sh
sudo apt install build-essential pkg-config libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev mesa-vulkan-drivers
```

```sh
cargo run --manifest-path src/Cargo.toml -p stackr-cli -- gui   # preferred
cargo run --manifest-path src/Cargo.toml -p stackr-gui
cargo run --manifest-path src/Cargo.toml -p stackr-gui -- --dir /path/to/stackr-dir
cargo test --manifest-path src/Cargo.toml -p stackr-gui         # no window
```

Checkout finds/builds `build/stackr/{debug,release}/stackr-gui`. Prod `stackr gui`
installs from the GitHub Release onto `PATH`. Pages, actions, and settings surfaces
(edit/save stackr.yml + mcp-server.yml, MCP Start/Stop on Settings, config paths, structured User config + standalone service forms) match the web UI —
[desktop.md](desktop.md).

## MCP stdio (`stackr-mcp`)

```sh
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- mcp
cargo run -q --manifest-path src/Cargo.toml -p stackr-mcp
cargo test --manifest-path src/Cargo.toml -p stackr-mcp
```

## MCP HTTP (`stackr-mcp-server`)

```sh
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- mcp-server -- --dir ~/.stackr
# → http://127.0.0.1:3921/mcp
```

## Services (`stackr-services`)

```sh
cargo run -q --manifest-path src/Cargo.toml -p stackr-cli -- services -- --dir ~/.stackr list
cargo test --manifest-path src/Cargo.toml -p stackr-services
```

## Web UI (`src/stackr-webui`)

```sh
cargo run --manifest-path src/Cargo.toml -p stackr-cli -- webui   # preferred from checkout
# or:
cd src/stackr-webui
pnpm install                            # or bun install
pnpm run dev                            # http://127.0.0.1:7437 (PORT / NITRO_PORT override)
pnpm run build                          # → build/stackr-webui/
```

Same pages/actions/settings as the desktop window — [webui.md](webui.md).

## Docs website (`src/stackr-website`)

Edit files under `docs/` (and `CHANGELOG.md`). The site **generates** `content/docs` on
dev/build — do not edit that tree by hand.

```sh
cd src/stackr-website
npm install
npm run dev                  # http://127.0.0.1:7438 — regenerates content first
npm run generate             # → build/stackr-website/public
```

Landing page: `src/stackr-website/content/index.md`. Brand theme (dark default + light option;
pink `#F3C6B6` / turquoise `#2EC4B6` / ginger `#D9621C`, IBM Plex):
`src/stackr-website/app.css` + `src/stackr-website/app.config.ts` — same ink as gui/webui.

## npm package (`src/npm`)

Published by the release job. Version locksteps with `VERSION`. Local changes: edit
`src/npm/package.json` and keep `selfupdate::NPM_PACKAGE` in sync (test covers name).

## Tests

Local gate (the `pre-push` hook after `mise run setup`; PR CI runs the cargo parts):

```sh
mise run lint   # fmt + clippy, plus version-bump / npm / release-script tests and
                #   check-cli-archive-contract.sh (CI's lint job runs fmt + clippy only)
mise run test   # unit + integration; no network, no Docker E2E
# or:
cargo fmt --check --manifest-path src/Cargo.toml
cargo clippy --manifest-path src/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src/Cargo.toml
```

Host needs for tests: [.agents/docs/testing.md](../.agents/docs/testing.md).

Docker E2E is local-only (not CI). Stage before a release — [release.md](release.md):

```sh
tests/e2e/core-apps/run.sh
E2E_FULL=1 tests/e2e/core-apps/run.sh
```

## Mock release artifacts

See earlier sections in git history / release docs for `dist build` and package packs.
Package pack script: `scripts/pack-webui-release.sh`. Signing: [release.md](release.md).

## Contribute

1. Branch from `development`.  
2. Keep changes small; match existing style (`rustfmt`, clippy `-D warnings`).  
3. Add/adjust tests with behavior changes. No network in unit/integration tests.  
4. Update `docs/` when user-facing behavior changes (this site reads those files).  
5. When ready, open a non-draft PR into `main`. That one-time CI: fmt, clippy, `cargo test`.  
6. Squash-merge is the workspace default; version bumps come from conventional commits
   via `.github/workflows/version.yml` on merge to `main`.

Do not commit secrets. Do not edit `VERSION` by hand. Version bumps are
`node scripts/workspace/version-bump.mjs` (CI Version job), not the CLI. Definition of
done: AGENTS.md.
Contributions are under the same **GPL-3.0-only** license as the project.

## Package quick reference

| Package | Dev command | Output |
| --- | --- | --- |
| stackr-cli | `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- …` | `build/stackr/…/stackr` |
| stackr-core | `cargo test --manifest-path src/Cargo.toml -p stackr-core` | (lib) |
| stackr-gui | `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- gui` | `build/stackr/…/stackr-gui` |
| stackr-mcp | `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- mcp` | binary under `build/stackr/` |
| stackr-mcp-server | `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- mcp-server` | binary under `build/stackr/` |
| stackr-services | `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- services -- …` | binary under `build/stackr/` |
| webui | `cargo run --manifest-path src/Cargo.toml -p stackr-cli -- webui` | Nuxt from `src/stackr-webui` |
| website | `cd src/stackr-website && npm run dev` | `build/stackr-website` on generate |
