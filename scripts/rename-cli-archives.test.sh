#!/usr/bin/env bash
# Fixture test: rename publishes short CLI names only (no musl / apple-darwin / stackr-cli-).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

make_fake() {
  local name=$1
  local stage
  stage=$(mktemp -d)
  mkdir -p "$stage/$name"
  printf 'fake-stackr-bin\n' >"$stage/$name/stackr"
  chmod 755 "$stage/$name/stackr"
  tar -czf "$tmp/$name.tar.gz" -C "$stage" "$name"
  sha256sum "$tmp/$name.tar.gz" >"$tmp/$name.tar.gz.sha256"
  rm -rf "$stage"
}

make_fake "stackr-cli-x86_64-unknown-linux-musl"
make_fake "stackr-aarch64-apple-darwin"
# Package archive must be left alone (still uses cargo-dist triple).
printf 'gui\n' >"$tmp/stackr-gui-bin"
tar -czf "$tmp/stackr-gui-x86_64-unknown-linux-gnu.tar.gz" -C "$tmp" stackr-gui-bin
rm -f "$tmp/stackr-gui-bin"

"$root/scripts/rename-cli-archives.sh" "$tmp"

[ -f "$tmp/stackr-x86_64-linux.tar.gz" ]
[ -f "$tmp/stackr-aarch64-darwin.tar.gz" ]
[ -f "$tmp/stackr-gui-x86_64-unknown-linux-gnu.tar.gz" ]

# Short names only for the CLI — no rust-triple leftovers.
! ls "$tmp"/stackr-*-unknown-linux-musl.tar.gz >/dev/null 2>&1
! ls "$tmp"/stackr-cli-*.tar.gz >/dev/null 2>&1
! ls "$tmp"/stackr-*-apple-darwin.tar.gz >/dev/null 2>&1
! ls "$tmp"/stackr-cli-*-apple-darwin.tar.gz >/dev/null 2>&1

stage=$(mktemp -d)
tar -xzf "$tmp/stackr-x86_64-linux.tar.gz" -C "$stage"
[ -f "$stage/stackr-x86_64-linux/stackr" ]
rm -rf "$stage"

echo "rename-cli-archives.test.sh: ok"
