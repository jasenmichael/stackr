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
  # Single-user /nix is owned by you. If it isn't writable, stackr won't escalate:
  # remove it yourself (see the body).
  if [ -w /nix ]; then rm -rf /nix; else echo "/nix is not writable by $USER; remove it manually" >&2; exit 1; fi
---
# Nix

Installed by Devbox (`devbox setup nix`). On Linux as a non-root user this is a
single-user install; as root Devbox picks multi-user mode.

stackr never calls sudo. Nix itself needs `/nix` to exist: on a machine where
you can't create it, Nix's installer may ask for elevated rights once. That
happens inside the installer, outside stackr's control.

After uninstalling, remove the Nix lines the installer added to your shell rc.

Nix packages live in `/nix`, not `$HOME`, so they don't survive a container whose
only persistent mount is the home directory.
