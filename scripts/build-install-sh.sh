#!/bin/sh
# Build the published install.sh: scripts/install.sh with the release minisign public
# key (src/crates/stackr-core/minisign.pub, the one place the key lives) stamped in.
# Run from the repo root by dist (extra-artifacts). Fails while the key is a placeholder,
# so no release can ship without a real signing key.
#
#   sh scripts/build-install-sh.sh [out]      # default out: ./install.sh
set -eu
pub=src/crates/stackr-core/minisign.pub
out="${1:-install.sh}"
die() { printf 'build-install-sh: error: %s\n' "$*" >&2; exit 1; }
[ -f "$pub" ] || die "$pub not found (run from the repo root)"
if grep -q PLACEHOLDER "$pub"; then
  die "$pub is still the placeholder. Generate the release key (docs/release.md) before releasing."
fi
# The key is the first line that isn't a comment.
key="$(grep -v '^untrusted comment:' "$pub" | grep -v '^[[:space:]]*$' | head -n1 | tr -d '[:space:]')"
case "$key" in
  RW*) ;;
  *) die "$pub doesn't look like a minisign public key" ;;
esac
case "$key" in
  *[!A-Za-z0-9+/=]*) die "$pub has unexpected characters in the key" ;;
esac
sed "s|@STACKR_MINISIGN_PUBKEY@|$key|" scripts/install.sh >"$out.tmp.$$"
grep -q "$key" "$out.tmp.$$" || die "key placeholder not found in scripts/install.sh"
mv -f "$out.tmp.$$" "$out"
