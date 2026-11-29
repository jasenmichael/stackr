# Testing stackr: suites and what each needs

There are three tiers. Only the first runs on every `cargo test`.

| Tier | Command | Network | Runs real installers | Where |
|---|---|---|---|---|
| Unit + integration | `cargo test` | no (loopback only) | no, fixture apps in a temp HOME | your machine, CI |
| Fixture-stack Docker E2E | `docker build -f e2e/stack-example/Dockerfile -t stackr-stack-example . && docker run --rm stackr-stack-example` | build only (base images, crates) | no, fixture stack | Docker |
| Real core-apps E2E | `e2e/core-apps/run.sh debian:bookworm` (or `ubuntu:24.04`) | yes | **yes**, every core app | Docker only (a throwaway container) |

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
`doctor`. No real installers run. CI runs it on every push.

## 3. Real core-apps E2E (`e2e/core-apps/`)

**Run it only in a container or VM.** It installs and then uninstalls every core app for user
`dev`, which has passwordless sudo inside the image (nix needs it to create `/nix`).

Needs:
- Docker, about 5 GB of free disk, and 10–20 minutes (`cargo install ripgrep` compiles).
- Outbound HTTPS to: `github.com`, `api.github.com`, `objects.githubusercontent.com` (devbox and
  fnm releases), `fnm.vercel.app`, `nodejs.org`, `bun.sh`, `sh.rustup.rs`, `static.rust-lang.org`,
  `crates.io`, `static.crates.io`, `index.crates.io`, `registry.npmjs.org`, and the Nix installer
  hosts used by `devbox setup nix` (`nixos.org`, `releases.nixos.org`, `cache.nixos.org`, and
  possibly `install.determinate.systems`).
- Optional: `GITHUB_TOKEN`. Without it, `stackr check --refresh` can hit GitHub's unauthenticated
  rate limit. That phase is informational only.

Image contents (`e2e/core-apps/Dockerfile`): a static musl stackr build, then
`ca-certificates curl git unzip xz-utils build-essential sudo` on the base image. The installers
need these: `unzip` for bun and fnm, a C toolchain for `cargo install`, `xz-utils` for Node
tarballs.

What `e2e.sh` checks, failing the run if any required phase fails:
1. Core apps validate.
2. `install --yes` of node, bun, rust, ripgrep, claude-code and devbox, in one run (the rust → ripgrep
   PATH refresh).
3. `doctor` is clean, and every tool resolves in a fresh `bash -l`.
4. `check --refresh` (informational).
5. nix via devbox (`sudo`), then `nix --version` in a fresh shell.
6. `uninstall --purge` of everything, then nothing installed, nothing left on PATH, `doctor` clean.

```sh
e2e/core-apps/run.sh debian:bookworm
e2e/core-apps/run.sh ubuntu:24.04
```

CI runs this job only on manual dispatch (`workflow_dispatch`).
