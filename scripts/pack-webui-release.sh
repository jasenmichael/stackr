#!/usr/bin/env bash
# Build stackr-webui for a release archive: prefer Bun --compile of the Nitro
# server; otherwise a launcher script plus stackr-webui.d (Nitro output).
# Usage: scripts/pack-webui-release.sh <triple> <out-dir>
set -euo pipefail

triple="${1:?triple (e.g. x86_64-unknown-linux-gnu)}"
out_dir="${2:?output directory}"
root="$(cd "$(dirname "$0")/.." && pwd)"
webui="$root/src/stackr-webui"
nitro_out="$root/build/stackr-webui"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

mkdir -p "$out_dir"
cd "$webui"

if ! command -v bun >/dev/null 2>&1; then
  curl -fsSL https://bun.sh/install | bash
  export BUN_INSTALL="${BUN_INSTALL:-$HOME/.bun}"
  export PATH="$BUN_INSTALL/bin:$PATH"
fi

bun install
bun run build

server_entry="$nitro_out/server/index.mjs"
if [ ! -f "$server_entry" ]; then
  echo "expected Nitro server at $server_entry" >&2
  ls -la "$nitro_out" >&2 || true
  exit 1
fi

# Always ship a thin launcher so HOST/PORT defaults apply even when bun --compile
# succeeds (compiled Nitro otherwise binds [::] and prints a useless URL).
# Release CI sets STACKR_WEBUI_REQUIRE_COMPILE=1 so a silent fallback cannot ship.
compiled=0
echo "bun $(bun --version) — compiling Nitro server entry" >&2
if bun build --compile "$server_entry" --outfile "$stage/stackr-webui.bin" 2>"$stage/compile.err"; then
  compiled=1
  echo "bun --compile succeeded" >&2
  cat >"$stage/stackr-webui" <<'EOF'
#!/bin/sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")" && pwd)"
export HOST="${HOST:-${NITRO_HOST:-127.0.0.1}}"
export NITRO_HOST="$HOST"
# Same default as src/stackr-webui (dev + prod). Not 3000; not pi-pocket 8787.
export PORT="${PORT:-${NITRO_PORT:-7437}}"
export NITRO_PORT="$PORT"
echo "stackr-webui at http://${HOST}:${PORT}" >&2
exec "$ROOT/stackr-webui.bin" "$@"
EOF
  chmod 755 "$stage/stackr-webui" "$stage/stackr-webui.bin"
else
  echo "bun --compile failed:" >&2
  cat "$stage/compile.err" >&2 || true
  if [ "${STACKR_WEBUI_REQUIRE_COMPILE:-}" = "1" ]; then
    echo "STACKR_WEBUI_REQUIRE_COMPILE=1 — refusing Nitro fallback" >&2
    exit 1
  fi
  echo "shipping launcher + Nitro output (set STACKR_WEBUI_REQUIRE_COMPILE=1 to fail instead)" >&2
  rm -f "$stage/stackr-webui.bin"
  mkdir -p "$stage/stackr-webui.d"
  cp -a "$nitro_out/." "$stage/stackr-webui.d/"
  cat >"$stage/stackr-webui" <<'EOF'
#!/bin/sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")" && pwd)"
DATA="$ROOT/stackr-webui.d/server/index.mjs"
export HOST="${HOST:-${NITRO_HOST:-127.0.0.1}}"
export NITRO_HOST="$HOST"
# Same default as src/stackr-webui (dev + prod). Not 3000; not pi-pocket 8787.
export PORT="${PORT:-${NITRO_PORT:-7437}}"
export NITRO_PORT="$PORT"
echo "stackr-webui at http://${HOST}:${PORT}" >&2
if [ ! -f "$DATA" ]; then
  echo "stackr-webui: missing $DATA" >&2
  exit 1
fi
if command -v bun >/dev/null 2>&1; then
  exec bun "$DATA"
fi
if command -v node >/dev/null 2>&1; then
  exec node "$DATA"
fi
echo "stackr-webui needs bun or node to run this release package" >&2
exit 1
EOF
  chmod 755 "$stage/stackr-webui"
fi

name="stackr-webui-${triple}.tar.gz"
if [ -d "$stage/stackr-webui.d" ]; then
  tar -C "$stage" -czf "$out_dir/$name" stackr-webui stackr-webui.d
elif [ -f "$stage/stackr-webui.bin" ]; then
  tar -C "$stage" -czf "$out_dir/$name" stackr-webui stackr-webui.bin
else
  tar -C "$stage" -czf "$out_dir/$name" stackr-webui
fi
(
  cd "$out_dir"
  sha256sum "$name" >"$name.sha256"
)
echo "packed $out_dir/$name (compiled=$compiled)"
