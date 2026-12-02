#!/usr/bin/env bash
# Release-time signing (run by .github/workflows/release.yml, host job, before the
# GitHub Release is created). Writes <dir>/SHA256SUMS over the release files and signs
# it into <dir>/SHA256SUMS.minisig with the `sign_release` example (pure Rust, the
# `minisign` crate; no minisign package needed), then verifies the signature with
# src/stackr-core/minisign.pub so a secret/public key mismatch fails the release.
#
#   STACKR_SIGNING_KEY="$(cat stackr-signing.key)" [STACKR_SIGNING_PASSWORD=...] \
#     scripts/sign-release.sh <artifacts-dir> <tag>
#
# Never echoes the key or password. Needs cargo (host job installs via dtolnay/rust-toolchain).
set -euo pipefail
dir="$1"
tag="$2"
repo="$(pwd)"
pub="$repo/src/stackr-core/minisign.pub"
die() { printf 'sign-release: error: %s\n' "$*" >&2; exit 1; }

[ -n "${STACKR_SIGNING_KEY:-}" ] || die "the STACKR_SIGNING_KEY secret is not set (see docs/release.md)"
grep -q PLACEHOLDER "$pub" && die "src/stackr-core/minisign.pub is still the placeholder (see docs/release.md)"
command -v cargo >/dev/null || die "cargo is not installed"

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

# The key and password reach the example through the environment, never argv.
(cd "$repo" && cargo run -q --locked --manifest-path src/Cargo.toml -p stackr-core --example sign_release -- \
  "$out/SHA256SUMS" "$out/SHA256SUMS.minisig" "$tag") ||
  die "signing failed (see above)"
# Same verifier and rules as the clients (minisign-verify, no legacy signatures,
# trusted comment = "stackr-release <tag>"), and the committed public key: a
# STACKR_SIGNING_KEY that doesn't match minisign.pub fails here.
(cd "$repo" && cargo run -q --locked --manifest-path src/Cargo.toml -p stackr-core --example verify_release -- \
  "$pub" "$out/SHA256SUMS" "$out/SHA256SUMS.minisig" "$tag") ||
  die "the signature doesn't verify with src/stackr-core/minisign.pub (see above): does STACKR_SIGNING_KEY match it?"
printf 'signed SHA256SUMS for %s\n' "$tag"
