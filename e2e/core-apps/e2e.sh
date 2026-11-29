#!/usr/bin/env bash
# Real core-apps E2E. Runs inside the container as user `dev` (see Dockerfile).
# Every phase is checked; the script prints a summary and exits non-zero if any
# required phase failed. `check` is informational (GitHub's unauthenticated rate limit).
set -uo pipefail

results=()
failed=0
phase() { # phase <name> <required:1|0> <cmd...>
  local name=$1 req=$2; shift 2
  echo
  echo "=================== $name ==================="
  if "$@"; then
    results+=("ok      $name")
  else
    local rc=$?
    if [ "$req" = 1 ]; then failed=1; results+=("FAILED  $name (exit $rc)"); else results+=("warn    $name (exit $rc)"); fi
  fi
}

# A new terminal is an interactive login shell, and that's what stackr's PATH refresh
# reads (`bash -lic`). It has to be interactive: installers like fnm append to
# ~/.bashrc, and Debian/Ubuntu's .bashrc returns early in non-interactive shells.
login() { bash -lic "$*" </dev/null 2>/dev/null; }

phase "version"                 1 stackr --version
phase "core apps validate"      1 stackr app validate
phase "enable (user-level apps)" 1 stackr enable node bun rust ripgrep claude-code devbox
phase "install --yes"           1 stackr install --yes
phase "list"                    1 stackr list
phase "doctor clean"            1 bash -c 'out=$(stackr doctor 2>&1); echo "$out"; echo "$out" | grep -q "no issues found"'
phase "tools on fresh-shell PATH" 1 login 'rg --version && cargo --version && node --version && npm --version && claude --version && bun --version && devbox version'
phase "installed versions probed" 1 bash -c 'stackr list --installed --json | grep -c "\"installed\": true" | grep -qx 6'
phase "check (network)"         0 stackr check --refresh
phase "nix via devbox (sudo)"   1 stackr install nix --yes
phase "nix on fresh-shell PATH" 1 login 'nix --version'
phase "doctor after nix"        1 bash -c 'out=$(stackr doctor 2>&1); echo "$out"; echo "$out" | grep -q "no issues found"'
phase "uninstall leaves (--purge)" 1 stackr uninstall claude-code ripgrep bun nix --purge --yes
phase "uninstall roots (--purge)"  1 stackr uninstall devbox rust node --purge --yes
phase "nothing installed"       1 bash -c '[ "$(stackr list --installed --json)" = "[]" ]'
phase "tools gone from PATH"    1 login '! command -v rg && ! command -v cargo && ! command -v node && ! command -v bun && ! command -v devbox && ! command -v claude && ! command -v nix'
phase "doctor clean at end"     1 bash -c 'out=$(stackr doctor 2>&1); echo "$out"; echo "$out" | grep -q "no issues found"'

echo
echo "=================== summary ==================="
printf '%s\n' "${results[@]}"
exit $failed
