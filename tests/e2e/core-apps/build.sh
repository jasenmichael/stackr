#!/usr/bin/env bash
# Runs in the `build` service. Builds stackr from the (read-only) repo and lays it out
# like a GitHub release, so the container installs it with scripts/install.sh:
#   /out/download/local/stackr-<target>.tar.gz{,.sha256}
set -euo pipefail
t="$(uname -m)-unknown-linux-musl"
cd /src
cargo build --release --locked --manifest-path src/Cargo.toml -p stackr-cli --target "$t"
out=/out/download/local
stage=$(mktemp -d)
mkdir -p "$out" "$stage/stackr-$t"
cp "$CARGO_TARGET_DIR/$t/release/stackr" "$stage/stackr-$t/"
tar -czf "$out/stackr-$t.tar.gz" -C "$stage" "stackr-$t"
(cd "$out" && sha256sum "stackr-$t.tar.gz" >"stackr-$t.tar.gz.sha256")
chown -R "$OWNER" /out
