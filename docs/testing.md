# Testing stackr: suites and what each needs

There are three tiers. Only the first runs on every `cargo test`.

| Tier | Command | Network | Runs real installers | Where |
|---|---|---|---|---|
| Unit + integration | `cargo test` | no (loopback only) | no, fixture apps in a temp HOME | your machine, CI |
| Fixture-stack Docker E2E | `docker build -f e2e/stack-example/Dockerfile -t stackr-stack-example . && docker run --rm stackr-stack-example` | build only (base images, crates) | no, fixture stack | Docker |
| Real core-apps E2E | `e2e/core-apps/run.sh debian:bookworm` (or `ubuntu:24.04`) | yes | **yes**: a quick set by default, every sudo-free app with `E2E_FULL=1` | Docker only (a throwaway container) |

A push runs `cargo test` only. Both Docker tiers run on manual dispatch or a `v*` tag.
The full core-app set runs on a `v*` tag, or a manual run with `full`. Day to day, do not
run them. They rebuild stackr in Docker or download Nix.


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
- **Not needed:** Docker, network, npm, cargo-installed tools, sudo. The sudo test uses a fake
  `sudo` script.

Tests never execute a real tool from your machine. The first-run tests use `app validate`, which
doesn't probe, because probing core apps would run e.g. a real `devbox version`.

## 2. Fixture-stack Docker E2E (`e2e/stack-example/`)

Needs Docker and network access for the build only: `rust:1-bookworm` and `debian:bookworm-slim`
images, plus crates. It builds stackr from the checkout, then runs
`stackr stack add … --enable default --install --yes` with a local fixture stack and checks
`doctor`. No real installers run. CI runs this Docker build only on manual dispatch or a `v*` tag.

## 3. Real core-apps E2E (`e2e/core-apps/`)

**Run it only in a container or VM.** It installs and then uninstalls real core apps for user
`dev`, which has passwordless sudo inside the image (nix needs it for `/nix`).

Two sizes:
- **Quick (default, a few minutes):** `nix`, `devbox`, `jq`, `node` and `claude-code`. That
  covers every path that matters: a plain devbox app, `post_install` + `env.sh`, npm on
  Nix's node, the PATH refresh, persistence and uninstall. Run it when you change install
  behavior.
- **Full (`E2E_FULL=1`, 20–40 minutes):** every sudo-free core app. Run it before a release;
  CI runs it on `v*` tags (and on manual dispatch with `full`).

The stackr build uses BuildKit cache mounts, so after the first run a code change only
recompiles stackr itself.

Needs:
- Docker and up to 10 GB of free disk for the full run (two named volumes, `/nix` and
  `/home/dev`, removed at the end).
- Outbound HTTPS to: `github.com`, `api.github.com`, `objects.githubusercontent.com` (devbox
  release), `nixos.org`, `releases.nixos.org`, `cache.nixos.org` (Nix and nixpkgs),
  `search.devbox.sh` (nixhub), `nodejs.org`, `registry.npmjs.org`, `static.rust-lang.org`,
  `downloads.cursor.com` (cursor-cli builds from it).
- Optional: `GITHUB_TOKEN`. Without it, `stackr check --refresh` can hit GitHub's unauthenticated
  rate limit. That phase is informational only.

Image contents (`e2e/core-apps/Dockerfile`): a static musl stackr build, then
`ca-certificates curl git unzip xz-utils sudo` on the base image. `$USER` is deliberately
left unset, as in most images: the `nix` app's `env.sh` line sets it.

`run.sh` runs two containers on the same `/nix` and `/home/dev` volumes.

Run 1 (`e2e.sh install`), failing if any required phase fails:
1. Core apps validate. `nix` installs (single-user) and resolves in a fresh login shell.
2. One `install --yes` of the app set (full: 24 devbox apps, 6 npm apps and `cargo`), with the
   `nix` → `devbox` → `node` → npm PATH refreshes.
3. `doctor` is clean, every tool resolves in a fresh `bash -lic`, npm globals are in `$HOME`.
4. `check --refresh` and `update node` (informational).
5. Lock: a second stackr run is refused while one holds the lock. Step timeout kills a hanging
   step. sudo preflight fails fast without a cached ticket.

Run 2 (`e2e.sh persist`), a fresh container:
1. Every app from run 1 is still detected as installed, `doctor` is clean, tools are on PATH,
   and `install --yes` is a no-op. This proves the `/nix` + `$HOME` persistence claim (§12).
2. `uninstall --purge` of everything (npm, then devbox apps, then nix and devbox), then nothing
   installed, nothing left on PATH, `doctor` clean.

```sh
e2e/core-apps/run.sh debian:bookworm               # quick
E2E_FULL=1 e2e/core-apps/run.sh ubuntu:24.04       # full (releases)
```

CI runs the quick set on manual dispatch and the full set on `v*` tags.
