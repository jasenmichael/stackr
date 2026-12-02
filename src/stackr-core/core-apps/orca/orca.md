---
schema: 1
label: Orca
enabled: false
description: Multi-agent IDE for running a fleet of coding agents (Linux AppImage)
category: ai
tags: [agents, editor]
repo: https://github.com/stablyai/orca
website: https://orca.dev
docs: [https://orca.dev/download, https://github.com/stablyai/orca#install]
platforms: [linux-x86_64, linux-aarch64]
exposes:
  - { kind: gui, name: orca-ide }
source: { type: script }
version: orca-ide --version
check: github:stablyai/orca
install: |
  case "$STACKR_ARCH" in aarch64) asset=orca-linux-arm64.AppImage yml=latest-linux-arm64.yml ;; *) asset=orca-linux.AppImage yml=latest-linux.yml ;; esac
  if [ -n "${STACKR_PIN:-}" ]; then base="https://github.com/stablyai/orca/releases/download/v${STACKR_PIN#v}"; else base=https://github.com/stablyai/orca/releases/latest/download; fi
  tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
  curl -fsSL "$base/$yml" -o "$tmp/latest.yml"
  want="$(grep -A1 "url: $asset\$" "$tmp/latest.yml" | sed -n 's/^ *sha512: //p' | base64 -d | od -An -v -tx1 | tr -d ' \n')"
  curl -fsSL "$base/$asset" -o "$tmp/orca"
  got="$(sha512sum "$tmp/orca" | cut -d' ' -f1)"
  if [ -z "$want" ] || [ "$want" != "$got" ]; then echo "sha512 mismatch for $asset (expected '$want', got '$got')" >&2; exit 1; fi
  mkdir -p "$HOME/.local/bin"
  chmod 755 "$tmp/orca" && mv -f "$tmp/orca" "$HOME/.local/bin/orca-ide"
uninstall: rm -f "$HOME/.local/bin/orca-ide"
purge: rm -rf "$HOME/.config/orca"
---
# Orca

Downloads the official Linux AppImage from GitHub releases into
`~/.local/bin/orca-ide`, as your user, with no sudo. The sha512 is checked against
the release's `latest-linux*.yml` (the release has no checksums file for the
AppImage, so the built-in `github-release` source can't verify it).

Linux only. On macOS use the `.dmg` from orca.dev or
`brew install --cask stablyai/orca/orca`.

AppImages need FUSE 2 (`libfuse2`/`libfuse2t64` on Debian/Ubuntu) to start. Without
it, run `orca-ide --appimage-extract-and-run`. Settings live in `~/.config/orca`.
