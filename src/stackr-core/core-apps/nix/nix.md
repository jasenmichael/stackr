---
schema: 1
label: Nix
enabled: false
description: Nix package manager, single-user on Linux (the store behind devbox global)
category: runtime
tags: [nix]
repo: https://github.com/NixOS/nix
website: https://nixos.org
docs: [https://nix.dev/manual/nix/latest/installation/installing-binary, https://nix.dev/manual/nix/latest/installation/uninstall]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: nix }
source: { type: script }
version: nix --version
check: github:NixOS/nix
# Official installer. Linux: single-user (`--no-daemon`): everything lives in /nix and
# $HOME, no daemon or /etc state, so it survives a container with both mounted.
# macOS only supports the multi-user (daemon) install.
install: |
  mode=--no-daemon
  [ "$STACKR_OS" = macos ] && mode=--daemon
  curl --proto '=https' --tlsv1.2 -sSfL https://nixos.org/nix/install | sh -s -- "$mode" --yes --no-modify-profile
# stackr loads Nix in new shells through env.sh (the installer's own rc edits are off).
# nix.sh only sets PATH when $USER is set, and containers often leave it unset.
env:
  - |
    : "${USER:=$(id -un)}"; export USER
    if [ -e "$HOME/.nix-profile/etc/profile.d/nix.sh" ]; then . "$HOME/.nix-profile/etc/profile.d/nix.sh"
    elif [ -e /nix/var/nix/profiles/default/etc/profile.d/nix-daemon.sh ]; then . /nix/var/nix/profiles/default/etc/profile.d/nix-daemon.sh; fi
update: nix upgrade-nix
uninstall: |
  if [ "$STACKR_OS" = macos ] || [ -e /etc/nix/nix.conf ] || [ -e /nix/receipt.json ]; then
    echo "multi-user Nix: follow https://nix.dev/manual/nix/latest/installation/uninstall" >&2
    exit 1
  fi
  # Single-user removal, as in the Nix manual.
  rm -rf "$HOME/.nix-profile" "$HOME/.nix-defexpr" "$HOME/.nix-channels" "$HOME/.local/state/nix" "$HOME/.cache/nix"
  # Store paths are read-only, even to their owner.
  if [ -w /nix ]; then chmod -R u+w /nix; rm -rf /nix/*; rmdir /nix 2>/dev/null || true; else sudo rm -rf /nix; fi
sudo: true
---
# Nix

The package store behind every `source: devbox` core app (`devbox global add` installs
nixpkgs packages). Installed with the official Nix installer.

**Needs sudo, once.** On Linux this is a single-user install: Nix keeps its store in
`/nix`, and creating that directory needs root (the installer runs `sudo mkdir /nix`
and hands it to you). After that, no sudo. macOS only supports the multi-user (daemon)
install, which needs sudo throughout; stackr's `uninstall` doesn't automate that one.

Why not `devbox setup nix`: Devbox 0.23 switched to the multi-user nix-installer, which
needs a running `nix-daemon` (systemd) and writes `/etc/nix`, build users and service
files. That breaks in containers and doesn't persist with only `/nix` + `$HOME`
mounted. Devbox uses whatever Nix it finds, so installing Nix first avoids it.

In a `--yes` or non-interactive run, stackr first checks `sudo -n true` and fails with a
clear error instead of hanging at a password prompt. Run `sudo -v` beforehand.

The installer runs with `--no-modify-profile`: stackr loads Nix in new shells through
its `env.sh` instead, and drops that line again on uninstall. When `/nix` is mounted into a container you can make it yours first
(`sudo chown $USER /nix`) and no sudo is needed at all.
