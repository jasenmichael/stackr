# stackr

**Search, install, update, and remove the tools on your machine from a desired-state package list and optional Markdown recipes.**

One CLI. Packages: Linux window, local web UI, MCP for agents, service manager. Same release tag.
Gui ≡ webui (same pages; Settings search/add/apply `packages:` and edit/save `stackr.yml` + MCP).

Docs: **[jasenmichael.github.io/stackr](https://jasenmichael.github.io/stackr/)**

## Install

```sh
curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh
```

```sh
npm i -g @jasenmichael/stackr
```

```sh
cargo install stackr-cli
```

The crate is `stackr-cli` because `stackr` on crates.io is a different crate. The command is `stackr`.

## Quick start

```sh
stackr search ripgrep
stackr packages add ripgrep
stackr apply --yes
stackr gui                 # Linux window
stackr webui               # local web UI
stackr mcp                 # stdio MCP for agents
```

## Docs

| | |
| --- | --- |
| [Getting started](docs/guide.md) | Install and first commands |
| [CLI](docs/cli.md) | Every command |
| [Agents & MCP](docs/agents.md) | Skills, stdio MCP, HTTP MCP, services |
| [Packages](docs/packages.md) | gui, webui, mcp, services |
| [Development](docs/development.md) | From source and contributing |
| [Release](docs/release.md) | Signing, packages on the same tag |
| [Changelog](CHANGELOG.md) | |

## License

Licensed under [GNU GPL v3](LICENSE) (`GPL-3.0-only`).
