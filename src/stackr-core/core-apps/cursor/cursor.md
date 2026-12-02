---
schema: 1
label: Cursor
enabled: false
description: Cursor desktop editor plus the terminal agent CLI (cursor-agent / grok)
category: ai
tags: [agents, editor]
website: https://cursor.com
docs:
  [
    https://cursor.com/download,
    https://cursor.com/docs/cli/overview,
    https://x.ai/cli/unified/install.sh,
  ]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes: [cursor, cursor-agent, agent, grok]
source: { type: script }
version: cursor --version
version_regex: (?m)^([0-9]+\.[0-9]+\.[0-9]+)
install: |
  set -euo pipefail
  bin="${STACKR_BIN:-stackr}"
  chan="${STACKR_PIN:-latest}"
  mkdir -p "$HOME/.local/bin"
  case "$STACKR_ARCH" in aarch64) arch=arm64 ;; *) arch=x64 ;; esac
  case "$STACKR_OS" in
    linux)
      ai="$("$bin" download "https://api2.cursor.sh/updates/download/golden/linux-${arch}/cursor/${chan}")"
      "$bin" download "https://api2.cursor.sh/updates/download/golden/linux-${arch}-deb/cursor/${chan}" >/dev/null
      chmod 755 "$ai" && ln -sfn "$ai" "$HOME/.local/bin/cursor"
      ;;
    macos)
      dmg="$("$bin" download "https://api2.cursor.sh/updates/download/golden/darwin-${arch}/cursor/${chan}")"
      attach="$(hdiutil attach -nobrowse -readonly "$dmg" | awk 'END{print $NF}')"
      app="$(find "$attach" -maxdepth 1 -name '*.app' -print -quit)"
      mkdir -p "$HOME/Applications"
      dest="$HOME/Applications/$(basename "$app")"
      rm -rf "$dest" && cp -R "$app" "$dest"
      hdiutil detach "$attach" >/dev/null
      cli="$(find "$dest/Contents" -type f \( -name cursor -o -name grok \) | head -1)"
      ln -sfn "$cli" "$HOME/.local/bin/cursor"
      ;;
    *) echo "unsupported OS: $STACKR_OS" >&2; exit 1 ;;
  esac
  curl -fsSL https://x.ai/cli/unified/install.sh | bash
  [ -e "$HOME/.local/bin/agent-host" ] || [ -L "$HOME/.local/bin/agent-host" ] && ln -sfn agent-host "$HOME/.local/bin/cursor-agent"
update: |
  set -euo pipefail
  bin="${STACKR_BIN:-stackr}"
  chan="${STACKR_PIN:-latest}"
  mkdir -p "$HOME/.local/bin"
  case "$STACKR_ARCH" in aarch64) arch=arm64 ;; *) arch=x64 ;; esac
  case "$STACKR_OS" in
    linux)
      ai="$("$bin" download --force "https://api2.cursor.sh/updates/download/golden/linux-${arch}/cursor/${chan}")"
      "$bin" download --force "https://api2.cursor.sh/updates/download/golden/linux-${arch}-deb/cursor/${chan}" >/dev/null
      chmod 755 "$ai" && ln -sfn "$ai" "$HOME/.local/bin/cursor"
      ;;
    macos)
      dmg="$("$bin" download --force "https://api2.cursor.sh/updates/download/golden/darwin-${arch}/cursor/${chan}")"
      attach="$(hdiutil attach -nobrowse -readonly "$dmg" | awk 'END{print $NF}')"
      app="$(find "$attach" -maxdepth 1 -name '*.app' -print -quit)"
      mkdir -p "$HOME/Applications"
      dest="$HOME/Applications/$(basename "$app")"
      rm -rf "$dest" && cp -R "$app" "$dest"
      hdiutil detach "$attach" >/dev/null
      cli="$(find "$dest/Contents" -type f \( -name cursor -o -name grok \) | head -1)"
      ln -sfn "$cli" "$HOME/.local/bin/cursor"
      ;;
  esac
  if command -v grok >/dev/null 2>&1; then grok update; else curl -fsSL https://x.ai/cli/unified/install.sh | bash; fi
  [ -e "$HOME/.local/bin/agent-host" ] || [ -L "$HOME/.local/bin/agent-host" ] && ln -sfn agent-host "$HOME/.local/bin/cursor-agent"
uninstall: |
  set -euo pipefail
  rm -f "$HOME/.local/bin/cursor" "$HOME/.local/bin/cursor-agent" "$HOME/.local/bin/agent" "$HOME/.local/bin/agent-host" "$HOME/.local/bin/grok"
  rm -rf "$HOME/.grok/bin" "$HOME/.grok/downloads"
  rm -rf "$HOME/Applications/Cursor.app" "$HOME/Applications/Grok Build.app"
purge: |
  set -euo pipefail
  rm -rf "$HOME/.cursor" "$HOME/.config/Cursor" "$HOME/.local/share/cursor-agent" "$HOME/.grok"
  # Drop cached desktop builds next to this app file (keep the .md).
  find "${STACKR_APP_DIR:?}" -maxdepth 1 -type f \( -name 'Cursor-*.AppImage' -o -name 'cursor_*.deb' -o -name 'GrokBuild-*.dmg' -o -name 'Cursor-*.dmg' \) -delete
---
# Cursor

Desktop (AppImage + cached `.deb` on Linux, `.dmg` on macOS) and the agent CLI.
`stackr download` keeps files next to this markdown; install reuses them until the
pin/channel resolves a new name. Update uses `--force`. Agent:
`https://x.ai/cli/unified/install.sh`.
