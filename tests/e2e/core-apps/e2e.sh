#!/usr/bin/env bash
# Real core-apps E2E. Runs inside the compose `stackr` container as `dev` (see run.sh).
#   e2e.sh install   install stackr (scripts/install.sh) and the app set; skips what's there
#   e2e.sh persist   new container, same /home/dev + /nix: all still there?
#                    E2E_UNINSTALL=1: then uninstall everything (optional; default off)
# Required phases abort the rest on failure (no cascade of false FAILED lines).
set -uo pipefail
mode="${1:-install}"
# Nix / npm / cargo bins live outside ~/.local/bin; login shells get them via env.sh.
export PATH="$HOME/.local/bin:$HOME/.nix-profile/bin:$HOME/.npm-global/bin:$HOME/.cargo/bin:$PATH"

results=()
failed=0
abort=0

dump_last_install_log() {
  local log
  log=$(ls -1t "$HOME/.stackr/logs/"*-install.log 2>/dev/null | head -1 || true)
  [ -n "$log" ] || return 0
  echo
  echo "----- last install log (tail): $log -----"
  tail -n 40 "$log" || true
  echo "----- end log -----"
}

phase() { # phase <name> <required:1|0> <cmd...>
  local name=$1 req=$2; shift 2
  if [ "$abort" = 1 ]; then
    results+=("skipped $name (after earlier failure)")
    return 0
  fi
  echo
  echo "=================== $name ==================="
  local t0=$SECONDS
  if "$@"; then
    results+=("ok      $name ($((SECONDS - t0))s)")
  else
    local rc=$?
    if [ "$req" = 1 ]; then
      failed=1
      abort=1
      results+=("FAILED  $name (exit $rc)")
      case "$name" in
        *install*) dump_last_install_log ;;
      esac
      echo
      echo "aborting remaining phases after required failure"
    else
      results+=("warn    $name (exit $rc)")
    fi
  fi
}

# A new terminal is an interactive login shell, and that's what stackr's PATH refresh
# reads (`bash -lic`). Debian/Ubuntu's .bashrc returns early in non-interactive shells.
login() { bash -lic "$*" </dev/null 2>/dev/null; }

load_env_sh() {
  if [ -f "$HOME/.stackr/env.sh" ]; then
    set +u
    # shellcheck disable=SC1091
    . "$HOME/.stackr/env.sh" || true
    set -uo pipefail
  fi
  export PATH="$HOME/.local/bin:$HOME/.nix-profile/bin:$HOME/.npm-global/bin:$HOME/.cargo/bin:$PATH"
}

# Ids from `stackr list --json` / `--enabled --json` (no jq required).
json_ids() {
  grep -oE '"id"[[:space:]]*:[[:space:]]*"[^"]+"' | sed 's/.*"\([^"]*\)"$/\1/'
}

# Keep set for this run: nix + APPS. Reused .data from a full run leaves other apps enabled.
in_keep() {
  local id=$1 a
  [ "$id" = nix ] && return 0
  for a in "${APPS[@]}"; do [ "$id" = "$a" ] && return 0; done
  return 1
}

# Disable enabled apps outside this run's set so bare `install --yes` / doctor stay scoped.
scope_enabled_apps() {
  local id extras=()
  while read -r id; do
    [ -z "$id" ] && continue
    in_keep "$id" || extras+=("$id")
  done < <(stackr list --enabled --json | json_ids)
  if [ ${#extras[@]} -gt 0 ]; then
    echo "disabling out-of-scope enabled apps: ${extras[*]}"
    stackr disable "${extras[@]}"
  fi
  stackr enable "${APPS[@]}"
}

# Prior failed installs can leave tools on PATH without state.json ownership.
claim_unowned_apps() {
  load_env_sh
  local id claim=()
  for id in "${APPS[@]}"; do
    # Pretty JSON: walk objects; match this id then read the two booleans in that block.
    local block installed by
    block=$(
      stackr list --json | awk -v id="$id" '
        BEGIN { obj="" }
        /{/ { obj=$0; next }
        { obj=obj"\n"$0 }
        /}/ {
          if (obj ~ "\"id\": \""id"\"" || obj ~ "\"id\":\""id"\"") print obj
          obj=""
        }
      '
    )
    [ -n "$block" ] || continue
    installed=$(echo "$block" | grep -oE '"installed"[[:space:]]*:[[:space:]]*(true|false)' | head -1 | grep -oE 'true|false')
    by=$(echo "$block" | grep -oE '"installed_by_stackr"[[:space:]]*:[[:space:]]*(true|false)' | head -1 | grep -oE 'true|false')
    if [ "${installed:-false}" = true ] && [ "${by:-false}" = false ]; then
      claim+=("$id")
    fi
  done
  if [ ${#claim[@]} -eq 0 ]; then
    echo "nothing to adopt"
    return 0
  fi
  echo "adopting into state.json: ${claim[*]}"
  stackr adopt --yes "${claim[@]}"
}

# Doctor must only fail on issues for apps this run cares about (nix + APPS).
# Reused .data from a full run leaves many disabled-but-still-installed apps.
doctor_clean() {
  local out line id bad=0
  out=$(stackr doctor 2>&1)
  echo "$out"
  echo "$out" | grep -q "no issues found" && return 0
  while IFS= read -r line; do
    [ -z "$line" ] && continue
    id=${line#- }
    id=${id%%:*}
    in_keep "$id" || continue
    echo "in-scope doctor issue: $line"
    bad=1
  done < <(echo "$out" | grep -E '^- ' || true)
  [ "$bad" = 0 ]
}

# Quick set (default, a few minutes): one app per path that matters. jq = plain nix profile,
# node = nix + post_install + env.sh, claude-code = npm on Nix's node.
# E2E_FULL=1: the full sudo-free set (reuses host .data unless run.sh --fresh).
if [ "${E2E_FULL:-0}" = 1 ]; then
  NIX_APPS=(node jq yq ripgrep fd just gh age sops direnv go uv python bun deno mise herdr cloudflared rustup cursor)
  NPM_APPS=(claude-code codex gemini-cli opencode pnpm pi)
  OTHER_APPS=(cargo)   # rustup toolchain (script)
else
  NIX_APPS=(node jq)
  NPM_APPS=(claude-code)
  OTHER_APPS=()
fi
APPS=("${NIX_APPS[@]}" "${NPM_APPS[@]}" "${OTHER_APPS[@]}")
# How to call each app's tool in a fresh login shell.
declare -A RUN=(
  [node]="node --version && npm --version" [jq]="jq --version" [yq]="yq --version"
  [ripgrep]="rg --version" [fd]="fd --version" [just]="just --version"
  [gh]="gh --version" [age]="age --version" [sops]="sops --version" [direnv]="direnv version"
  [go]="go version"
  [uv]="uv --version" [python]="python3 --version && python --version" [bun]="bun --version"
  [deno]="deno --version" [mise]="mise --version" [herdr]="herdr --version"
  [cloudflared]="cloudflared --version" [rustup]="rustup --version"
  [cursor]="agent --version" [cargo]="cargo --version" [claude-code]="claude --version"
  [codex]="codex --version" [gemini-cli]="gemini --version" [opencode]="opencode --version"
  [pnpm]="pnpm --version" [pi]="pi --version"
)
TOOLS=$(for a in "${APPS[@]}"; do printf '%s && ' "${RUN[$a]}"; done)true
GONE='! command -v jq && ! command -v node && ! command -v claude && ! command -v nix'
# git is preinstalled in the image; the nix profile must not need it.
expected_count() { echo $(( ${#APPS[@]} + 1 )); }  # + nix

if [ "$mode" = install ]; then
  # Drop lock/timeout fixtures left by an aborted prior run (they are not core apps).
  rm -rf "$HOME/.stackr/apps/e2e-slow" "$HOME/.stackr/apps/e2e-hang"
  # An empty bind-mounted home has no dotfiles; give it the distro's defaults, like a new user.
  phase "seed home from /etc/skel"  1 bash -c 'cp -rn /etc/skel/. "$HOME"/'
  phase "install stackr (install.sh)" 1 env STACKR_INSTALL_BASE_URL=file:///release STACKR_VERSION=local sh /opt/install.sh
  phase "version"                  1 stackr --version
  # Reused .data keeps old app files; --replace-all applies tip core recipes (enabled/pin kept).
  phase "core sync --replace-all"  1 stackr core sync --yes --replace-all
  phase "core apps validate"       1 stackr app validate
  # /nix is a host dir owned by dev, so the single-user installer needs no sudo for it;
  # stackr still preflights sudo for the nix app (`sudo -n true`).
  phase "nix (sudo)"               1 stackr install nix --yes
  phase "nix on fresh-shell PATH"  1 login 'nix --version'
  phase "load env.sh into PATH"    0 load_env_sh
  phase "enable apps (scoped)"     1 scope_enabled_apps
  # Explicit ids — never rely on "all enabled" when .data is dirty.
  phase "install --yes (one run)"  1 stackr install --yes "${APPS[@]}"
  phase "adopt unowned PATH apps"  1 claim_unowned_apps
  # Claude Code's npm package can land a stub without its optional native binary.
  # Reinstall once if `claude --version` fails (common on a reused .data).
  if printf '%s\n' "${APPS[@]}" | grep -qx claude-code; then
    phase "claude native binary" 1 bash -c '
      if bash -lic "claude --version" </dev/null >/dev/null 2>&1; then exit 0; fi
      stackr uninstall claude-code --yes
      stackr install claude-code --yes
      bash -lic "claude --version" </dev/null
    '
  fi
  phase "list"                     1 stackr list
  phase "doctor clean"             1 doctor_clean
  phase "tools on fresh-shell PATH" 1 login "$TOOLS"
  phase "installed count"          1 bash -c "n=\$(stackr list --installed --json | grep -c '\"installed\": true'); echo \"\$n installed, want >= $(expected_count) (scoped $(( ${#APPS[@]} + 1 )))\"; [ \"\$n\" -ge $(expected_count) ]"
  phase "npm globals in \$HOME"    1 bash -c 'ls ~/.npm-global/lib/node_modules && [ -x ~/.npm-global/bin/claude ]'
  # claude's bin comes from its install script: it ran, and stackr named the package in
  # --allow-scripts (npm >= 11.?; older npm ignores the flag with a warning).
  phase "npm install passes --allow-scripts" 1 bash -c 'grep -rqE -- "--allow-scripts=@anthropic-ai/claude-code" ~/.stackr/logs/'
  phase "npm knows allow-scripts (info)" 0 login 'npm --version && npm config ls -l | grep -q "^allow-scripts "'
  phase "check (network)"          0 stackr check --refresh
  phase "update node (no-op ok)"   0 stackr update node --yes

  # Lock, step timeout and sudo preflight (cheap; always run).
  mkdir -p ~/.stackr/apps/e2e-slow ~/.stackr/apps/e2e-hang
  cat > ~/.stackr/apps/e2e-slow/e2e-slow.md <<'APP'
---
schema: 1
label: e2e slow
enabled: false
description: holds the lock for a while
exposes: [e2e-slow-never]
source: { type: script }
version: "true"
install: sleep 15
uninstall: "true"
---
APP
  cat > ~/.stackr/apps/e2e-hang/e2e-hang.md <<'APP'
---
schema: 1
label: e2e hang
enabled: false
description: exceeds its step timeout
exposes: [e2e-hang-never]
source: { type: script }
version: "true"
install: sleep 300
uninstall: "true"
timeout: 3s
---
APP
  lock_test() {
    stackr install e2e-slow --yes >/tmp/slow.log 2>&1 & local pid=$!
    sleep 3
    local out; out=$(stackr install e2e-hang --yes 2>&1); local rc=$?
    echo "$out"; wait $pid
    [ $rc -ne 0 ] && echo "$out" | grep -q "another stackr is running"
  }
  timeout_test() {
    local t0=$SECONDS out; out=$(stackr install e2e-hang --yes 2>&1); local rc=$?
    echo "$out"; echo "took $((SECONDS - t0))s"
    [ $rc -ne 0 ] && echo "$out" | grep -q "timed out after" && [ $((SECONDS - t0)) -lt 60 ]
  }
  phase "lock: second run refused" 1 lock_test
  phase "step timeout kills hang"  1 timeout_test
  phase "cleanup e2e apps"         1 bash -c 'stackr disable e2e-slow e2e-hang && rm -rf ~/.stackr/apps/e2e-slow ~/.stackr/apps/e2e-hang'
  phase "doctor clean at end"      1 doctor_clean
else
  phase "new container: stackr on PATH"    1 login 'stackr --version'
  phase "new container: apps installed"    1 bash -c "n=\$(stackr list --installed --json | grep -c '\"installed\": true'); echo \"\$n installed, want >= $(expected_count)\"; [ \"\$n\" -ge $(expected_count) ]"
  phase "new container: doctor clean"      1 doctor_clean
  phase "new container: tools on PATH"     1 login "$TOOLS"
  phase "install --yes is a no-op"         1 bash -c 'out=$(stackr install --yes 2>&1); echo "$out"; ! echo "$out" | grep -q "==> install"'
fi
if [ "$mode" = persist ] && [ "${E2E_UNINSTALL:-0}" = 1 ]; then
  phase "uninstall npm + others (--purge)"     1 stackr uninstall "${NPM_APPS[@]}" "${OTHER_APPS[@]}" --purge --yes
  phase "uninstall nix profile apps (--purge)" 1 stackr uninstall "${NIX_APPS[@]}" --purge --yes
  phase "uninstall nix"                        1 stackr uninstall nix --purge --yes
  phase "nothing installed"                    1 bash -c 'out=$(stackr list --installed --json); echo "$out"; [ "$out" = "[]" ] || ! echo "$out" | grep -q "\"installed_by_stackr\": true"'
  phase "tools gone from PATH"                 1 login "$GONE"
  phase "doctor clean at end"                  1 doctor_clean
fi

echo
echo "=================== summary ($mode) ==================="
printf '%s\n' "${results[@]}"
if [ "$failed" -eq 0 ]; then
  echo "PHASE RESULT: PASS ($mode)"
else
  echo "PHASE RESULT: FAIL ($mode)"
fi
exit $failed
