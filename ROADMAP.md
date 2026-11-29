# Roadmap

Where stackr is headed. [SPEC.md](SPEC.md) is the source of truth;
[docs/decisions.md](docs/decisions.md) records why things are the way they are.

## Done (0.0.1)

Milestones M0–M4 from SPEC §14: app files and core sync, the runner with PATH refresh,
plans and locking, version checks and pins, `github-release`, `doctor` and `setup`, external
stacks, self-update, skills, the release pipeline, and the Docker E2E. Since then: the
`devbox` source, 44 core apps that persist with `/nix` + `$HOME`, minisign-signed
`SHA256SUMS` (the public key in the repo is still the placeholder), and the Linux
`stackr-gui` window. `scripts/install-gui.sh` builds that window from a checkout.

## Next

- **Cut `v0.0.1`.** Generate the minisign key, commit `crates/stackr-core/minisign.pub`,
  put `STACKR_SIGNING_KEY` and `STACKR_SIGNING_PASSWORD` on the `release` environment, then
  push the tag. Steps: [docs/release.md](docs/release.md). The workflow will not sign
  a release while the public key is the placeholder.
- **crates.io name.** `stackr` is taken, so the `stackr` package is `publish = false`. Pick a
  crate name (owner decision) to enable `cargo install <name>`.
- **First release.** Tag `v0.0.1`, confirm `install.sh`, the npm package
  `@jasenmichael/stackr` and the archives on Linux and macOS.
- **macOS in CI.** Linux is the tested path today. Run the core-apps E2E on macOS too.
- **fish support for `env.sh`.** Only POSIX shells (bash, zsh, sh) source it today.
- **Shadowing in `doctor`.** Warn when an app's command is shadowed by another one earlier
  on PATH (for example a mise shim in front of Devbox's `node`).
- **More `check` coverage** for script apps that have no shorthand (docker, ollama,
  tailscale, hermes).

## Later

- **`stackr serve`** (SPEC §13.1): a JSON API and an HTMX web UI in the same binary
  (axum, SSE log streaming), bound to `127.0.0.1` with a token when exposed.
- **`stackr-gui`** (SPEC §13.2): the desktop window is in the repo (`cargo run -p stackr-gui`).
  It runs the `stackr` CLI and does not link `stackr-core`. `scripts/install-gui.sh` builds
  this checkout into `~/.local/bin`. Still later: a published GUI binary.
- **Companion installers** (SPEC §13.3): `stackr gui` launches the window and, when
  `stackr-gui` is missing, runs `scripts/install-gui.sh` (the checkout next to the binary,
  or a clone of tag `v` plus this version). Still later: `stackr install gui`, `stackr webui`,
  `scripts/install-webui.sh`, and a checksum-verified published GUI binary. The ids `webui`
  and `gui` are already reserved.
- **`stackr-troubleshoot` skill**: reads `doctor --json` and the logs (SPEC §11.2).
- **More sources:** `deb` and `appimage` (SPEC §4.3).

## Open questions (SPEC §16)

- macOS in v1, or Linux-only first? (Code supports macOS; testing is Linux-first.)
- Should stackr refuse to run as root, or only warn? (It warns today.)
- Apps researched but not added, waiting on the owner: `openbot` (several unrelated projects
  share the name), `grokbot` (only an unofficial npm CLI), `pi-durable` (a library, not a
  CLI). Details in docs/decisions.md.
