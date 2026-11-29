# Roadmap

Where stackr is headed. [SPEC.md](SPEC.md) is the source of truth;
[docs/decisions.md](docs/decisions.md) records why things are the way they are.

## Done (0.1.0)

Milestones M0–M4 from SPEC §14: app files and core sync, the runner with PATH refresh,
plans and locking, version checks and pins, `github-release`, `doctor` and `setup`, external
stacks, self-update, skills, the release pipeline, and the Docker E2E. Since then: the
`devbox` source and 44 core apps that persist with `/nix` + `$HOME`.

## Next

- **Self-update authenticity.** `stackr update stackr` checks the release's sha256
  (integrity) but not who built it. Verify the GitHub artifact attestations dist already
  publishes: shell out to `gh attestation verify` when `gh` exists, embed a Sigstore verifier,
  or sign with minisign and a pinned key. Needs an owner decision on keys.
- **crates.io name.** `stackr` is taken, so the `stackr` package is `publish = false`. Pick a
  crate name (owner decision) to enable `cargo install <name>`.
- **First release.** Tag `v0.1.0`, confirm `install.sh`, the npm package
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
  It runs the `stackr` CLI and does not link `stackr-core`. Still later: a published GUI
  binary.
- **Companion installers** (SPEC §13.3): `scripts/install-webui.sh` and
  `scripts/install-gui.sh`, `stackr install webui|gui`, and `stackr webui|gui` that offer to
  install when missing (`--yes`). Scripts are pinned to the running stackr's release tag and
  checksum-verified. The ids `webui` and `gui` are already reserved.
- **`stackr-troubleshoot` skill**: reads `doctor --json` and the logs (SPEC §11.2).
- **More sources:** `deb` and `appimage` (SPEC §4.3).

## Open questions (SPEC §16)

- macOS in v1, or Linux-only first? (Code supports macOS; testing is Linux-first.)
- Should stackr refuse to run as root, or only warn? (It warns today.)
- Apps researched but not added, waiting on the owner: `openbot` (several unrelated projects
  share the name), `grokbot` (only an unofficial npm CLI), `pi-durable` (a library, not a
  CLI). Details in docs/decisions.md.
