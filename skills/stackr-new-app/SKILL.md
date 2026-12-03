---
name: stackr-new-app
description: Add a new tool ("app") to stackr, the declarative user-level tool manager. Use when the user asks to add, package or manage a CLI/runtime with stackr, or says "add <tool> to stackr". Input is an app name plus an optional docs URL or install instructions.
---

# stackr-new-app

Create `$STACKR_DIR/apps/<id>/<id>.md` (default `~/.stackr/apps/…`) for a new tool and
validate it until it's clean.

## Inputs
- App name (required). Optional: official docs URL, or install instructions from the user.

## Steps
1. **Avoid duplicates.** Run `stackr list --json` and check the `id` and `label` fields. If the
   tool already exists, stop and tell the user (`stackr info <id>`).
2. **Research the official install method.** Use only the project's own docs or repository:
   the README, the install page, the release assets.
3. **Pick the simplest `source` type**, in this order:
   - `npm` (`package`) when npm is the project's official channel. Needs `depends: [node]`.
   - `nix` (`package`) for anything in nixpkgs: check the exact attr on
     https://www.nixhub.io (e.g. `ripgrep`, `yq-go`). It runs
     `nix profile install nixpkgs#…`, depends on `nix` implicitly, and persists
     wherever `/nix` and `$HOME` persist. The default `version` is `<first exposes> --version`.
   - `github-release` (`repo`, `asset` glob per platform, `bin`) for static or musl binaries
     that aren't in nixpkgs. It installs into `~/.local/bin` with no sudo.
   - `appimage` (`url` string or per-platform map, `bin`) for Linux AppImages → cache beside
     the md, link into `~/.local/bin`. Set `check:` yourself (e.g. `github:owner/repo`).
   - `deb` (`url`, `bin`) for `.deb` downloads extracted with `dpkg-deb -x` (no sudo / no
     `dpkg -i`). Simple binary debs only.
   - `flatpak` (`id`, optional `remote`/`branch`/`bin`) for Flathub GUI/desktop apps
     (`--user` only). Needs `depends: [flatpak]`. Default shim = last id segment lowercased.
   - `apt` (`package`) **only** for true system packages with `sudo: true`. Prefer `deb` /
     `flatpak` / `nix` when user-level works.
   - `cargo` (`package`) for crates.io binaries. Needs `depends: [cargo]`.
   - `repo` (`url` or frontmatter `repo:`, optional `ref`/`path`) when the project is used from
     a git checkout. Default clone dir: `$STACKR_DIR/repos/<id>`. Use `setup:` for
     `npm install` / `cargo build` / link steps after clone; `pre_install` / `post_install` as needed.
   - `script` (explicit `install`/`uninstall`/`version`) only when none of the above fit.
4. **Scaffold:** `stackr app new <id>`. The id is lowercase kebab-case; `stackr`, `webui` and `gui` are reserved.
5. **Fill in the frontmatter:**
   - `label`, `description` (one line), `category`, `repo`, `website`, `docs`
   - `exposes`: **catalog** of what the app offers (often several). Prefer `{ kind: cli|gui, name }` for PATH binaries (bare string still = cli). Service kinds: `{ kind: webui|api|…, service: <id> }` links only (not ports/`start`). Installed probe = PATH names plus successful `version` when a version probe exists.
   - `services:`: if the tool has a local webui/api, **define** entries here (`id`, optional `label`, `type`, `start`, `port`, `url`) for `stackr-services`. Exposes only link; do not put `start` on exposes.
   - `version` if the source doesn't supply one, and `version_regex` if the output is unusual
   - `check`: latest-version lookup — shorthand `github:owner/repo` / `npm:pkg` / `crates:pkg` / `nixhub:pkg`, **or a shell command** that prints a version. Required when `source` does not supply a default (`script` never does). Not the installed probe (`version` / PATH exposes).
   - `install`, `uninstall` (**always** for `script`; source defaults otherwise), and `purge` if the tool leaves data behind
   - optional `pre_install`, `setup`, `post_install` lifecycle hooks
   - `platforms` if it only supports some OS/arch pairs
   - keep `enabled: false`
   Then write a concise Markdown body: what it is, where it installs, caveats.
6. **Validate in a loop:** `stackr app validate <id>` (or `--json`). Fix every error and repeat
   until it reports `ok`.
7. **Review:** `stackr info <id>` shows the resolved commands. Check them.
8. **Finish:** tell the user the file path (`stackr app path <id>`) and the command
   `stackr install <id>`. Only run the install if the user asked you to.

## Rules
- Never use `curl … | bash` from an unofficial source. Use the project's official installer URL only.
- Always fill in `uninstall`.
- Prefer user-level installs (`$HOME`, `~/.local/bin`). Set `sudo: true` only if the tool truly
  needs root, and say so in the body.
- Don't hard-code binary paths in `exposes`. Use bare command names.
- Run `stackr schema` for the full field list.
