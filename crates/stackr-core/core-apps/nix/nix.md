---
schema: 1
label: Nix
enabled: false
description: Nix package manager (installed via Devbox)
category: runtime
website: https://nixos.org
docs: [https://www.jetify.com/docs/devbox/installing-devbox/, https://nix.dev/manual/nix/latest/installation/uninstall]
depends: [devbox]
exposes: [nix]
source: { type: script }
version: nix --version
# `devbox setup nix` runs Devbox's Nix installer non-interactively when stdout
# isn't a TTY. If Nix is already installed (any mode) this app is already
# "installed" and nothing runs.
install: devbox setup nix
uninstall: |
  # Single-user Nix removal (see the Nix manual's uninstall page).
  # Multi-user (daemon) installs need the manual's multi-user steps instead.
  rm -rf "$HOME/.nix-profile" "$HOME/.nix-defexpr" "$HOME/.nix-channels" "$HOME/.local/state/nix" "$HOME/.cache/nix"
  if [ -w /nix ]; then rm -rf /nix; else sudo rm -rf /nix; fi
sudo: true
---
# Nix

Installed by Devbox (`devbox setup nix`). On Linux as a non-root user this is a
single-user install; as root Devbox picks multi-user mode.

**Needs sudo.** Nix keeps its store in `/nix`, and creating that directory
needs root, even for a single-user install. Uninstalling needs sudo too, unless
`/nix` is owned by you. This is the only core app that uses sudo.

In an interactive run, sudo asks for your password as usual. In a `--yes` or
non-interactive run, stackr first checks `sudo -n true` and fails with a clear
error instead of hanging at a password prompt. Run `sudo -v` beforehand to cache
your credentials, or install from a terminal.

After uninstalling, remove the Nix lines the installer added to your shell rc.

Nix packages live in `/nix`, not `$HOME`, so they don't survive a container whose
only persistent mount is the home directory.
