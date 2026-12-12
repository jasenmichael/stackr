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
  agent_version=2026.12.10-bbb5732
  case "$STACKR_OS-$STACKR_ARCH" in
    linux-x86_64) agent_platform=linux/x64; agent_sha256=05cc4609d415b89d2ef087739d98c08c1cef8e01f96ffaf8ead766bab7794df5 ;;
    linux-aarch64) agent_platform=linux/arm64; agent_sha256=867102a8c063f1dff9333c443eb7f04a4c3a446bae9a4f03227d63afa70395cc ;;
    macos-x86_64) agent_platform=darwin/x64; agent_sha256=3a872d61bac269dac38c68c37ab735d2a496ceced73423b6407f690b3a6af95d ;;
    macos-aarch64) agent_platform=darwin/arm64; agent_sha256=cf50ffd75dd14682be97ccb03c7482c683afeab02b482fb9cee70cfb5602637f ;;
    *) echo "unsupported platform: $STACKR_OS-$STACKR_ARCH" >&2; exit 1 ;;
  esac
  agent_base="https://downloads.cursor.com/lab/${agent_version}/${agent_platform}"
  tmp="$(mktemp -d)"
  versions="$HOME/.local/share/cursor-agent/versions"
  mkdir -p "$versions"
  stage="$(mktemp -d "$versions/.tmp-${agent_version}.XXXXXX")"
  trap 'rm -rf "$tmp" "$stage"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/agent-cli-package.tar.gz" "$agent_base/agent-cli-package.tar.gz"
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/agent-cli-package.tar.gz.sha256" "$agent_base/agent-cli-package.tar.gz.sha256"
  expected_manifest="$agent_sha256  agent-cli-package.tar.gz"
  published_manifest="$(tr -d '\r\n' <"$tmp/agent-cli-package.tar.gz.sha256")"
  if [ "$published_manifest" != "$expected_manifest" ]; then
    echo "Cursor Agent checksum manifest changed" >&2
    exit 1
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmp" && printf '%s\n' "$expected_manifest" | sha256sum -c -)
  elif command -v shasum >/dev/null 2>&1; then
    got="$(shasum -a 256 "$tmp/agent-cli-package.tar.gz" | awk '{print $1}')"
    if [ "$got" != "$agent_sha256" ]; then
      echo "Cursor Agent checksum mismatch (expected $agent_sha256, got $got)" >&2
      exit 1
    fi
  else
    echo "Cursor Agent install requires sha256sum or shasum" >&2
    exit 1
  fi
  tar --strip-components=1 -xzf "$tmp/agent-cli-package.tar.gz" -C "$stage"
  final="$versions/$agent_version"
  rm -rf "$final" && mv "$stage" "$final"
  ln -sfn "$final/cursor-agent" "$HOME/.local/bin/agent"
  ln -sfn "$final/cursor-agent" "$HOME/.local/bin/cursor-agent"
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
  agent_version=2026.12.10-bbb5732
  case "$STACKR_OS-$STACKR_ARCH" in
    linux-x86_64) agent_platform=linux/x64; agent_sha256=05cc4609d415b89d2ef087739d98c08c1cef8e01f96ffaf8ead766bab7794df5 ;;
    linux-aarch64) agent_platform=linux/arm64; agent_sha256=867102a8c063f1dff9333c443eb7f04a4c3a446bae9a4f03227d63afa70395cc ;;
    macos-x86_64) agent_platform=darwin/x64; agent_sha256=3a872d61bac269dac38c68c37ab735d2a496ceced73423b6407f690b3a6af95d ;;
    macos-aarch64) agent_platform=darwin/arm64; agent_sha256=cf50ffd75dd14682be97ccb03c7482c683afeab02b482fb9cee70cfb5602637f ;;
    *) echo "unsupported platform: $STACKR_OS-$STACKR_ARCH" >&2; exit 1 ;;
  esac
  agent_base="https://downloads.cursor.com/lab/${agent_version}/${agent_platform}"
  tmp="$(mktemp -d)"
  versions="$HOME/.local/share/cursor-agent/versions"
  mkdir -p "$versions"
  stage="$(mktemp -d "$versions/.tmp-${agent_version}.XXXXXX")"
  trap 'rm -rf "$tmp" "$stage"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/agent-cli-package.tar.gz" "$agent_base/agent-cli-package.tar.gz"
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/agent-cli-package.tar.gz.sha256" "$agent_base/agent-cli-package.tar.gz.sha256"
  expected_manifest="$agent_sha256  agent-cli-package.tar.gz"
  published_manifest="$(tr -d '\r\n' <"$tmp/agent-cli-package.tar.gz.sha256")"
  if [ "$published_manifest" != "$expected_manifest" ]; then
    echo "Cursor Agent checksum manifest changed" >&2
    exit 1
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmp" && printf '%s\n' "$expected_manifest" | sha256sum -c -)
  elif command -v shasum >/dev/null 2>&1; then
    got="$(shasum -a 256 "$tmp/agent-cli-package.tar.gz" | awk '{print $1}')"
    if [ "$got" != "$agent_sha256" ]; then
      echo "Cursor Agent checksum mismatch (expected $agent_sha256, got $got)" >&2
      exit 1
    fi
  else
    echo "Cursor Agent install requires sha256sum or shasum" >&2
    exit 1
  fi
  tar --strip-components=1 -xzf "$tmp/agent-cli-package.tar.gz" -C "$stage"
  final="$versions/$agent_version"
  rm -rf "$final" && mv "$stage" "$final"
  ln -sfn "$final/cursor-agent" "$HOME/.local/bin/agent"
  ln -sfn "$final/cursor-agent" "$HOME/.local/bin/cursor-agent"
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
- **Agent CLI** → commands `agent` and `cursor-agent`. Stackr downloads pinned release
  2026.12.10-bbb5732, checks the separately published `.sha256` file against stackr's
  per-platform pinned SHA-256, verifies the archive, then extracts it.

`STACKR_OS` / `STACKR_ARCH` / `STACKR_PIN` / `STACKR_BIN` are injected by stackr for every
app recipe (see SPEC §6.2). Pin picks the desktop channel (`latest`, `3.32`, …).
