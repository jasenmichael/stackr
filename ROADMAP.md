# Roadmap

Where stackr is headed. [SPEC.md](SPEC.md) is the source of truth;
[decisions.md](.agents/docs/decisions.md) records why things are the way they are.

## Done (through 0.3.0)

Milestones M0–M4 from SPEC §14: app files and core sync, the runner with PATH refresh,
plans and locking, version checks and pins, `github-release`, `doctor` and `setup`, external
stacks, self-update, skills, the release pipeline, and the Docker E2E. Also: the `devbox`
source, core apps that persist with `/nix` + `$HOME`, a real minisign public key, the
Linux `stackr-gui` window, docs site on GitHub Pages, and packages
(`stackr-mcp`, `stackr-mcp-server`, `stackr-services`, `src/stackr-webui`) with `services:` on app
md and user `config/apps/<id>.yml` (change 0008 / ADR 0004 / SPEC §12b). **GPL-3.0-only**;
flat `src/` + `docker/`; Rust release signing; package archives on the same tag; Services UI;
webui dark shell; shared brand theme. Tags through `v0.3.0` exist.

## Next

- **Land `v0.4.0`.** PR #11 is complete: gui ≡ webui; brand; structured User config +
  standalone service editors; draft-then-save Add service; MCP **Settings only**. Merge →
  version workflow tags `v0.4.0`. Steps: [docs/release.md](docs/release.md). `VERSION` on
  the branch stays at the last tag (`0.3.0`) until merge.
- **Harden packages.** Real MCP tools, richer services lifecycle, webui mutate plans +
  websockets; Bun `--compile` for webui when it sticks.
- **macOS PR CI.** PR `cargo test` is Linux-only. Release still ships
  `aarch64-apple-darwin` / `x86_64-apple-darwin` CLI archives via cargo-dist.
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
