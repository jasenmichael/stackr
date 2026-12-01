# stackr

**Install, update, and remove the tools on your machine from a folder of Markdown files.**

One CLI. Companions: Linux window, local web UI, MCP for agents, service manager. Same release tag.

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
stackr list
stackr install jq --yes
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
| [Companions](docs/companions.md) | gui, webui, mcp, services |
| [Development](docs/development.md) | From source and contributing |
| [Changelog](CHANGELOG.md) | |

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
