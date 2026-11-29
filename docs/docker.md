# stackr in Docker images

stackr installs user-level tools, which works well in containers. Because
"installed" is probed, never stored, a cached image layer or a persisted
`$HOME` is enough for stackr to see the tools on the next run. Only what's
missing gets installed.

## Recommended Dockerfile pattern

```dockerfile
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl git unzip \
    && rm -rf /var/lib/apt/lists/*

# Install stackr system-wide from the release tarball (or `npm i -g stackr-cli`, or
# `cargo install stackr-cli --locked`). Pin a version for reproducible images.
ARG STACKR_VERSION=0.1.0
RUN curl -fsSL "https://github.com/jasenmichael/stackr/releases/download/v${STACKR_VERSION}/stackr-cli-x86_64-unknown-linux-musl.tar.gz" \
    | tar xz --strip-components=1 -C /usr/local/bin stackr-cli-x86_64-unknown-linux-musl/stackr

# A normal user with a real HOME. stackr is user-level and warns when run as root.
RUN useradd -m -s /bin/bash dev
USER dev
ENV HOME=/home/dev STACKR_DIR=/home/dev/.stackr SHELL=/bin/bash
# The PATH refresh reads a *login* shell's PATH, so put user bin dirs in ~/.profile.
RUN echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.profile
ENV PATH=/home/dev/.local/bin:$PATH

# Layer 1: the stack only. Changing app code doesn't invalidate the install layer.
COPY --chown=dev:dev stack/ /home/dev/stack/

# Layer 2: add + enable the manifest's default apps + install, non-interactively.
RUN stackr stack add /home/dev/stack --enable default --install --yes

# Your app comes after, so code changes don't reinstall tools.
COPY --chown=dev:dev . /home/dev/app
```

Notes:
- **Order layers by change frequency.** Base packages, then stackr, then the stack, then
  `stack add … --install`, then your code. Docker reuses the install layer until the stack
  directory changes.
- **`--yes`** makes every prompt non-interactive. Plans that would need confirmation fail
  with exit 2 without it, so builds never hang.
- **`STACKR_DIR` and `HOME`.** Set both explicitly. stackr expands `~` and `$HOME` itself.
  Keep `STACKR_DIR` under `HOME` so a persisted home volume carries the app files and
  `enabled` choices too.
- **Run as a normal user.** Core apps install into `$HOME`. Running as root works, but stackr
  warns, and tools end up in `/root`.
- **Login-shell PATH.** After each install step, stackr reads PATH from an *interactive* login
  shell (`bash -lic`, §6.3), like a new terminal. Installers that append to `~/.bashrc` (fnm,
  bun) are found because Debian's `~/.profile` sources `.bashrc` in interactive shells.
  **Docker `RUN` steps and `bash -lc` scripts are not interactive.** Debian/Ubuntu's `.bashrc`
  returns early there, so `node` from fnm isn't on their PATH. In later `RUN` steps use
  `bash -lic '…'`, or add the dirs to `ENV PATH`. For your own bin dirs, add them to `~/.profile`
  as shown.
- **Git stacks** need `git` in the image. Pin a tag or commit (`…#v1.2:stacks/dev`) so the
  layer is reproducible. A moving branch is only refetched when the layer is rebuilt.
- **sudo apps** (only `nix` among the core apps) need passwordless sudo in the image, or run
  that step as root. A non-interactive run fails fast instead of waiting for a password.

## What persists and caches well (SPEC §12)

| Source | In an image layer | With only `$HOME` persisted (volume, dev container) |
|---|---|---|
| `github-release` (→ `~/.local/bin`) | ✅ fast, single download | ✅ |
| `cargo` apps (→ `~/.cargo/bin`) | ✅ but compiles: keep in an early layer | ✅ |
| `npm` apps on user-level node (fnm) | ✅ | ✅ |
| curl-script apps into `$HOME` (rustup, bun, fnm) | ✅ | ✅ (rc lines persist too) |
| apt/deb, `sudo` installs, system npm prefix | ✅ in the image | ❌ lost when only `$HOME` persists |
| Nix (`/nix` store) | ✅ in the image | ❌ unless `/nix` is mounted too |

Prefer static or musl release assets (`github-release`). glibc-linked binaries built on
another distro can break when a home directory moves between images.

If an app is missing on a new host, it shows up as "enabled, not installed".
`stackr install --yes` (or `stackr doctor --fix --yes`) in an entrypoint reinstalls only
what's missing.

## Example

`e2e/stack-example/` is a runnable example with a local fixture stack (no network needed
beyond the Docker build):

```sh
docker build -f e2e/stack-example/Dockerfile -t stackr-stack-example .
docker run --rm stackr-stack-example
```
