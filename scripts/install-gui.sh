#!/bin/sh
# Developer install: build stackr and stackr-gui from this git checkout and copy
# both into ~/.local/bin. Linux only. No sudo.
#
# Users do not run this. `stackr gui` downloads the published window from the
# same GitHub release as the CLI. See docs/development.md.
#
#   git clone https://github.com/jasenmichael/stackr.git
#   cd stackr
#   ./scripts/install-gui.sh
#
# Environment:
#   STACKR_INSTALL_DIR  where to put the binaries; default: ~/.local/bin
set -eu

INSTALL_DIR="${STACKR_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf 'stackr-gui-install: %s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }

[ "$(uname -s)" = Linux ] || die "stackr-gui is Linux-only (this script builds it from the checkout)"

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$root"
[ -f src/Cargo.toml ] || die "not a stackr checkout: $root"

command -v cargo >/dev/null 2>&1 || die "need cargo. Install Rust 1.89 or newer: https://rustup.rs"
command -v rustc >/dev/null 2>&1 || die "need rustc 1.89 or newer: https://rustup.rs"
command -v cc >/dev/null 2>&1 || die "need a C compiler (Debian/Ubuntu: sudo apt install build-essential)"
command -v pkg-config >/dev/null 2>&1 || die "need pkg-config (Debian/Ubuntu: sudo apt install pkg-config)"

ver=$(rustc --version | awk '{ print $2 }')
major=${ver%%.*}
rest=${ver#*.}
minor=${rest%%.*}
case "$major$minor" in
  *[!0-9]*) die "could not read the rustc version ($ver). Need 1.89 or newer." ;;
esac
if [ "$major" -lt 1 ] || { [ "$major" -eq 1 ] && [ "$minor" -lt 89 ]; }; then
  die "need rustc 1.89 or newer (found $ver). https://rustup.rs"
fi

apt_line="sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev"

if ! pkg-config --exists wayland-client; then
  die "missing wayland-client. On Debian/Ubuntu: $apt_line"
fi

have_soname() {
  ldconfig -p 2>/dev/null | grep -q "$1"
}

if ! pkg-config --exists xkbcommon || ! pkg-config --exists xkbcommon-x11; then
  if ! have_soname 'libxkbcommon\.so\.0' || ! have_soname 'libxkbcommon-x11\.so\.0'; then
    die "missing libxkbcommon. On Debian/Ubuntu: $apt_line"
  fi
fi

if ! have_soname 'libvulkan\.so\.1'; then
  die "missing libvulkan.so.1. On Debian/Ubuntu: $apt_line"
fi

icd_found=0
for dir in /usr/share/vulkan/icd.d /etc/vulkan/icd.d; do
  if [ -d "$dir" ] && find "$dir" -name '*.json' -print -quit 2>/dev/null | grep -q .; then
    icd_found=1
    break
  fi
done
if [ "$icd_found" = 0 ]; then
  say "warning: no Vulkan driver listed under /usr/share/vulkan/icd.d or /etc/vulkan/icd.d."
  say "warning: the window needs one. Debian/Ubuntu: sudo apt install mesa-vulkan-drivers"
fi

say "building release stackr and stackr-gui"
cargo build --release --manifest-path src/Cargo.toml -p stackr-cli -p stackr-gui

cli="$root/build/stackr/release/stackr"
gui="$root/build/stackr/release/stackr-gui"
[ -f "$cli" ] || die "build finished but $cli is missing"
[ -f "$gui" ] || die "build finished but $gui is missing"

mkdir -p "$INSTALL_DIR"
install_one() {
  src=$1
  name=$2
  tmp="$INSTALL_DIR/.$name.tmp.$$"
  cp "$src" "$tmp"
  chmod 755 "$tmp"
  mv -f "$tmp" "$INSTALL_DIR/$name"
}
install_one "$cli" stackr
install_one "$gui" stackr-gui

# User .desktop + hicolor icons (same assets stackr gui installs on launch).
data="${XDG_DATA_HOME:-$HOME/.local/share}"
icon_src="$root/assets/icon"
if [ -d "$icon_src" ]; then
  for size in 48 128 256 512; do
    d="$data/icons/hicolor/${size}x${size}/apps"
    mkdir -p "$d"
    if [ -f "$icon_src/stackr-${size}.png" ]; then
      cp "$icon_src/stackr-${size}.png" "$d/stackr-gui.png"
    fi
  done
  mkdir -p "$data/applications"
  cat >"$data/applications/stackr-gui.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=stackr
GenericName=Tool manager
Comment=Declarative user-level tool manager
Exec=$INSTALL_DIR/stackr-gui
Icon=stackr-gui
Terminal=false
Categories=Utility;System;Development;
StartupNotify=true
StartupWMClass=stackr-gui
Keywords=stackr;apps;tools;
EOF
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" >/dev/null 2>&1 || true
  say "installed $data/applications/stackr-gui.desktop + icons"
fi

say "installed $INSTALL_DIR/stackr ($("$INSTALL_DIR/stackr" --version 2>/dev/null || echo built-from-checkout))"
say "installed $INSTALL_DIR/stackr-gui"
say "run: stackr gui   # or open stackr from the app menu"
say "the window uses the stackr binary next to it. It needs WAYLAND_DISPLAY or DISPLAY."

case ":$PATH:" in
  *":$INSTALL_DIR:"* | *":$INSTALL_DIR/:"*) ;;
  *)
    say "$INSTALL_DIR is not on your PATH. Add it, e.g.:"
    say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.profile   # then open a new terminal"
    ;;
esac
