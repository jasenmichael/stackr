#!/usr/bin/env bash
# cargo-dist builds CLI archives as <pkg>-<rust-triple>.tar.gz (musl / apple-darwin).
# Publish them as stackr-<arch>-linux|darwin.tar.gz with a matching inner dir.
# Only short names are published. Do not leave rust-triple or stackr-cli-* CLI
# archives in the artifact dir — install.sh, npm, and `stackr update stackr`
# all request the short names. Fails unless every name in expect_cli
# (scripts/cli-archive-names.sh) exists afterwards. Run before scripts/sign-release.sh.
# Pair with scripts/rewrite-cli-release-notes.sh so the GitHub Release body matches.
#
#   scripts/rename-cli-archives.sh <artifacts-dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/cli-archive-names.sh
. "$here/cli-archive-names.sh"
dir=${1:?artifacts dir}
cd "$dir"

repack() {
  local old=$1 short=$2
  [ -f "$old" ] || return 0
  local stage work bin
  stage=$(mktemp -d)
  work=$(mktemp -d)
  tar -xzf "$old" -C "$stage"
  bin=$(find "$stage" -type f -name stackr | head -n1)
  if [ -z "$bin" ]; then
    echo "rename-cli-archives: no stackr binary in $old" >&2
    rm -rf "$stage" "$work"
    exit 1
  fi
  mkdir -p "$work/stackr-$short"
  cp "$bin" "$work/stackr-$short/stackr"
  chmod 755 "$work/stackr-$short/stackr"
  tar -czf "stackr-$short.tar.gz" -C "$work" "stackr-$short"
  sha256sum "stackr-$short.tar.gz" >"stackr-$short.tar.gz.sha256"
  rm -f "$old" "${old}.sha256"
  rm -rf "$stage" "$work"
  echo "rename-cli-archives: $old -> stackr-$short.tar.gz"
}

# Only the CLI archives. Package archives keep cargo-dist names
# (stackr-gui-*-unknown-linux-gnu, stackr-mcp-*-apple-darwin, …).
for arch in x86_64 aarch64; do
  for candidate in \
    "stackr-${arch}-unknown-linux-musl.tar.gz" \
    "stackr-cli-${arch}-unknown-linux-musl.tar.gz"
  do
    if [ -f "$candidate" ]; then
      repack "$candidate" "${arch}-linux"
      break
    fi
  done
  for candidate in \
    "stackr-${arch}-apple-darwin.tar.gz" \
    "stackr-cli-${arch}-apple-darwin.tar.gz"
  do
    if [ -f "$candidate" ]; then
      repack "$candidate" "${arch}-darwin"
      break
    fi
  done
done

# Refuse to ship if a rust-triple / stackr-cli CLI archive is still present.
# Anchor to CLI names only: stackr-<arch>-<triple> with a literal arch, or
# stackr-cli-*. A bare stackr-*-<triple> glob also matches package archives
# (stackr-mcp-x86_64-apple-darwin.tar.gz), which keep cargo-dist names by design.
leftover=0
for match in \
  stackr-{x86_64,aarch64}-unknown-linux-musl.tar.gz \
  stackr-{x86_64,aarch64}-apple-darwin.tar.gz \
  stackr-cli-*.tar.gz
do
  [ -e "$match" ] || continue
  echo "rename-cli-archives: refusing leftover CLI archive $match (want stackr-<arch>-linux|darwin.tar.gz only)" >&2
  leftover=1
done
if [ "$leftover" -ne 0 ]; then
  exit 1
fi

# Refuse to ship an incomplete CLI set: every consumer-requested name must exist,
# including its .sha256 sidecar (install.sh falls back to that file without minisign).
missing=0
for name in "${expect_cli[@]}"; do
  if [ ! -f "$name" ]; then
    echo "rename-cli-archives: missing CLI archive $name (need all ${#expect_cli[@]}: ${expect_cli[*]})" >&2
    missing=1
    continue
  fi
  if [ ! -f "$name.sha256" ]; then
    echo "rename-cli-archives: missing CLI checksum $name.sha256 (install.sh needs the sidecar without minisign)" >&2
    missing=1
  fi
done
if [ "$missing" -ne 0 ]; then
  exit 1
fi
