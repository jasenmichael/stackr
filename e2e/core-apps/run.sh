#!/usr/bin/env bash
# Usage: e2e/core-apps/run.sh [base-image]   (run from the repo root)
# Quick app set by default; E2E_FULL=1 installs the full set (release check).
# Run 1 installs into named volumes for /nix and /home/dev; run 2 is a fresh container
# with the same volumes (persistence check), then uninstalls everything.
set -euo pipefail
base="${1:-debian:bookworm}"
tag="stackr-e2e-$(echo "$base" | tr ':/' '--')"
docker build -f e2e/core-apps/Dockerfile --build-arg BASE="$base" -t "$tag" .
vols=("$tag-nix" "$tag-home")
docker volume rm -f "${vols[@]}" >/dev/null
trap 'docker volume rm -f "${vols[@]}" >/dev/null' EXIT
mounts=(-v "$tag-nix:/nix" -v "$tag-home:/home/dev")
# GITHUB_TOKEN is optional (rate limits for `check`); passed through, never baked in.
env=(-e E2E_FULL="${E2E_FULL:-0}"); [ -n "${GITHUB_TOKEN:-}" ] && env+=(-e GITHUB_TOKEN)
rc=0
docker run --rm "${env[@]}" "${mounts[@]}" "$tag" bash /opt/e2e.sh install || rc=$?
docker run --rm "${env[@]}" "${mounts[@]}" "$tag" bash /opt/e2e.sh persist || rc=$?
exit $rc
