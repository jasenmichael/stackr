# stackr

stackr installs and updates the tools on your machine from a folder of small Markdown files. You say which tools you want. stackr installs them into your home directory, keeps them up to date, and can remove them. Nothing is stored as "installed" unless the tool is actually on your PATH.

There is a command line, `stackr`, and a Linux desktop window, `stackr-gui`. The window is a view of the same commands. It does not install tools by itself.

## Install the CLI

Linux (x86_64 and aarch64) and macOS (Intel and Apple silicon):

```sh
curl -fsSL https://github.com/jasenmichael/stackr/releases/latest/download/install.sh | sh
```

That puts `stackr` in `~/.local/bin`. No sudo. `~/.local/bin` needs to be on your PATH.

```sh
npm i -g @jasenmichael/stackr
```

## Open the desktop window

On Linux, after the CLI is installed:

```sh
stackr gui
```

That downloads `stackr-gui` from the same GitHub release as the CLI, puts it in `~/.local/bin`, and opens the window. The next `stackr gui` just opens it.

`stackr gui --dry-run` prints the download and does not install or open a window.

The window needs a normal Linux desktop (Wayland or X11). It does not need a compiler.

## Learn more

- [docs/guide.md](docs/guide.md): day-to-day commands, app files, and what the window shows
- [docs/development.md](docs/development.md): build from this git checkout
- [SPEC.md](SPEC.md): the specification
- [CHANGELOG.md](CHANGELOG.md) and [ROADMAP.md](ROADMAP.md)

## License

MIT OR Apache-2.0
