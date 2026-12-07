#!/usr/bin/env bash
# Rewrite cargo-dist GitHub release notes after scripts/rename-cli-archives.sh.
# Dist still announces stackr-<arch>-unknown-linux-musl / *-apple-darwin; published
# CLI assets are stackr-<arch>-linux|darwin.tar.gz.
#
#   scripts/rewrite-cli-release-notes.sh <notes-file>
set -euo pipefail
notes=${1:?notes file}
[ -f "$notes" ] || {
  echo "rewrite-cli-release-notes: missing $notes" >&2
  exit 1
}

tmp=$(mktemp)
# Order: longer triples first so partial replaces do not leave junk.
sed \
  -e 's/stackr-cli-\([a-z0-9_]*\)-unknown-linux-musl/stackr-\1-linux/g' \
  -e 's/stackr-\([a-z0-9_]*\)-unknown-linux-musl/stackr-\1-linux/g' \
  -e 's/stackr-cli-\([a-z0-9_]*\)-apple-darwin/stackr-\1-darwin/g' \
  -e 's/stackr-\([a-z0-9_]*\)-apple-darwin/stackr-\1-darwin/g' \
  -e 's/ARM64 MUSL Linux/ARM64 Linux/g' \
  -e 's/x64 MUSL Linux/x64 Linux/g' \
  "$notes" >"$tmp"
mv "$tmp" "$notes"
echo "rewrite-cli-release-notes: rewrote CLI archive names in $notes"
