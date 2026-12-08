#!/usr/bin/env bash
# Fixture test for scripts/rewrite-cli-release-notes.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT

cat >"$tmp" <<'EOF'
| [stackr-x86_64-unknown-linux-musl.tar.gz](https://example/stackr-x86_64-unknown-linux-musl.tar.gz) | x64 MUSL Linux | [checksum](https://example/stackr-x86_64-unknown-linux-musl.tar.gz.sha256) |
| [stackr-aarch64-apple-darwin.tar.gz](https://example/stackr-aarch64-apple-darwin.tar.gz) | Apple Silicon macOS | [checksum](https://example/stackr-aarch64-apple-darwin.tar.gz.sha256) |
| [stackr-cli-x86_64-unknown-linux-musl.tar.gz](https://example/stackr-cli-x86_64-unknown-linux-musl.tar.gz) | x64 MUSL Linux | |
EOF

"$root/scripts/rewrite-cli-release-notes.sh" "$tmp"

grep -q 'stackr-x86_64-linux.tar.gz' "$tmp"
grep -q 'stackr-aarch64-darwin.tar.gz' "$tmp"
grep -q 'x64 Linux' "$tmp"
grep -q 'Apple Silicon macOS' "$tmp"
! grep -q 'unknown-linux-musl' "$tmp"
! grep -q 'apple-darwin' "$tmp"
! grep -q 'stackr-cli-' "$tmp"
! grep -q 'MUSL' "$tmp"
echo "rewrite-cli-release-notes.test.sh: ok"
