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
# Probe the agent CLI — the desktop AppImage is a full Electron GUI and does not
# reliably answer `--version` in headless/Docker (hangs / non-zero).
version: agent --version
version_regex: (?m)^([0-9]{4}\.[0-9]{2}\.[0-9]{2}(?:-[0-9a-f]+)?)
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
      mkdir -p "$HOME/.local/share/applications"
      {
        printf '%s\n' \
          '[Desktop Entry]' \
          'Type=Application' \
          'Name=Cursor' \
          'Comment=Cursor editor' \
          "Exec=$HOME/.local/bin/cursor %U" \
          "TryExec=$HOME/.local/bin/cursor" \
          'Terminal=false' \
          'Categories=Development;IDE;' \
          'StartupWMClass=Cursor'
      } >"$HOME/.local/share/applications/cursor.desktop"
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
  # Agent CLI → `agent` on PATH (https://cursor.com/docs/cli/overview).
  curl -fsSL https://cursor.com/install | bash
update: |
  set -euo pipefail
  mkdir -p "$HOME/.local/bin"
  pin="${STACKR_PIN:-latest}"
  case "$STACKR_ARCH" in aarch64) a=arm64 ;; *) a=x64 ;; esac
  case "$STACKR_OS" in
    linux)
      app="$("$STACKR_BIN" download --force "https://api2.cursor.sh/updates/download/golden/linux-${a}/cursor/${pin}")"
      chmod 755 "$app" && ln -sfn "$app" "$HOME/.local/bin/cursor"
      mkdir -p "$HOME/.local/share/applications"
      {
        printf '%s\n' \
          '[Desktop Entry]' \
          'Type=Application' \
          'Name=Cursor' \
          'Comment=Cursor editor' \
          "Exec=$HOME/.local/bin/cursor %U" \
          "TryExec=$HOME/.local/bin/cursor" \
          'Terminal=false' \
          'Categories=Development;IDE;' \
          'StartupWMClass=Cursor'
      } >"$HOME/.local/share/applications/cursor.desktop"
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
    agent update || curl -fsSL https://cursor.com/install | bash
  else
    curl -fsSL https://cursor.com/install | bash
  fi
uninstall: |
  set -euo pipefail
  rm -f "$HOME/.local/bin/cursor" "$HOME/.local/bin/agent" "$HOME/.local/bin/cursor-agent"
  rm -f "$HOME/.local/share/applications/cursor.desktop"
  rm -rf "$HOME/Applications/Cursor.app"
  rm -rf "$HOME/.local/share/cursor-agent"
purge: |
  set -euo pipefail
  rm -rf "$HOME/.cursor" "$HOME/.config/Cursor" "$HOME/.local/share/cursor-agent"
  find "${STACKR_APP_DIR:?}" -maxdepth 1 -type f \( -name 'Cursor-*.AppImage' -o -name 'Cursor-*.dmg' \) -delete
---
# Cursor

- **Desktop** → command `cursor` (AppImage on Linux, `.app` on macOS). Cached beside this
  file with `stackr download`; skipped when that filename already exists. On Linux the
  install also writes `~/.local/share/applications/cursor.desktop` so the app menu can
  launch it.
- **Agent CLI** → command `agent` via `https://cursor.com/install` (also `cursor-agent`).

`STACKR_OS` / `STACKR_ARCH` / `STACKR_PIN` / `STACKR_BIN` are injected by stackr for every
app recipe (see SPEC §6.2). Pin picks the desktop channel (`latest`, `3.32`, …).
