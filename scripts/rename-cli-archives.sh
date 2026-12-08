#!/usr/bin/env bash
# cargo-dist builds CLI archives as <pkg>-<rust-triple>.tar.gz (musl / apple-darwin).
# Publish them as stackr-<arch>-linux|darwin.tar.gz with a matching inner dir.
# Run from the release host job before scripts/sign-release.sh.
# Pair with scripts/rewrite-cli-release-notes.sh so the GitHub Release body matches.
#
#   scripts/rename-cli-archives.sh <artifacts-dir>
set -euo pipefail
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

# Only the CLI archives. Package archives keep their own names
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
