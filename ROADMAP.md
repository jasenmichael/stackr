# Roadmap

Where stackr is headed. [SPEC.md](SPEC.md) is the source of truth;
[decisions.md](.agents/docs/decisions.md) records why things are the way they are.

## Done (last tag v0.6.0; development tip → release v0.6.2)

Milestones M0–M4 from SPEC §14: app files and core sync, the runner with PATH refresh,
plans and locking, version checks and pins, `github-release`, `doctor` and `setup`, external
stacks, self-update, skills, the release pipeline, and the Docker E2E. Also: the `nix`
profile source (replacing Devbox), core apps that persist with `/nix` + `$HOME`, a real
minisign public key, the Linux `stackr-gui` window, docs site on GitHub Pages, and packages
(`stackr-mcp`, `stackr-mcp-server`, `stackr-services`, `src/stackr-webui`) with `services:`
on app md and user `config/apps/<id>.yml` (change 0008 / ADR 0004 / SPEC §12b).
**GPL-3.0-only**; flat `src/` + `docker/`; Rust release signing; package archives on the
same tag; Services UI; webui dark shell; shared brand theme; gui ≡ webui (0.4.0);
`stackr adopt` / provenance (change 0012); `check:` on docker / ollama / tailscale / hermes;
fish `env.fish`; doctor PATH shadow warnings; typed `appimage` / `deb` sources; MCP
`doctor`/`check`/`status` tools; core app `brew` (Linux home `--path` without root); webui
sudo password handshake (`STACKR_SUDO_PASSWORD_STDIN`, same as gui; MCP read-only);
`stackr-troubleshoot` skill; `stackr-migrate-apps` + `stackr-create-issue` skills;
`appimage`/`deb` optional `checksum`; service `health:`;
webui release requires Bun `--compile` in CI; webui live run log (WebSocket `/ws/run` + SSE fallback); typed `flatpak` / `apt` sources +
core app `flatpak`; root `skills/` + `stackr.yml` `skills:` / `npx skills` (ADR 0005);
webui/gui Flint interface pass (mobile nav, density, entry points); core apps dropped
`fzf` / `lazygit` / `neovim` / `tmux`; Node version bump (`version-bump.mjs`); GitHub
Release notes rewritten for short CLI archive names (v0.6.0); CLI archive names locked to
`stackr-<arch>-linux|darwin.tar.gz` across rename / install.sh / npm / self-update
(`check-cli-archive-contract.sh`); pending on `fix/cli-archive-guards`: leftover globs
CLI-only + require all four short archives (`cli-archive-names.sh`). Last published tag
`v0.6.0`. Tip on `development` is the draft cut **release v0.6.2** (after PR #34 merge repair). Day-to-day
staging on `development`; release via draft PR → `main`.

## Next

- Branch `1.0.0`: multi-provider engine (host scan, CAS cache, dir/compose/repo,
  apt/dnf/pacman/apk, adopt-by-owner, `install.sh` `STACKR_SOURCE`) — issue #40.
  Forge review; schemas soak on 0.x before cutting a real `v1.0.0` tag.

## Later

_(empty — pick from backlog / SPEC open questions)_

## Open questions (SPEC §16)

- ~~macOS in v1, or Linux-only first?~~ **Decided:** ship both; PR `cargo test` on one
  Linux + one macOS host; release builds all cargo-dist arches.
- Should stackr refuse to run as root, or only warn? (It warns today.)
- Apps researched but not added, waiting on the owner: `openbot` (several unrelated projects
  share the name), `grokbot` (only an unofficial npm CLI), `pi-durable` (a library, not a
  CLI). Details in [.agents/docs/decisions.md](.agents/docs/decisions.md).
