---
schema: 1
label: Nix
enabled: false
description: "Nix package manager, single-user on Linux (store behind source: nix apps)"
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
  set -euo pipefail
  mode=--no-daemon
  [ "$STACKR_OS" = macos ] && mode=--daemon
  version=2.36.0
  installer_sha256=8388dfd4d3c3a0c2dc79f764d453eafcc244255f47c93c1958f4775af22f0353
  base="https://releases.nixos.org/nix/nix-${version}"
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/install" "$base/install"
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/install.sha256" "$base/install.sha256"
  published="$(tr -d '[:space:]' <"$tmp/install.sha256")"
  if [ "$published" != "$installer_sha256" ]; then
    echo "Nix installer checksum manifest changed (expected $installer_sha256, got $published)" >&2
    exit 1
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    got="$(sha256sum "$tmp/install" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    got="$(shasum -a 256 "$tmp/install" | awk '{print $1}')"
  else
    echo "Nix install requires sha256sum or shasum" >&2
    exit 1
  fi
  if [ "$got" != "$published" ]; then
    echo "Nix installer checksum mismatch (expected $published, got $got)" >&2
    exit 1
  fi
  sh "$tmp/install" "$mode" --yes --no-modify-profile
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

The package store behind every `source: nix` core app (`nix profile add nixpkgs#…`
links into `~/.nix-profile`). Installs pinned Nix 2.36.0 from the official release,
after its installer matches both the separately published `install.sha256` and stackr's
pinned SHA-256.

**Needs sudo, once.** On Linux this is a single-user install: Nix keeps its store in
`/nix`, and creating that directory needs root (the installer runs `sudo mkdir /nix`
and hands it to you). After that, no sudo. macOS only supports the multi-user (daemon)
install, which needs sudo throughout; stackr's `uninstall` doesn't automate that one.

Linux uses `--no-daemon` so the store persists with only `/nix` + `$HOME` mounted
(no nix-daemon / `/etc/nix` requirement).

In a `--yes` or non-interactive run, stackr first checks `sudo -n true` and fails with a
clear error instead of hanging at a password prompt. Run `sudo -v` beforehand.

The installer runs with `--no-modify-profile`: stackr loads Nix in new shells through
its `env.sh` instead, and drops that line again on uninstall. When `/nix` is mounted into a container you can make it yours first
(`sudo chown $USER /nix`) and no sudo is needed at all.
