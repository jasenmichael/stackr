---
schema: 1
label: Tailscale
enabled: false
description: Private WireGuard mesh VPN (system service)
category: network
tags: [vpn, system]
repo: https://github.com/tailscale/tailscale
website: https://tailscale.com
docs: [https://tailscale.com/kb/1031/install-linux, https://tailscale.com/kb/1069/uninstall]
platforms: [linux-x86_64, linux-aarch64]
exposes:
  - { kind: cli, name: tailscale }
source: { type: script }
version: tailscale version
check: github:tailscale/tailscale
install: |
  # Download first, then run (a cut-off download never runs half a script).
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/i.sh" https://tailscale.com/install.sh && sh "$tmp/i.sh"
uninstall: |
  if command -v apt-get >/dev/null; then sudo apt-get remove -y tailscale
  elif command -v dnf >/dev/null; then sudo dnf remove -y tailscale
  elif command -v yum >/dev/null; then sudo yum remove -y tailscale
  else echo "unsupported package manager; see https://tailscale.com/kb/1069/uninstall" >&2; exit 1; fi
purge: sudo rm -rf /var/lib/tailscale
sudo: true
---
# Tailscale

**Needs sudo.** `tailscaled` is a system daemon that manages a network interface, so this
uses Tailscale's official install script, which adds Tailscale's package repository and
installs the `tailscale` package. Linux only; on macOS use the Tailscale app.

Afterwards run `sudo tailscale up` to log in. `--purge` deletes `/var/lib/tailscale`
(the node's state and keys).
