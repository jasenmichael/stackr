# Research archive (SHIPPED): Flatpak / apt / brew sources

**SHIPPED** — typed `flatpak` + `apt` + core app `flatpak` (change `0021`); core app
`brew` already covers Homebrew. This file is research notes only. No open work.

## Executive verdict

1. **Ship `source: flatpak` first** (`--user` only). Fills GUI/desktop gap; no sudo after
   `flatpak` itself exists; Flathub is the default remote.
2. **Bootstrap `flatpak` as a core app** (distro package or official install) with clear
   `sudo: true` only when the host package needs root — prefer documenting
   “install flatpak via distro” over embedding a fragile bootstrap.
3. **Do not add typed `source: brew`.** Core app `brew` already installs Homebrew
   (Linux `--path` + `HOMEBREW_NO_SUDO`). Formula installs stay `depends: [brew]` +
   `source: script` (`brew install …`) unless a later `source: brew-formula` earns its keep.
4. **Typed `source: apt` last and narrow:** only for `sudo: true` system packages
   (`apt-get install`). User-level `.deb` already exists as `source: deb` (`dpkg-deb -x`).
   Do not pretend apt is user-level.

## Evidence

- Flatpak docs: system vs `--user`; remotes; `flatpak install` / `update` / `uninstall`
  ([using-flatpak](https://docs.flatpak.org/en/latest/using-flatpak.html)).
- Flathub: user vs system install
  ([docs](https://docs.flathub.org/docs/for-users/user-vs-system-install)).
- Flatpak rootless: apps via `--user`; installing *flatpak itself* may still need root /
  setuid bubblewrap depending on kernel userns
  ([flatpak#1576](https://github.com/flatpak/flatpak/issues/1576)).
- Homebrew: official no-sudo / `--path` / `HOMEBREW_NO_SUDO`
  ([Installation](https://docs.brew.sh/Installation)) — already mirrored by core app `brew`.
- Apt without root: extract/build hacks only — not a supported package manager path
  (Baeldung / AskUbuntu patterns). stackr already covers extract via `deb`.

## Schema sketch

### `source: flatpak` (milestone 1)

```yaml
source:
  type: flatpak
  id: org.gimp.GIMP          # required app id
  remote: flathub            # default flathub
  # branch: stable           # optional
```

| Action | Command |
| --- | --- |
| ensure remote | `flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo` |
| install | `flatpak install -y --user <remote> <id>` |
| update | `flatpak update -y --user <id>` |
| uninstall | `flatpak uninstall -y --user <id>` |
| version | `flatpak info <id>` (parse Version) |
| installed probe | `flatpak info --user <id>` exit 0 **or** exposes via `flatpak run` wrapper — prefer `exposes: [{ kind: gui, name: … }]` only when a PATH shim exists; otherwise document run via `flatpak run <id>` and use a custom installed check |

**Installed probe tension:** Flatpak apps are often not on PATH. Options:

- A. `exposes` empty + custom `version:` / doctor rule for flatpak id present.
- B. Generate `~/.local/bin/<name>` shim: `exec flatpak run <id> "$@"`.

Prefer **B** with optional `bin:` (shim name); default shim = last segment of id lowercased.

**Depends:** `depends: [flatpak]` core app (script or nix) that only ensures the `flatpak` CLI.

### Bootstrap `flatpak` core app

- Linux: prefer distro (`sudo apt install flatpak` → `sudo: true`) **or** skip ship and
  document “install flatpak first”.
- Never use system-wide Flatpak installs from stackr recipes (always `--user`).

### `source: apt` (milestone 2, later)

```yaml
source:
  type: apt
  package: docker.io
sudo: true
```

| Action | Command |
| --- | --- |
| install | `sudo apt-get install -y <package>` |
| update | same / `apt-get install --only-upgrade` |
| uninstall | `sudo apt-get remove -y <package>` |

Non-goals: PPAs, pinning files under `/etc`, partial upgrades. Refuse when not Debian/Ubuntu.

### Brew (no new source type)

- Keep `brew` core app as installer.
- Apps that need formulae: `depends: [brew]` + `source: script` with `brew install <f>`.
- Revisit typed `brew-formula` only if many core apps need it.

## Order of work (tasks)

- **T1** SPEC §4.3 row + `Source::Flatpak` parse/validate
- **T2** Built-in Cmd install/update/uninstall + shim `bin`
- **T3** Core app `flatpak` (CLI only) + one sample GUI app (e.g. optional non-core fixture)
- **T4** Docs + skill `stackr-new-app` preference order insert flatpak for GUI
- **T5** (later change) `source: apt` + sudo policy tests
- **Skip** typed brew unless demand

## Risks

- Flatpak runtime downloads are large; need progress via EventSink / long timeouts.
- Host without userns may break `--user` without setuid bwrap — detect and error clearly.
- PATH/`exposes` semantics for GUI-only apps must stay honest (“Installed” ≠ on PATH).
- apt typed source increases sudo surface — keep out of default core apps.

## Open questions for owner

1. Bootstrap: ship `flatpak` core app with `sudo: true` apt/dnf, or docs-only dependency?
2. Shim default: always create `~/.local/bin` launcher, or opt-in `bin:`?
3. First real app: which Flathub GUI to add as optional core or example only?
4. Confirm: no typed `source: brew` in v1 of this work?
