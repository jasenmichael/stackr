#!/bin/sh
# stackr installer: downloads a release archive from GitHub, verifies its sha256,
# and installs `stackr` into ~/.local/bin. No sudo.
#
#   curl -fsSL https://github.com/jasenmichael/stackr/releases/latest/download/install.sh | sh
#
# Environment:
#   STACKR_VERSION      release tag to install (e.g. v0.1.0); default: latest
#   STACKR_INSTALL_DIR  where to put `stackr`; default: ~/.local/bin
#   STACKR_INSTALL_BASE_URL  release download base (testing/mirrors);
#                       default: https://github.com/jasenmichael/stackr/releases
set -eu

REPO_URL="${STACKR_INSTALL_BASE_URL:-https://github.com/jasenmichael/stackr/releases}"
VERSION="${STACKR_VERSION:-latest}"
INSTALL_DIR="${STACKR_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf 'stackr-install: %s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }

case "$(uname -s)" in
  Linux) os=unknown-linux-musl ;;
  Darwin) os=apple-darwin ;;
  *) die "unsupported OS: $(uname -s) (stackr supports Linux and macOS)" ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) die "unsupported CPU architecture: $(uname -m) (stackr supports x86_64 and aarch64)" ;;
esac
# Rosetta: prefer the native arm64 build on Apple Silicon.
if [ "$os" = apple-darwin ] && [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
  arch=aarch64
fi
target="$arch-$os"
archive="stackr-$target.tar.gz"

if [ "$VERSION" = latest ]; then
  base="$REPO_URL/latest/download"
else
  base="$REPO_URL/download/$VERSION"
fi

if command -v curl >/dev/null 2>&1; then
  fetch() { curl --proto '=https,file' -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q -O "$2" "$1"; }
else
  die "need curl or wget"
fi

if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  die "need sha256sum or shasum to verify the download"
fi

tmp="$(mktemp -d 2>/dev/null || mktemp -d -t stackr)"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading $archive ($VERSION)"
fetch "$base/$archive" "$tmp/$archive" || die "download failed: $base/$archive"
fetch "$base/$archive.sha256" "$tmp/$archive.sha256" || die "checksum download failed: $base/$archive.sha256"

want="$(cut -d' ' -f1 <"$tmp/$archive.sha256" | tr 'A-F' 'a-f')"
got="$(sha256 "$tmp/$archive")"
case "$want" in
  *[!0-9a-f]* | "") die "malformed checksum file $archive.sha256" ;;
esac
[ "${#want}" -eq 64 ] || die "malformed checksum file $archive.sha256"
[ "$want" = "$got" ] || die "sha256 mismatch for $archive (expected $want, got $got)"
say "sha256 ok"

mkdir "$tmp/x"
tar -xzf "$tmp/$archive" -C "$tmp/x"
bin="$tmp/x/stackr-$target/stackr"
[ -f "$bin" ] || bin="$tmp/x/stackr"
[ -f "$bin" ] || die "'stackr' not found inside $archive"

mkdir -p "$INSTALL_DIR"
# Write next to the target, then rename: atomic, and safe while stackr is running.
cp "$bin" "$INSTALL_DIR/.stackr.tmp.$$"
chmod 755 "$INSTALL_DIR/.stackr.tmp.$$"
mv -f "$INSTALL_DIR/.stackr.tmp.$$" "$INSTALL_DIR/stackr"
say "installed $INSTALL_DIR/stackr ($("$INSTALL_DIR/stackr" --version 2>/dev/null || echo "$VERSION"))"

case ":$PATH:" in
  *":$INSTALL_DIR:"* | *":$INSTALL_DIR/:"*) ;;
  *)
    say "$INSTALL_DIR is not on your PATH. Add it, e.g.:"
    say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.profile   # then open a new terminal"
    ;;
esac
