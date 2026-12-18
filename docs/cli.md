# CLI reference

The `stackr` binary (crate name `stackr-cli` on crates.io) is the only program that
mutates installs. Packages shell out to it. Library behavior lives in `stackr-core`;
you do not link that from UI or MCP for install/update/uninstall.

## Global flags

| Flag | Meaning |
| --- | --- |
| `--dir <path>` | Stackr directory (default: `STACKR_DIR`, then `~/.stackr`). |
| `-y` / `--yes` | Answer yes to prompts; required for non-interactive plans that need confirm |
| `--dry-run` | Print the plan / download URL; change nothing |
| `--json` | Machine-readable JSON (agents and GUIs use this) |
| `-v` / `--verbose` | More output |
| `-q` / `--quiet` | Less output |
| `--no-color` | No ANSI colors (`NO_COLOR` also works) |

Exit codes: `0` ok, `1` error, `2` usage / needs `--yes`, `3` partial failure, `10`
`check --exit-code` found updates.

## Commands

### Inspect

```sh
stackr list [--enabled|--disabled|--installed]
stackr info <id>
stackr dir                          # print resolved dir; does not create it
stackr schema                       # JSON Schema for app frontmatter
```

### Intent and install

```sh
stackr enable <id>… [--install]
stackr disable <id>… [--uninstall] [--purge] [--cascade] [--force]
stackr install [<id>…] [--force]    # no ids → install enabled-but-missing
stackr adopt <id>… [--reinstall]    # claim PATH install into state.json (or remove+reinstall)
stackr uninstall <id>… [--purge] [--cascade] [--force]
```

`install <id>` also **enables** the app (and dependencies). `--force` on uninstall
allows removing something stackr did not record as its install.

`--installed` on `list` uses the probe: no PATH exposes → `version`; with PATH
exposes → names on a fresh-shell PATH and `version` when present. `state.json`
is ownership only.

`adopt` claims a PATH install only when ownership is proven (apt or Nix profile
today). Unknown provenance refuses unless `--allow-unmanaged` or `--reinstall`.
`--reinstall` uninstalls `--force` then installs with stackr. Adopt does not rewrite
the live install. Audits: `stackr info <id> --json` shows provenance and owner.

### Versions

```sh
stackr check [<id>…] [--refresh] [--exit-code]
stackr update [<id>…] [--ignore-pin] [--refresh]
stackr check stackr                 # self
stackr update stackr                # self-update (signed release or cargo)
```

`stackr check` compares the probed **installed** version to **latest** from each
app’s `check:` field (registry shorthand or a shell command). Recipe details:
[apps.md](apps.md#check-latest-version). Cache applies unless `--refresh`.

Release self-update downloads `stackr-<arch>-linux|darwin.tar.gz` (same names as
`install.sh` / npm; published since v0.5.0). v0.4.x and older binaries look for
`stackr-cli-<arch>-unknown-linux-musl` / `-apple-darwin` and must reinstall once with
[install.sh](https://jasenmichael.github.io/stackr/install.sh), npm, or cargo —
see [release.md](release.md).

### Maintain

```sh
stackr init [--bootstrap nix]       # write detected user-level provider preferences
stackr providers prefer [npm cargo nix…]  # show or set ordered PM preference
stackr packages list|add|remove <name>    # desired-state package names in stackr.yml
stackr search <query>               # host PMs if present + portable PMs + recipes
stackr install-package <name> [--provider <id>]  # install via prefer order, or only <id> (no recipe)
stackr apply                        # install every packages: entry (--yes for headless)
stackr doctor [--fix]               # includes PATH shadow warnings (informational)
stackr setup [--apps a,b] [--purge c] [--yes]
stackr core sync [--replace-all|--keep-all]
```

`stackr init --yes` writes a surgical `providers:` block to `stackr.yml`. It enables
only detected user-level managers and writes `allow_sudo: []`; it does not install a
missing manager. Use `stackr init --bootstrap nix` to explicitly install Nix through
the verified core Nix app recipe.

Desired-state flow: add names with `packages add`, set `providers prefer`, then
`apply --yes` (VM/Docker first boot) or `install-package` one at a time. Search uses
distro PMs only when already installed; nix/brew/npm/cargo/flatpak stay searchable
even when missing (stackr can install them as core apps). Custom recipes appear in
search when they match — that is how non-PM packages show up.

### Download cache (recipes)

```sh
stackr download <url> [--force] [--app-dir <path>]
```

Resolves `<url>` (follows redirects), stores the file **next to the app markdown**
(`$STACKR_APP_DIR/<basename>`, or `--app-dir`), and skips the transfer when that
file already exists. `--force` re-downloads. Needs `STACKR_APP_DIR` (set during
install/update) or `--app-dir`. Does **not** take the stackr lock, so an app’s
`install` / `update` script may call it (prefer `"$STACKR_BIN" download …`). A new
pin/channel that resolves to a new basename downloads once; later installs reuse it.

### App files

```sh
stackr app new <id>
stackr app validate [<id>…]         # errors fail; warnings (e.g. synthesized service links) print but stay ok
stackr app path <id>
stackr app edit <id>
stackr app diff <id>                # vs embedded core (ignores enabled/pin)
stackr app reset <id>               # replace from core; keeps enabled/pin; writes .bak
stackr app pin <id> <version>
stackr app pin <id> --clear
```

### Stacks

```sh
stackr stack add <dir|git-url> [--ref <ref>] [--subdir <dir>] [--name <name>]
                 [--enable all|default|<ids>] [--install]
                 [--on-conflict refuse|keep|replace] [--replace-all|--keep-all]
stackr stack list
stackr stack sync [<name>…] [--on-conflict refuse|keep|replace] [--replace-all|--keep-all]
stackr stack remove <name> [--purge-files]
```

See [stacks.md](stacks.md).

### Skills

```sh
stackr skills list
stackr skills add jasenmichael/stackr
stackr skills remove jasenmichael/stackr
stackr skills update
stackr skills sync                  # install is an alias
```

Needs Node/`npx` on PATH. Desired packages live in `stackr.yml` `skills:`. See [skills.md](skills.md).

### Packages

```sh
stackr gui                          # Linux window
stackr webui                        # local Nuxt UI
stackr mcp [-- …]                   # stdio MCP
stackr mcp-server [-- …]            # HTTP MCP on loopback
stackr services [-- …]              # service manager (needs --dir / STACKR_DIR)
```

Missing binaries download from the matching release (same as CLI version). These are the
**packages** that ship next to the CLI on the same tag. Overrides: `STACKR_GUI`,
`STACKR_WEBUI`, `STACKR_MCP`, `STACKR_MCP_SERVER`, `STACKR_SERVICES`,
`STACKR_INSTALL_DIR`. See [packages.md](packages.md).

`gui` and `webui` share the same pages and settings surfaces (edit/save `stackr.yml` +
`mcp-server.yml`, MCP Start/Stop on Settings, config paths, app user overrides,
`service.yml`) — [desktop.md](desktop.md), [webui.md](webui.md).

## JSON for agents

Prefer `--json` so an agent can parse plans and lists without scraping TTY tables:

```sh
stackr --json list
stackr --json info jq
stackr --json --dry-run install jq
stackr --json doctor
```

MCP tools wrap the same CLI; see [agents.md](agents.md).

## Sudo

Some core apps set `sudo: true` (nix bootstrap, docker, ollama, tailscale). stackr never
runs as root; the recipe may call `sudo`.

| Surface | How authentication works |
| --- | --- |
| CLI (interactive) | Plan warns; one `sudo -v` ticket, then the recipe’s own `sudo` |
| CLI `--yes` | No password prompt — needs passwordless sudo or a prior `sudo -v` |
| `stackr gui` | Sets `STACKR_SUDO_PASSWORD_STDIN=1`; on `sudo needed: <id>` (stderr) shows a password field and writes one line to the CLI stdin |
| `stackr webui` | Same handshake over authenticated loopback WebSocket: plan → password dialog → one `sudoPassword` message (never stored or logged) |
| MCP | Read-only tools only — no install/sudo password channel |

Password is never logged. Empty stdin on the handshake falls through to the non-interactive
preflight (fail fast, no hang).
