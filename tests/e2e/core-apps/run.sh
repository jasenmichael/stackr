#!/usr/bin/env bash
# Core-apps E2E with docker compose (real installers, needs network).
#   tests/e2e/core-apps/run.sh [--fresh] [base-image]     default base: debian:bookworm
#
# 1. `build` service: compiles stackr into a local release ($RELEASE).
# 2. Build the image (base OS + `dev` user only), `up`, then inside the container:
#    install stackr with scripts/install.sh, install the app set (e2e.sh install).
# 3. `down`, rebuild, `up` a new container on the same host dirs: stackr and the apps
#    must still be there without reinstalling (e2e.sh persist).
#
# /home/dev and /nix are host dirs under tests/e2e/.data/<base>/ and are kept between runs, so
# a rerun only installs what's missing (Nix/mise stays warm). --fresh wipes them first.
# E2E_FULL=1 installs every sudo-free core app (still reuses .data unless --fresh).
# E2E_UNINSTALL=1 adds the purge phase after persist (optional; default off so cache survives).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
compose="$repo/docker/core-apps/compose.yml"
fresh=0
if [ "${1:-}" = --fresh ]; then fresh=1; shift; fi
export E2E_FULL="${E2E_FULL:-0}" E2E_UNINSTALL="${E2E_UNINSTALL:-0}"
export BASE="${1:-debian:bookworm}"
TAG=$(echo "$BASE" | tr ':/.' '---')
data_root="${E2E_DATA:-$(dirname "$here")/.data}"
export TAG DATA="$data_root/$TAG" RELEASE="$data_root/release"
E2E_UID=$(id -u) E2E_GID=$(id -g)
export E2E_UID E2E_GID

dc() { docker compose -f "$compose" -p "stackr-e2e-$TAG" "$@"; }
trap 'dc down >/dev/null 2>&1 || true' EXIT

if [ "$fresh" = 1 ] && [ -d "$DATA" ]; then
  chmod -R u+w "$DATA" && rm -rf "$DATA"
fi
# Created here (not by Docker) so they're owned by the host user, i.e. by `dev`.
mkdir -p "$DATA/home" "$DATA/nix" "$RELEASE"

echo "==> build local stackr release"
dc --profile build run --rm build

rc=0
echo "==> image + install phase"
# Quiet image rebuilds; install/persist logs stay loud on purpose.
dc build -q stackr
dc up -d --quiet-pull stackr
dc exec -T stackr bash /opt/e2e.sh install || rc=$?
dc down >/dev/null

echo "==> persist phase (new container, same mounts)"
dc build -q stackr
dc up -d --quiet-pull stackr
dc exec -T stackr bash /opt/e2e.sh persist || rc=$?

echo
if [ "$rc" -eq 0 ]; then
  echo "E2E RESULT: PASS (base=$BASE full=${E2E_FULL:-0})"
else
  echo "E2E RESULT: FAIL (exit $rc, base=$BASE full=${E2E_FULL:-0})"
fi
exit $rc
