---
schema: 1
label: Cursor
enabled: false
description: Cursor desktop (cursor) and terminal agent CLI (agent)
category: ai
tags: [agents, editor]
website: https://cursor.com
docs: [https://cursor.com/download, https://cursor.com/docs/cli/overview]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: gui, name: cursor }
  - { kind: cli, name: agent }
source: { type: script }
version: cursor --version
version_regex: (?m)^([0-9]+\.[0-9]+\.[0-9]+)
install: |
  set -euo pipefail
  mkdir -p "$HOME/.local/bin"
  pin="${STACKR_PIN:-latest}"
  case "$STACKR_ARCH" in aarch64) a=arm64 ;; *) a=x64 ;; esac
  # Desktop → `cursor` on PATH (cached next to this .md via stackr download).
  case "$STACKR_OS" in
    linux)
      app="$("$STACKR_BIN" download "https://api2.cursor.sh/updates/download/golden/linux-${a}/cursor/${pin}")"
      chmod 755 "$app" && ln -sfn "$app" "$HOME/.local/bin/cursor"
      ;;
    macos)
      dmg="$("$STACKR_BIN" download "https://api2.cursor.sh/updates/download/golden/darwin-${a}/cursor/${pin}")"
      vol="$(hdiutil attach -nobrowse -readonly "$dmg" | awk 'END{print $NF}')"
      app="$(find "$vol" -maxdepth 1 -name '*.app' -print -quit)"
      mkdir -p "$HOME/Applications"
      dest="$HOME/Applications/$(basename "$app")"
      rm -rf "$dest" && cp -R "$app" "$dest"
      hdiutil detach "$vol" >/dev/null
      ln -sfn "$(find "$dest/Contents" -type f -name cursor | head -1)" "$HOME/.local/bin/cursor"
      ;;
    *) echo "unsupported OS: $STACKR_OS" >&2; exit 1 ;;
  esac
  # Agent CLI → `agent` on PATH (official installer).
  curl -fsSL https://x.ai/cli/unified/install.sh | bash
update: |
  set -euo pipefail
  mkdir -p "$HOME/.local/bin"
  pin="${STACKR_PIN:-latest}"
  case "$STACKR_ARCH" in aarch64) a=arm64 ;; *) a=x64 ;; esac
  case "$STACKR_OS" in
    linux)
      app="$("$STACKR_BIN" download --force "https://api2.cursor.sh/updates/download/golden/linux-${a}/cursor/${pin}")"
      chmod 755 "$app" && ln -sfn "$app" "$HOME/.local/bin/cursor"
      ;;
    macos)
      dmg="$("$STACKR_BIN" download --force "https://api2.cursor.sh/updates/download/golden/darwin-${a}/cursor/${pin}")"
      vol="$(hdiutil attach -nobrowse -readonly "$dmg" | awk 'END{print $NF}')"
      app="$(find "$vol" -maxdepth 1 -name '*.app' -print -quit)"
      mkdir -p "$HOME/Applications"
      dest="$HOME/Applications/$(basename "$app")"
      rm -rf "$dest" && cp -R "$app" "$dest"
      hdiutil detach "$vol" >/dev/null
      ln -sfn "$(find "$dest/Contents" -type f -name cursor | head -1)" "$HOME/.local/bin/cursor"
      ;;
  esac
  if command -v agent >/dev/null 2>&1; then
    # unified build answers `agent`; `grok update` refreshes the same feed when present
    command -v grok >/dev/null 2>&1 && grok update || curl -fsSL https://x.ai/cli/unified/install.sh | bash
  else
    curl -fsSL https://x.ai/cli/unified/install.sh | bash
  fi
uninstall: |
  set -euo pipefail
  rm -f "$HOME/.local/bin/cursor" "$HOME/.local/bin/agent" "$HOME/.local/bin/agent-host" "$HOME/.local/bin/grok"
  rm -rf "$HOME/.grok/bin" "$HOME/.grok/downloads"
  rm -rf "$HOME/Applications/Cursor.app" "$HOME/Applications/Grok Build.app"
purge: |
  set -euo pipefail
  rm -rf "$HOME/.cursor" "$HOME/.config/Cursor" "$HOME/.local/share/cursor-agent" "$HOME/.grok"
  find "${STACKR_APP_DIR:?}" -maxdepth 1 -type f \( -name 'Cursor-*.AppImage' -o -name 'GrokBuild-*.dmg' -o -name 'Cursor-*.dmg' \) -delete
---
# Cursor

- **Desktop** → command `cursor` (AppImage on Linux, `.app` on macOS). Cached beside this
  file with `stackr download`; skipped when that filename already exists.
- **Agent CLI** → command `agent` (official `https://x.ai/cli/unified/install.sh`).

`STACKR_OS` / `STACKR_ARCH` / `STACKR_PIN` / `STACKR_BIN` are injected by stackr for every
app recipe (see SPEC §6.2). Pin picks the desktop channel (`latest`, `3.32`, …).
