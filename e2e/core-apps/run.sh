#!/usr/bin/env bash
# Usage: e2e/core-apps/run.sh [base-image]   (run from the repo root)
set -euo pipefail
base="${1:-debian:bookworm}"
tag="stackr-e2e-$(echo "$base" | tr ':/' '--')"
docker build -f e2e/core-apps/Dockerfile --build-arg BASE="$base" -t "$tag" .
docker run --rm "$tag"
