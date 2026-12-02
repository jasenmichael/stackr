---
schema: 1
label: Flatpak
enabled: false
description: Next-generation Linux application distribution (CLI)
category: runtime
tags: [flatpak, desktop, packaging]
repo: https://github.com/flatpak/flatpak
website: https://flatpak.org
docs:
  - https://docs.flatpak.org/en/latest/using-flatpak.html
  - https://docs.flathub.org/docs/for-users/user-vs-system-install
platforms: [linux-x86_64, linux-aarch64]
exposes:
  - { kind: cli, name: flatpak }
source: { type: nix, package: flatpak }
# nixpkgs flatpak is user-level. Distro packages also work — adopt if already on PATH.
# Apps that use source: flatpak should depends: [flatpak] and install with --user only.
---
# Flatpak

Installs the **Flatpak CLI** via the user Nix profile. Use it so stackr apps with
`source: flatpak` can install Flathub apps **per-user** (`flatpak install --user`)
without root.

## Notes

- Prefer **`--user`** remotes and apps (stackr’s typed `flatpak` source always does).
- If `flatpak` is already on PATH from your distro, `stackr adopt flatpak` instead of
  reinstalling.
- First Flathub use may download large runtimes; give installs a long timeout.
