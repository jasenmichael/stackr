#!/bin/sh
# stackr installer: installs a release archive by default, or builds the CLI from git
# when STACKR_SOURCE is enabled. Installs `stackr` into ~/.local/bin. No sudo.
#
# Verification: with `minisign` installed, the release's SHA256SUMS must carry a valid
# minisign signature from the stackr release key (embedded below), and the archive must
# match it. Without minisign it falls back to the archive's .sha256 file, with a warning
# (that checks integrity, not who published the release).
#
#   curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh
#
# Environment:
#   STACKR_VERSION      release tag to install (e.g. v0.0.1); default: latest
#   STACKR_INSTALL_DIR  where to put `stackr`; default: ~/.local/bin
#   STACKR_INSTALL_BASE_URL  release download base (testing/mirrors);
#                       default: https://github.com/jasenmichael/stackr/releases
#   STACKR_SOURCE       1, true, or yes to build the CLI from git; default: disabled
#   STACKR_BRANCH       git branch to install in source mode; default: main
#   STACKR_REPO         git repository to clone in source mode;
#                       default: https://github.com/jasenmichael/stackr.git
#   STACKR_REF          full commit SHA to install in source mode; default: branch tip
set -eu

# Release signing public key. Stamped in from src/stackr-core/minisign.pub when the
# release builds this script (scripts/build-install-sh.sh); don't edit it here.
MINISIGN_PUBKEY='@STACKR_MINISIGN_PUBKEY@'

REPO_URL="${STACKR_INSTALL_BASE_URL:-https://github.com/jasenmichael/stackr/releases}"
VERSION="${STACKR_VERSION:-latest}"
INSTALL_DIR="${STACKR_INSTALL_DIR:-$HOME/.local/bin}"
SOURCE_BRANCH="${STACKR_BRANCH:-main}"
SOURCE_REPO="${STACKR_REPO:-https://github.com/jasenmichael/stackr.git}"
SOURCE_REF="${STACKR_REF:-}"

say() { printf 'stackr-install: %s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }
source_git() { GIT_ALLOW_PROTOCOL=https git "$@"; }

case "${STACKR_SOURCE:-}" in
  1 | true | yes)
    command -v git >/dev/null 2>&1 || die "need git on PATH for a source install"
    command -v cargo >/dev/null 2>&1 || die "need cargo on PATH for a source install"
    case "$SOURCE_REPO" in
      https://*) ;;
      *) die "STACKR_REPO must use HTTPS" ;;
    esac
    if [ -n "$SOURCE_REF" ]; then
      case "$SOURCE_REF" in
        *[!0-9a-f]*) die "STACKR_REF must be a full commit SHA" ;;
      esac
      [ "${#SOURCE_REF}" -eq 40 ] || [ "${#SOURCE_REF}" -eq 64 ] ||
        die "STACKR_REF must be a full commit SHA"
    fi

    tmp="$(mktemp -d 2>/dev/null || mktemp -d -t stackr)"
    trap 'rm -rf "$tmp"' EXIT INT TERM
    say "cloning source branch $SOURCE_BRANCH over HTTPS"
    source_git clone --depth 1 --single-branch --branch "$SOURCE_BRANCH" -- "$SOURCE_REPO" "$tmp/source" ||
      die "git clone failed for source branch $SOURCE_BRANCH"
    if [ -n "$SOURCE_REF" ]; then
      source_git -C "$tmp/source" fetch --depth 1 origin "$SOURCE_REF" ||
        die "git fetch failed for STACKR_REF $SOURCE_REF"
      source_git -C "$tmp/source" checkout --detach "$SOURCE_REF" ||
        die "git checkout failed for STACKR_REF $SOURCE_REF"
    fi
    resolved_sha="$(source_git -C "$tmp/source" rev-parse --verify 'HEAD^{commit}')" ||
      die "could not resolve cloned source commit"
    case "$resolved_sha" in
      *[!0-9a-f]* | "") die "git returned an invalid source commit SHA" ;;
    esac
    [ "${#resolved_sha}" -eq 40 ] || [ "${#resolved_sha}" -eq 64 ] ||
      die "git returned an invalid source commit SHA"
    if [ -n "$SOURCE_REF" ] && [ "$resolved_sha" != "$SOURCE_REF" ]; then
      die "resolved source commit $resolved_sha does not match STACKR_REF $SOURCE_REF"
    fi
    say "resolved source commit: $resolved_sha"
    say "warning: unsigned source install; release signature verification does not apply"
    say "building stackr from source"
    cargo install --locked --path "$tmp/source/src/stackr" --root "$tmp/cargo" ||
      die "cargo install failed"
    [ -f "$tmp/cargo/bin/stackr" ] || die "cargo install did not produce stackr"

    mkdir -p "$INSTALL_DIR"
    cp "$tmp/cargo/bin/stackr" "$INSTALL_DIR/.stackr.tmp.$$"
    chmod 755 "$INSTALL_DIR/.stackr.tmp.$$"
    mv -f "$INSTALL_DIR/.stackr.tmp.$$" "$INSTALL_DIR/stackr"
    say "installed $INSTALL_DIR/stackr from source commit $resolved_sha"

    case ":$PATH:" in
      *":$INSTALL_DIR:"* | *":$INSTALL_DIR/:"*) ;;
      *)
        say "$INSTALL_DIR is not on your PATH. Add it, e.g.:"
        say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.profile   # then open a new terminal"
        ;;
    esac
    exit 0
    ;;
esac

case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=darwin ;;
  *) die "unsupported OS: $(uname -s) (stackr supports Linux and macOS)" ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) die "unsupported CPU architecture: $(uname -m) (stackr supports x86_64 and aarch64)" ;;
esac
# Rosetta: prefer the native arm64 build on Apple Silicon.
if [ "$os" = darwin ] && [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
  arch=aarch64
fi
target="$arch-$os"
archive="stackr-$target.tar.gz"

# file:// is allowed only for a custom base URL (tests, local mirrors).
if [ -n "${STACKR_INSTALL_BASE_URL:-}" ]; then
  protos='=https,file'
else
  protos='=https'
fi
if command -v curl >/dev/null 2>&1; then
  fetch() { curl --proto "$protos" --tlsv1.2 -fsSL "$1" -o "$2"; }
  # Where $1 redirects to (GitHub's releases/latest -> releases/tag/<tag>).
  resolve() { curl --proto "$protos" --tlsv1.2 -fsSL -o /dev/null -w '%{url_effective}' "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q --https-only -O "$2" "$1"; }
  resolve() { wget -q --https-only --max-redirect=5 -S -O /dev/null "$1" 2>&1 | sed -n 's/^ *[Ll]ocation: *//p' | tail -n1 | tr -d '\r'; }
else
  die "need curl or wget"
fi

# Bind "latest" to a concrete tag first, so the signature can be checked against it.
if [ "$VERSION" = latest ]; then
  url="$(resolve "$REPO_URL/latest" 2>/dev/null || true)"
  tag="${url##*/tag/}"
  case "$url" in
    */tag/v[0-9]*) case "$tag" in *[!A-Za-z0-9.+_-]*) ;; *) VERSION="$tag" ;; esac ;;
  esac
fi
if [ "$VERSION" = latest ]; then
  base="$REPO_URL/latest/download"
else
  base="$REPO_URL/download/$VERSION"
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

check_hex() {
  case "$1" in
    *[!0-9a-f]* | "") die "malformed checksum for $archive in $2" ;;
  esac
  [ "${#1}" -eq 64 ] || die "malformed checksum for $archive in $2"
}

case "$MINISIGN_PUBKEY" in
  RW*) have_key=1 ;;
  *) have_key=0 ;;
esac
if [ "$have_key" = 1 ] && command -v minisign >/dev/null 2>&1; then
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" ||
    die "this release has no SHA256SUMS, so it can't be signature-checked: $base/SHA256SUMS"
  fetch "$base/SHA256SUMS.minisig" "$tmp/SHA256SUMS.minisig" ||
    die "this release has no SHA256SUMS.minisig, so it can't be signature-checked (releases before signing was added aren't signed)"
  comment="$(minisign -V -Q -P "$MINISIGN_PUBKEY" -m "$tmp/SHA256SUMS" -x "$tmp/SHA256SUMS.minisig" 2>/dev/null)" ||
    die "signature verification FAILED for SHA256SUMS: not signed by the stackr release key. Not installing."
  if [ "$VERSION" = latest ]; then
    # Couldn't resolve the tag: at least require a stackr release signature.
    case "$comment" in
      "stackr-release v"[0-9]*) ;;
      *) die "SHA256SUMS was signed for '$comment', not a stackr release. Not installing." ;;
    esac
  elif [ "$comment" != "stackr-release $VERSION" ]; then
    die "SHA256SUMS was signed for '$comment', not 'stackr-release $VERSION'. Not installing."
  fi
  want="$(awk -v n="$archive" '{ f = $2; sub(/^\*/, "", f); if (f == n) { print tolower($1); exit } }' "$tmp/SHA256SUMS")"
  [ -n "$want" ] || die "the signed SHA256SUMS doesn't list $archive"
  check_hex "$want" SHA256SUMS
  verified="minisign signature ok ($comment), sha256 ok"
else
  if [ "$have_key" = 1 ]; then
    say "warning: minisign not found; checking the sha256 only (integrity, not authenticity)."
    say "warning: install minisign (https://jedisct1.github.io/minisign/) to verify the release signature."
  else
    say "warning: this install.sh has no embedded release key; checking the sha256 only."
  fi
  fetch "$base/$archive.sha256" "$tmp/$archive.sha256" || die "checksum download failed: $base/$archive.sha256"
  want="$(cut -d' ' -f1 <"$tmp/$archive.sha256" | tr 'A-F' 'a-f')"
  check_hex "$want" "$archive.sha256"
  verified="sha256 ok"
fi
got="$(sha256 "$tmp/$archive")"
[ "$want" = "$got" ] || die "sha256 mismatch for $archive (expected $want, got $got)"
say "$verified"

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

# The window ships in the same release, Linux only. Same checksum rules as the CLI.
# Local/file mirrors used by Docker E2E may ship CLI-only — warn and continue.
if [ "$os" = linux ]; then
  gui_archive="stackr-gui-$arch-unknown-linux-gnu.tar.gz"
  say "downloading $gui_archive ($VERSION)"
  if fetch "$base/$gui_archive" "$tmp/$gui_archive"; then
    if [ -f "$tmp/SHA256SUMS" ]; then
      want="$(awk -v n="$gui_archive" '{ f = $2; sub(/^\*/, "", f); if (f == n) { print tolower($1); exit } }' "$tmp/SHA256SUMS")"
      [ -n "$want" ] || die "the signed SHA256SUMS doesn't list $gui_archive"
    else
      fetch "$base/$gui_archive.sha256" "$tmp/$gui_archive.sha256" ||
        die "checksum download failed: $base/$gui_archive.sha256"
      want="$(cut -d' ' -f1 <"$tmp/$gui_archive.sha256" | tr 'A-F' 'a-f')"
    fi
    case "$want" in
      *[!0-9a-f]* | "") die "malformed checksum for $gui_archive" ;;
    esac
    [ "${#want}" -eq 64 ] || die "malformed checksum for $gui_archive"
    got="$(sha256 "$tmp/$gui_archive")"
    [ "$want" = "$got" ] || die "sha256 mismatch for $gui_archive (expected $want, got $got)"
    mkdir "$tmp/gui"
    tar -xzf "$tmp/$gui_archive" -C "$tmp/gui"
    gui="$tmp/gui/stackr-gui"
    [ -f "$gui" ] || die "'stackr-gui' not found inside $gui_archive"
    cp "$gui" "$INSTALL_DIR/.stackr-gui.tmp.$$"
    chmod 755 "$INSTALL_DIR/.stackr-gui.tmp.$$"
    mv -f "$INSTALL_DIR/.stackr-gui.tmp.$$" "$INSTALL_DIR/stackr-gui"
    say "installed $INSTALL_DIR/stackr-gui"
  elif [ -n "${STACKR_INSTALL_BASE_URL:-}" ]; then
    say "warning: window archive missing at $base/$gui_archive; CLI-only install"
  else
    die "window download failed: $base/$gui_archive"
  fi
fi

case ":$PATH:" in
  *":$INSTALL_DIR:"* | *":$INSTALL_DIR/:"*) ;;
  *)
    say "$INSTALL_DIR is not on your PATH. Add it, e.g.:"
    say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.profile   # then open a new terminal"
    ;;
esac
