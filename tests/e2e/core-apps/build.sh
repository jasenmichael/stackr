#!/usr/bin/env bash
# Runs in the `build` service. Builds stackr from the (read-only) repo and lays it out
# like a GitHub release, so the container installs it with scripts/install.sh:
#   /out/download/local/stackr-cli-<arch>-linux.tar.gz{,.sha256}
set -euo pipefail
# Cargo still targets musl; the published archive name is the short form.
rust_t="$(uname -m)-unknown-linux-musl"
short="$(uname -m)-linux"
prefix=stackr-cli
cd /src
cargo build --release --locked --manifest-path src/Cargo.toml -p stackr-cli --target "$rust_t"
out=/out/download/local
stage=$(mktemp -d)
mkdir -p "$out" "$stage/$prefix-$short"
cp "$CARGO_TARGET_DIR/$rust_t/release/stackr" "$stage/$prefix-$short/"
tar -czf "$out/$prefix-$short.tar.gz" -C "$stage" "$prefix-$short"
(cd "$out" && sha256sum "$prefix-$short.tar.gz" >"$prefix-$short.tar.gz.sha256")
chown -R "$OWNER" /out
