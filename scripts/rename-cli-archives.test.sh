#!/usr/bin/env bash
# Fixture test: rename publishes short CLI names only (no musl / apple-darwin / stackr-cli-),
# leaves package archives alone, and refuses to finish unless all four CLI archives exist.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
script="$root/scripts/rename-cli-archives.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fail() {
  printf 'rename-cli-archives.test.sh: FAIL: %s\n' "$*" >&2
  exit 1
}

# make_fake <dir> <name>: <dir>/<name>.tar.gz holding <name>/stackr, plus .sha256.
make_fake() {
  local dir=$1 name=$2 stage
  stage=$(mktemp -d)
  mkdir -p "$stage/$name"
  printf 'fake-stackr-bin\n' >"$stage/$name/stackr"
  chmod 755 "$stage/$name/stackr"
  tar -czf "$dir/$name.tar.gz" -C "$stage" "$name"
  (cd "$dir" && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
  rm -rf "$stage"
}

# make_pkg <dir> <archive>: a package archive that must survive untouched.
make_pkg() {
  local dir=$1 archive=$2 stage
  stage=$(mktemp -d)
  printf 'pkg\n' >"$stage/pkg-bin"
  tar -czf "$dir/$archive" -C "$stage" pkg-bin
  (cd "$dir" && sha256sum "$archive" >"$archive.sha256")
  rm -rf "$stage"
}

# --- Case 1: full CLI set (mixed stackr- / stackr-cli- triples) plus package archives.
# Package names include musl and apple-darwin triples, which share a suffix with
# the CLI's cargo-dist names and must not trip the leftover check.
c1="$tmp/full"
mkdir -p "$c1"
make_fake "$c1" "stackr-cli-x86_64-unknown-linux-musl"
make_fake "$c1" "stackr-aarch64-unknown-linux-musl"
make_fake "$c1" "stackr-x86_64-apple-darwin"
make_fake "$c1" "stackr-cli-aarch64-apple-darwin"
pkgs=(
  stackr-gui-x86_64-unknown-linux-gnu.tar.gz
  stackr-mcp-x86_64-apple-darwin.tar.gz
  stackr-mcp-x86_64-unknown-linux-musl.tar.gz
)
for p in "${pkgs[@]}"; do make_pkg "$c1" "$p"; done
before=$(cd "$c1" && sha256sum "${pkgs[@]}")

out=$("$script" "$c1" 2>&1) || fail "full set + package archives: expected exit 0, got $?:
$out"

for short in x86_64-linux aarch64-linux x86_64-darwin aarch64-darwin; do
  [ -f "$c1/stackr-$short.tar.gz" ] || fail "missing stackr-$short.tar.gz"
  [ -f "$c1/stackr-$short.tar.gz.sha256" ] || fail "missing stackr-$short.tar.gz.sha256"
done
after=$(cd "$c1" && sha256sum "${pkgs[@]}") || fail "package archive removed"
[ "$before" = "$after" ] || fail "package archives changed"

# Short names only for the CLI — no rust-triple / stackr-cli leftovers.
for f in stackr-{x86_64,aarch64}-unknown-linux-musl.tar.gz \
  stackr-{x86_64,aarch64}-apple-darwin.tar.gz; do
  [ ! -e "$c1/$f" ] || fail "leftover $f"
done
! ls "$c1"/stackr-cli-* >/dev/null 2>&1 || fail "leftover stackr-cli-* archive"

stage=$(mktemp -d)
tar -xzf "$c1/stackr-x86_64-linux.tar.gz" -C "$stage"
[ -f "$stage/stackr-x86_64-linux/stackr" ] || fail "bad inner dir in stackr-x86_64-linux.tar.gz"
rm -rf "$stage"

# --- Case 2: one CLI archive missing (no aarch64 darwin) must fail and name it.
c2="$tmp/missing"
mkdir -p "$c2"
make_fake "$c2" "stackr-x86_64-unknown-linux-musl"
make_fake "$c2" "stackr-aarch64-unknown-linux-musl"
make_fake "$c2" "stackr-x86_64-apple-darwin"
make_pkg "$c2" stackr-mcp-aarch64-apple-darwin.tar.gz
set +e
out=$("$script" "$c2" 2>&1)
rc=$?
set -e
[ "$rc" -ne 0 ] || fail "missing aarch64-darwin: expected non-zero exit, got 0"
grep -q 'missing CLI archive stackr-aarch64-darwin.tar.gz' <<<"$out" ||
  fail "missing aarch64-darwin: message does not name the archive:
$out"

# --- Case 3: a stray stackr-cli- triple next to an already-renamed archive is refused.
c3="$tmp/leftover"
mkdir -p "$c3"
for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin aarch64-apple-darwin; do
  make_fake "$c3" "stackr-$t"
done
make_fake "$c3" "stackr-cli-x86_64-unknown-linux-musl"
set +e
out=$("$script" "$c3" 2>&1)
rc=$?
set -e
[ "$rc" -ne 0 ] || fail "leftover stackr-cli archive: expected non-zero exit, got 0"
grep -q 'refusing leftover CLI archive stackr-cli-x86_64-unknown-linux-musl.tar.gz' <<<"$out" ||
  fail "leftover stackr-cli archive: unexpected message:
$out"

# --- Case 4: short archives present but a .sha256 sidecar missing must fail.
c4="$tmp/missing-sha"
mkdir -p "$c4"
for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin aarch64-apple-darwin; do
  make_fake "$c4" "stackr-$t"
done
"$script" "$c4" >/dev/null
rm -f "$c4/stackr-x86_64-linux.tar.gz.sha256"
set +e
out=$("$script" "$c4" 2>&1)
rc=$?
set -e
[ "$rc" -ne 0 ] || fail "missing .sha256 sidecar: expected non-zero exit, got 0"
grep -q 'missing CLI checksum stackr-x86_64-linux.tar.gz.sha256' <<<"$out" ||
  fail "missing .sha256 sidecar: message does not name the checksum:
$out"

echo "rename-cli-archives.test.sh: ok"
