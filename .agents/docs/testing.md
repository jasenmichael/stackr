# Testing stackr: suites and what each needs

There are three tiers. Only the first runs on every `cargo test`.

| Tier | Command | Network | Runs real installers | Where |
|---|---|---|---|---|
| Unit + integration | `cargo test` | no (loopback only) | no, fixture apps in a temp HOME | your machine, CI |
| Fixture-stack Docker E2E | `docker build -f docker/stack-example/Dockerfile --ignorefile docker/.dockerignore -t stackr-stack-example . && docker run --rm stackr-stack-example` | build only (base images, crates) | no, fixture stack | Docker |
| Real core-apps E2E | `tests/e2e/core-apps/run.sh debian:bookworm` (or `ubuntu:24.04`) | yes | **yes**: a quick set by default, the listed sudo-free set with `E2E_FULL=1` | Docker only (`/home/dev` and `/nix` under `tests/e2e/.data/`) |

A **non-draft** pull request into `main` runs `cargo test` on **one Linux + one macOS**
host (plus fmt/clippy/MSRV on Linux). Pushes to `development` / other branches do not
start CI. Draft PRs into `main` skip CI until marked ready. **Docker E2E is local only**
(not in Actions). Stage quick then full before a release so a cheap failure stops you
before the long run; `.data` mounts reuse Nix between runs.

After `mise run setup`, `.githooks/pre-push` runs `mise run lint` and `mise run test`
before `git push`. That is fmt, clippy, and the unit/integration suite. Docker E2E is
not in the hook.

## 1. `cargo test` (unit + integration)

What it needs on the host:

- **Rust ≥ 1.89** (MSRV: let-chains, `std::fs::File::try_lock`). Edition 2024.
- **bash** at `/bin/bash`, plus `bash` on `PATH`. Tests set `SHELL=/bin/bash`, app commands run as
  `bash -eo pipefail -c …`, and the PATH refresh runs `bash -lic`. macOS's bash 3.2 is fine.
- **A login shell that resets PATH from `/etc/profile`.** Integration tests clear the environment,
  set `PATH=/usr/local/bin:/usr/bin:/bin` and a temp `HOME`, and check that a line appended to
  `$HOME/.bash_profile` becomes visible after a refresh. Every tool below must therefore live in
  `/usr/local/bin`, `/usr/bin` or `/bin`.
- **POSIX `sh` and coreutils:** `chmod`, `mkdir`, `rm`, `cat`, `printf`, `touch`, `sort`, `env`,
  `pwd`, `grep`, `sleep`. Fixture install scripts and the timeout tests use them.
- **git ≥ 2.24**, for the stack tests (`file://` remotes, tags, commit-hash refs, `apps/` as a repo,
  `rev-parse --end-of-options`). The tests pass their own `user.name`/`user.email` and
  `GIT_CONFIG_GLOBAL=/dev/null`, so your git config doesn't matter.
- **Loopback networking.** `wiremock` binds `127.0.0.1:<random port>` for the GitHub/npm/crates.io
  mocks. "Unreachable registry" cases point at `http://127.0.0.1:9/` and expect connection refused.
  No external network is used. Registry base URLs come from `STACKR_GITHUB_API`,
  `STACKR_NPM_REGISTRY` and `STACKR_CRATES_API`.
- **Not needed:** Docker, network, npm, cargo-installed tools, sudo, a display. The sudo test
  uses a fake `sudo` script. A piped password is read only when `STACKR_SUDO_PASSWORD_STDIN=1`.
  Debug builds can point that sudo at `STACKR_TEST_SUDO`. `cargo test --manifest-path src/Cargo.toml -p stackr-gui` does not
  open a window.

Tests never execute a real tool from your machine. The first-run tests use `app validate`, which
doesn't probe, because probing core apps would run e.g. a real `nix --version`.

## 2. Fixture-stack Docker E2E (`docker/stack-example/`)

Needs Docker and network access for the build only: `rust:1-bookworm` and `debian:bookworm-slim`
images, plus crates. It builds stackr from the checkout, then runs
`stackr stack add … --enable default --install --yes` with the fixture stack under
`tests/e2e/stack-example/stack` and checks `doctor`. No real installers run. CI runs this
Docker build only on manual dispatch or a `v*` tag.

## 3. Real core-apps E2E (`docker/core-apps/` + `tests/e2e/core-apps/run.sh`)

**Run it only in Docker.** It installs real core apps for user `dev`, which has passwordless
sudo inside the image (nix declares `sudo: true`).

It's a `docker compose` setup (`docker/core-apps/compose.yml`) with two services:

- `build` (one-shot): compiles a static musl stackr from the checkout and lays it out like a
  GitHub release under `tests/e2e/.data/release/`. Crates and build output live in named volumes,
  so a code change only recompiles stackr.
- `stackr`: the base OS (`debian:bookworm` by default) plus a `dev` user with your uid/gid.
  **The image holds no stackr and no apps.** `/home/dev` and `/nix` are host directories under
  `tests/e2e/.data/<base>/`, and the test scripts are mounted read-only.

`run.sh` does:

1. Builds the release with the `build` service.
2. Builds the image, runs `up`, then `e2e.sh install` in the container. That seeds the
   empty home from `/etc/skel`, installs stackr with `scripts/install.sh` from the local
   release, and installs the app set. Apps that are already installed are skipped.
3. Runs `down`, rebuilds the image, and runs `up` again: a new container on the same
   directories. Then it runs `e2e.sh persist`: stackr and every app must resolve in a fresh login
   shell, `doctor` must be clean, and `install --yes` must be a no-op. This proves the
   `/nix` + `$HOME` persistence claim (SPEC §12).

The data directories are kept between runs, so a rerun only reinstalls stackr (cheap) and
whatever is missing. `--fresh` wipes them first.

Two sizes (stage them: quick first, then full — same `.data` unless `--fresh`):
- **Quick (default):** `nix`, `jq`, `node` and `claude-code`. Covers a plain
  nix profile app, `post_install` + `env.sh`, npm on Nix's node, PATH refresh and persistence.
  Lock + step-timeout fixture checks too.
- **Full (`E2E_FULL=1`):** the sudo-free set listed in `tests/e2e/core-apps/e2e.sh`
  (nix: node jq yq ripgrep fd just gh age sops direnv go uv python bun deno mise herdr
  cloudflared rustup cursor; npm: claude-code codex gemini-cli opencode pnpm pi; plus
  cargo). Not exercised: brew, ffmpeg, flatpak, git, hermes, omniroute, openclaw, orca,
  paperclip, pi-pocket, and the sudo apps (docker, ollama, tailscale). Reuses `.data` (skips already-installed
  apps). From empty: ~20–40 min; after a successful quick run: mostly the remaining apps.
  **CI never starts this.** Optional `E2E_UNINSTALL=1` adds purge after persist.
  Optional `--fresh` wipes `.data` first (clean-room).
  Install phase runs `stackr core sync --yes --replace-all` so tip core recipes overwrite
  stale copies in reused `.data` (enabled/pin kept). It scopes `enabled` to the apps under
  test, installs those ids explicitly, adopts PATH installs that doctor reports as
  “enabled and on PATH, but not recorded as installed by stackr”, and **doctor-clean only
  fails on issues for nix + that app set** (full-run leftovers ignored). First required
  failure aborts later phases and tails the install log. `run.sh` / `e2e.sh` end with
  `E2E RESULT: PASS|FAIL` and `PHASE RESULT: PASS|FAIL`.

```sh
tests/e2e/core-apps/run.sh                                      # 1) quick; keeps .data
E2E_FULL=1 tests/e2e/core-apps/run.sh                           # 2) full; reuses .data
E2E_FULL=1 E2E_UNINSTALL=1 tests/e2e/core-apps/run.sh --fresh   # optional clean-room + purge
```

Needs:
- Docker with Compose v2, and up to 10 GB of free disk for the full set.
- Outbound HTTPS to: `github.com`, `api.github.com`, `objects.githubusercontent.com` ((nixhub API host)
  release), `nixos.org`, `releases.nixos.org`, `cache.nixos.org` (Nix and nixpkgs),
  `search.devbox.sh` (Nixhub API host for `source: nix` version lookup; not a Devbox install), `nodejs.org`, `registry.npmjs.org`, `static.rust-lang.org`,
  `downloads.cursor.com` / `api2.cursor.sh` (Cursor desktop builds; `stackr download` caches them).
- Optional: `GITHUB_TOKEN`. Without it, `stackr check --refresh` can hit GitHub's unauthenticated
  rate limit. That phase is informational only.

`$USER` is deliberately left unset in the image, as in most images: the `nix` app's `env.sh`
line sets it. To remove the data, run `chmod -R u+w tests/e2e/.data && rm -rf tests/e2e/.data`; the Nix
store is read-only.

## 4. `stackr-gui` window checks (manual, no desktop needed)

`cargo test --manifest-path src/Cargo.toml -p stackr-gui` covers the presenters only. To see the real window without
touching your desktop session, run it in a nested Wayland compositor inside Xvfb:

- Xvfb alone gives black frames (no Vulkan present path), and gpui needs a `wl_seat`, so
  weston's headless backend panics. Weston's **x11 backend inside Xvfb** works.
- Force Mesa's software Vulkan: `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`.
  The pixman renderer only takes shm buffers.
- Without sudo, `apt-get download weston libweston-13-0 xdotool libxdo3` and `dpkg -x` them into
  a scratch dir. Point `LD_LIBRARY_PATH` at its `usr/lib/x86_64-linux-gnu` (and `…/weston`), and
  set `WESTON_MODULE_MAP="x11-backend.so=…;kiosk-shell.so=…;color-lcms.so=…"`.
- `Xvfb :97 -screen 0 1100x720x24`, then
  `DISPLAY=:97 weston --backend=x11 --renderer=pixman --shell=kiosk --socket=wl-test --width=1100 --height=720 --debug`,
  then `env -u DISPLAY WAYLAND_DISPLAY=wl-test stackr-gui --dir <scratch dir>`.
- `DISPLAY=:97 xdotool mousemove X Y click 1` / `type` / `key` drive it (weston forwards X input to
  its seat). `WAYLAND_DISPLAY=wl-test weston-screenshooter` writes a PNG (needs `--debug`).
- Use a scratch `HOME` and `--dir`, and fixture apps (`source: { type: script }`) whose install
  only echoes and writes into `$HOME`. Never press Install on a real core app there.
  `STACKR_TEST_SUDO=<fake sudo>` (debug builds) exercises the password prompt: a fake that
  accepts `-S` with a known line and then passes `-n` covers the whole handshake.
