#!/usr/bin/env bash
# Release-time signing (run by .github/workflows/release.yml, host job, before the
# GitHub Release is created). Writes <dir>/SHA256SUMS over the release files and signs
# it with minisign into <dir>/SHA256SUMS.minisig, then verifies the signature with
# src/crates/stackr-core/minisign.pub so a secret/public key mismatch fails the release.
#
#   STACKR_SIGNING_KEY="$(cat stackr-signing.key)" [STACKR_SIGNING_PASSWORD=...] \
#     scripts/sign-release.sh <artifacts-dir> <tag>
#
# Never echoes the key or password. Needs `minisign` on PATH.
set -euo pipefail
dir="$1"
tag="$2"
repo="$(pwd)"
pub="$repo/src/crates/stackr-core/minisign.pub"
die() { printf 'sign-release: error: %s\n' "$*" >&2; exit 1; }

[ -n "${STACKR_SIGNING_KEY:-}" ] || die "the STACKR_SIGNING_KEY secret is not set (see docs/release.md)"
grep -q PLACEHOLDER "$pub" && die "src/crates/stackr-core/minisign.pub is still the placeholder (see docs/release.md)"
command -v minisign >/dev/null || die "minisign is not installed"

key="$(mktemp "${RUNNER_TEMP:-/tmp}/minisign.XXXXXX")"
trap 'rm -f "$key"' EXIT
chmod 600 "$key"
printf '%s\n' "$STACKR_SIGNING_KEY" >"$key"

cd "$dir"
out="$(pwd)"
rm -f SHA256SUMS SHA256SUMS.minisig
# Every file we publish, except per-file .sha256 sidecars and dist manifests.
files=()
for f in *; do
  [ -f "$f" ] || continue
  case "$f" in
    *.sha256 | *.sha512 | *dist-manifest.json | sha256.sum) continue ;;
  esac
  files+=("$f")
done
[ "${#files[@]}" -gt 0 ] || die "no release files in $dir"
sha256sum -- "${files[@]}" >SHA256SUMS
printf 'SHA256SUMS:\n'
cat SHA256SUMS

# minisign reads the password from stdin when the key is encrypted.
printf '%s\n' "${STACKR_SIGNING_PASSWORD:-}" |
  minisign -S -s "$key" -m SHA256SUMS -x SHA256SUMS.minisig -t "stackr-release $tag" >/dev/null
minisign -V -p "$pub" -m SHA256SUMS -x SHA256SUMS.minisig -q ||
  die "the signature doesn't verify with src/crates/stackr-core/minisign.pub: STACKR_SIGNING_KEY doesn't match the embedded public key"
# Same verifier and rules as the clients (minisign-verify, no legacy signatures,
# trusted comment = "stackr-release <tag>"), so CI can't ship a signature they'd refuse.
(cd "$repo" && cargo run -q --locked -p stackr-core --example verify_release -- \
  "$pub" "$out/SHA256SUMS" "$out/SHA256SUMS.minisig" "$tag") ||
  die "stackr's own verifier rejects the signature (see above)"
printf 'signed SHA256SUMS for %s\n' "$tag"
