# stackr in Docker images

stackr installs user-level tools, which works well in containers. Because
"installed" is probed (PATH `exposes` or `version`), never stored in `state.json`; a cached image layer or a persisted
`$HOME` is enough for stackr to see the tools on the next run. Only what's
missing gets installed.

## Recommended Dockerfile pattern

All Dockerfiles and compose files live under [docker/](../docker/). See [docker/README.md](../docker/README.md).

| Path | Use |
| --- | --- |
| [docker/example/Dockerfile](../docker/example/Dockerfile) | Minimal image + `install.sh` |
| [docker/stack-example/Dockerfile](../docker/stack-example/Dockerfile) | Fixture stack build (`tests/e2e/stack-example/stack`) |
| [docker/core-apps/](../docker/core-apps/) | Persistence E2E compose; run via `tests/e2e/core-apps/run.sh` |

[`docker/.dockerignore`](../docker/.dockerignore) keeps `build/`, `.git`, and cargo target
junk out of the build context. Builds use context `.` and pass
`--ignorefile docker/.dockerignore` (see [docker/README.md](../docker/README.md)).

```dockerfile
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git unzip xz-utils sudo \
    && rm -rf /var/lib/apt/lists/*

# A normal user with a real HOME. stackr is user-level and warns when run as root.
# /nix is created and handed to the user up front, so the single-user Nix install
# (the `nix` core app) needs no sudo at all.
RUN useradd -m -s /bin/bash dev && mkdir -m 0755 /nix && chown dev /nix
USER dev
ENV HOME=/home/dev STACKR_DIR=/home/dev/.stackr SHELL=/bin/bash

# Install stackr into ~/.local/bin. Default latest; pin e.g. v0.6.2 for reproducible images.
# v0.5.0 and v0.6.0 tags/releases were withdrawn — do not pin them (404).
# Current install.sh expects short CLI archives (published since the v0.5 line; use v0.6.2 or latest).
ARG STACKR_VERSION=latest
RUN curl -fsSL https://jasenmichael.github.io/stackr/install.sh \
    | STACKR_VERSION="$STACKR_VERSION" sh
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
  shell (`bash -lic`, §6.3), like a new terminal. stackr's shell setup lives in
  `~/.stackr/env.sh`, sourced from both `~/.bashrc` and `~/.profile`, so later `RUN` steps
  see the tools in any login shell: `bash -lc '…'`. A plain `RUN cmd` (`sh -c`, no login)
  doesn't read either file; use `bash -lc` there, or add the dirs to `ENV PATH`. For your own
  bin dirs, add them to `~/.profile` as shown.
- **Git stacks** need `git` in the image. Pin a tag or commit (`…#v1.2:stacks/dev`) so the
  layer is reproducible. A moving branch is only refetched when the layer is rebuilt.
- **sudo apps** (`nix`, `docker`, `ollama`, `tailscale` among the core apps) need
  passwordless sudo in the image, or run that step as root. A non-interactive run fails fast
  instead of waiting for a password. `nix` only needs it to create `/nix`; pre-create it as
  above and it needs none.
- **No systemd.** The `nix` app installs single-user Nix, which needs no daemon. Don't use
  the Determinate multi-user installer in a container: it sets up a
  `nix-daemon` that nothing starts there.

## Persisting tools across containers and VMs (SPEC §12)

Most core apps are Nix packages in your user Nix profile (`source: nix`) or global
npm packages on that profile's Node.js (`source: npm`). Both live in two places:

- **`/nix`**: the Nix store, where every package's files are.
- **`$HOME`**: `~/.stackr` (app files, `enabled` choices), `~/.nix-profile` and
  `~/.local/state/nix` (profile links into the store), `~/.local/bin`, `~/.npm-global`
  (npm globals: the `node` app sets npm's prefix there), and `~/.stackr/env.sh`, the one
  file stackr's rc line sources.

**Mount both `/nix` and `$HOME`** and a fresh container sees every tool as installed:

```sh
docker volume create dev-nix; docker volume create dev-home
docker run --rm -it -v dev-nix:/nix -v dev-home:/home/dev my-image bash -l
```

If you can't persist all of `$HOME`, persist at least `~/.stackr`, `~/.local`,
`~/.npm-global`, `~/.nix-profile`, `~/.nix-defexpr` and `~/.profile`/`~/.bashrc` along with
`/nix`.

**Without `/nix` mounted**, the profile links in `$HOME` point at store paths that don't
exist. stackr probes, so those apps show up as **"enabled, not installed"**, and
`stackr install --yes` (or `stackr doctor --fix --yes`) in an entrypoint reinstalls them. Nothing
breaks; it's just a full download again.

| Source | In an image layer | `$HOME` only persisted | `/nix` + `$HOME` persisted |
|---|---|---|---|
| `nix` (nixpkgs profile) | ✅ | ❌ reinstall | ✅ |
| `npm` on the `node` app | ✅ | ❌ (node is a Nix package) | ✅ |
| `github-release` / `appimage` / `deb` (→ `~/.local/bin`) | ✅ | ✅ | ✅ |
| `cargo` apps (→ `~/.cargo/bin`) | ✅ | ✅ | ✅ |
| apt/deb, `sudo` system services (docker, ollama, tailscale) | ✅ | ❌ | ❌ |

`tests/e2e/core-apps/run.sh` proves the last column. Its image is only the base OS and a user;
`/home/dev` and `/nix` are bind-mounted host directories. It installs stackr (with
`install.sh`) and a set of nix-profile and npm apps, then runs `down`, rebuilds the image, and starts a
new container on the same directories. stackr and every app must still work there without
being reinstalled.

## Example

`tests/e2e/stack-example/` is a runnable example with a local fixture stack (no network needed
beyond the Docker build):

```sh
docker build -f docker/stack-example/Dockerfile --ignorefile docker/.dockerignore -t stackr-stack-example .
docker run --rm stackr-stack-example
```
