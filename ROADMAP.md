# Roadmap

Where stackr is headed. [SPEC.md](SPEC.md) is the source of truth;
[decisions.md](.agents/docs/decisions.md) records why things are the way they are.

## Done (through 0.2.0)

Milestones M0–M4 from SPEC §14: app files and core sync, the runner with PATH refresh,
plans and locking, version checks and pins, `github-release`, `doctor` and `setup`, external
stacks, self-update, skills, the release pipeline, and the Docker E2E. Also: the `devbox`
source, 44 core apps that persist with `/nix` + `$HOME`, a real minisign public key, the
Linux `stackr-gui` window, docs site on GitHub Pages, and packages scaffold
(`stackr-mcp`, `stackr-mcp-server`, `stackr-services`, `src/webui`) with `services:` on app
md and user `config/apps/<id>.yml` (change 0008 / ADR 0004 / SPEC §12b). Tags through
`v0.2.0` exist. License is **GPL-3.0-only** (root `LICENSE`).

## Next

- **Land `v0.2.1`.** On `development` / PR #10: Rust release signing (no apt `minisign`);
  package archives on the same GitHub Release; `stackr webui|mcp|mcp-server|services`
  install like `stackr gui`; flat `src/<pkg>/` + matching `build/`; Docker under `docker/`;
  docs site + guide pages; rename “companions” → **packages**. Steps:
  [docs/release.md](docs/release.md).
- **Harden packages.** Real MCP tools, services lifecycle beyond stub, Nuxt webui beyond
  scaffold; Bun `--compile` for webui when it sticks.
- **macOS in CI.** Linux is the tested path today. Package/darwin archives later.
- **fish support for `env.sh`.** Only POSIX shells (bash, zsh, sh) source it today.
- **Shadowing in `doctor`.** Warn when an app's command is shadowed earlier on PATH.
- **More `check` coverage** for script apps that have no shorthand (docker, ollama,
  tailscale, hermes).

## Later

- **`stackr-troubleshoot` skill**: reads `doctor --json` and the logs (SPEC §11.2).
- **More sources:** `deb` and `appimage` (SPEC §4.3).
- **`stackr install gui|webui|…` as app ids** if we want them on the install plan path
  (commands `stackr gui` / `stackr webui` already exist).

## Open questions (SPEC §16)

- macOS in v1, or Linux-only first? (Code supports macOS; testing is Linux-first.)
- Should stackr refuse to run as root, or only warn? (It warns today.)
- Apps researched but not added, waiting on the owner: `openbot` (several unrelated projects
  share the name), `grokbot` (only an unofficial npm CLI), `pi-durable` (a library, not a
  CLI). Details in [.agents/docs/decisions.md](.agents/docs/decisions.md).
