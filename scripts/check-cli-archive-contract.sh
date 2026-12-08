#!/usr/bin/env bash
# Lock the published CLI asset names: stackr-<arch>-linux|darwin.tar.gz.
# Consumers (install.sh, npm, Rust self-update) and the rename step must agree.
# Package archives (gui/mcp/…) still use cargo-dist triples; this check is CLI-only.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
fail=0

expect_cli=(
  stackr-x86_64-linux.tar.gz
  stackr-aarch64-linux.tar.gz
  stackr-x86_64-darwin.tar.gz
  stackr-aarch64-darwin.tar.gz
)

say() { printf 'check-cli-archive-contract: %s\n' "$*"; }
bad() { printf 'check-cli-archive-contract: FAIL: %s\n' "$*" >&2; fail=1; }

# install.sh: target="$arch-$os" and archive="stackr-$target.tar.gz" with os=linux|darwin.
if ! grep -q 'archive="stackr-\$target\.tar\.gz"' "$root/scripts/install.sh"; then
  bad "scripts/install.sh must set archive=stackr-\$target.tar.gz"
fi
if ! grep -q 'target="\$arch-\$os"' "$root/scripts/install.sh"; then
  bad "scripts/install.sh must set target=\$arch-\$os"
fi
if grep -E 'unknown-linux-musl|stackr-cli-.*tar\.gz' "$root/scripts/install.sh" >/dev/null; then
  bad "scripts/install.sh must not reference musl or stackr-cli CLI archives"
fi

# npm: short names via archiveNameFor / targetTripleFor.
if ! grep -q 'stackr-\${targetTripleFor(platform, nodeArch)}.tar.gz' "$root/src/npm/install.js"; then
  bad "src/npm/install.js must build stackr-\${targetTripleFor(...)}.tar.gz"
fi
if grep -E 'unknown-linux-musl|stackr-cli-' "$root/src/npm/install.js" >/dev/null; then
  bad "src/npm/install.js must not reference musl or stackr-cli CLI archives"
fi

# Rust platform + self-update: short cli_archive_name only.
if ! grep -q 'fn cli_archive_name' "$root/src/stackr-core/src/platform.rs"; then
  bad "platform.rs must expose cli_archive_name()"
fi
if ! grep -q 'platform.cli_archive_name()' "$root/src/stackr-core/src/selfupdate.rs"; then
  bad "selfupdate.rs CLI download must use platform.cli_archive_name()"
fi
if grep -E 'unknown-linux-musl|stackr-cli-.*unknown' "$root/src/stackr-core/src/selfupdate.rs" >/dev/null; then
  bad "selfupdate.rs must not request musl / stackr-cli CLI archives"
fi
if grep -E 'unknown-linux-musl' "$root/src/stackr-core/src/platform.rs" >/dev/null; then
  bad "platform.rs must not encode musl asset names"
fi

# Canonical expected list must appear in the npm + rust contract unit tests.
for name in "${expect_cli[@]}"; do
  if ! grep -Fq "$name" "$root/src/npm/install.test.js"; then
    bad "src/npm/install.test.js missing expected asset $name"
  fi
  if ! grep -Fq "$name" "$root/src/stackr-core/src/platform.rs"; then
    bad "platform.rs tests missing expected asset $name"
  fi
done

say "ok (${#expect_cli[@]} CLI assets)"
exit "$fail"
