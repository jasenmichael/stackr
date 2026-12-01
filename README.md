# stackr

**Install, update, and remove the tools on your machine from a folder of Markdown files.**

One command line tool. A Linux window that runs that same tool. Nothing is installed as root except when an app file says it needs `sudo`.

Docs: **[jasenmichael.github.io/stackr](https://jasenmichael.github.io/stackr/)**

## Install

Shell:

```sh
curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh
```

npm:

```sh
npm i -g @jasenmichael/stackr
```

Cargo:

```sh
cargo install stackr-cli
```

The crate is `stackr-cli` because `stackr` on crates.io is a different crate. The command is `stackr`.

On Linux, the shell installer and `npm i -g` also install `stackr-gui` from that same release. A cargo install gets the window from the `stackr-gui` crate at the same version. `stackr update stackr` updates the window too.

Open the window on Linux:

```sh
stackr gui
```

## What you get

| | |
| --- | --- |
| `stackr` | the CLI. Lists apps, installs, updates, removes, and checks versions. |
| `stackr gui` | Linux window from the same release (downloads if needed). |
| `stackr webui` / `mcp` / `mcp-server` / `services` | companions from that same release (webui also falls back to bun/pnpm). |
| App files | one Markdown file per tool, in `~/.stackr/apps`. Enable a line and the tool is installed into your home directory. |
| Stacks | a directory or a git repo of app files you sync on top of the built-in set. |

Front ends run the CLI. They do not install tools on their own, and they do not run `sudo` themselves.

## Docs

- [Guide](https://jasenmichael.github.io/stackr/guide.html)
- [Desktop](https://jasenmichael.github.io/stackr/desktop.html)
- [Development](docs/development.md)
- [Changelog](CHANGELOG.md)

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
