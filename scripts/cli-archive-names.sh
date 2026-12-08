# shellcheck shell=bash
# Sourced, not run. The four published CLI archive names: stackr-<arch>-linux|darwin.tar.gz.
# Single source of truth for scripts/rename-cli-archives.sh (must produce all of them)
# and scripts/check-cli-archive-contract.sh (consumers must request exactly these).
expect_cli=(
  stackr-x86_64-linux.tar.gz
  stackr-aarch64-linux.tar.gz
  stackr-x86_64-darwin.tar.gz
  stackr-aarch64-darwin.tar.gz
)
