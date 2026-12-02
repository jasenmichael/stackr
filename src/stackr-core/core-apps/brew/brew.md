---
schema: 1
label: Homebrew
enabled: false
description: The missing package manager for macOS (and Linux)
category: runtime
tags: [brew, package-manager]
repo: https://github.com/Homebrew/brew
website: https://brew.sh
docs:
  - https://docs.brew.sh/Installation
  - https://docs.brew.sh/Installation#running-without-sudo
  - https://docs.brew.sh/FAQ#how-do-i-uninstall-homebrew
  - https://docs.brew.sh/Homebrew-on-Linux
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: brew }
source: { type: script }
version: brew --version
version_regex: (?m)^Homebrew\s+(\d+\.\d+\.\d+)
check: github:Homebrew/brew
# Official Homebrew/install script. Linux without root → --path under $HOME (bottle-compatible
# if path length ≤ /home/linuxbrew/.linuxbrew). Default system prefixes when writable / sudo.
install: |
  set -euo pipefail
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/install.sh" \
    https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh
  if [ "$STACKR_OS" = linux ]; then
    def=/home/linuxbrew/.linuxbrew
    if { [ -d "$def" ] && [ -w "$def" ]; } || sudo -n true 2>/dev/null; then
      NONINTERACTIVE=1 /bin/bash "$tmp/install.sh"
    else
      # Official --path: absolute, ≤ length of default, so bottles still relocate.
      # https://github.com/Homebrew/install#install-homebrew-on-macos-or-linux
      max=${#def}
      prefix=""
      for cand in "$HOME/.linuxbrew" "$HOME/brew" "$HOME/hb"; do
        if [ "${#cand}" -le "$max" ]; then prefix=$cand; break; fi
      done
      if [ -z "$prefix" ]; then
        echo "HOME path too long for a bottle-compatible Homebrew prefix (max $max chars under --path)." >&2
        echo "Create /home/linuxbrew/.linuxbrew (writable) or shorten \$HOME, then retry." >&2
        exit 1
      fi
      mkdir -p "$prefix"
      echo "no root for $def — installing to $prefix (HOMEBREW_NO_SUDO=1)" >&2
      NONINTERACTIVE=1 HOMEBREW_NO_SUDO=1 /bin/bash "$tmp/install.sh" -- --path "$prefix"
    fi
  else
    NONINTERACTIVE=1 /bin/bash "$tmp/install.sh"
  fi
env:
  - |
    if [ -x /opt/homebrew/bin/brew ]; then eval "$(/opt/homebrew/bin/brew shellenv)"
    elif [ -x /usr/local/bin/brew ]; then eval "$(/usr/local/bin/brew shellenv)"
    elif [ -x /home/linuxbrew/.linuxbrew/bin/brew ]; then eval "$(/home/linuxbrew/.linuxbrew/bin/brew shellenv)"
    elif [ -x "$HOME/.linuxbrew/bin/brew" ]; then eval "$("$HOME/.linuxbrew/bin/brew" shellenv)"
    elif [ -x "$HOME/brew/bin/brew" ]; then eval "$("$HOME/brew/bin/brew" shellenv)"
    elif [ -x "$HOME/hb/bin/brew" ]; then eval "$("$HOME/hb/bin/brew" shellenv)"; fi
update: brew update
uninstall: |
  set -euo pipefail
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/uninstall.sh" \
    https://raw.githubusercontent.com/Homebrew/install/HEAD/uninstall.sh
  path_args=()
  for p in /opt/homebrew /usr/local /home/linuxbrew/.linuxbrew \
           "${HOME}/.linuxbrew" "${HOME}/brew" "${HOME}/hb"; do
    if [ -x "$p/bin/brew" ] || [ -d "$p/Homebrew" ] || [ -d "$p/.git" ]; then
      path_args=(--path "$p")
      break
    fi
  done
  NONINTERACTIVE=1 /bin/bash "$tmp/uninstall.sh" "${path_args[@]}"
# macOS / default Linux prefix may call sudo inside the installer; Linux home --path does not.
# Not sudo: true so Linux no-root --yes is not blocked by stackr's sudo preflight.
---
# Homebrew

Official package manager from [brew.sh](https://brew.sh).

## Linux without root

If `/home/linuxbrew/.linuxbrew` is not writable and `sudo` is unavailable, stackr
installs with the official script’s `--path` into the first path that fits the
bottle length rule (≤ `/home/linuxbrew/.linuxbrew`):

1. `$HOME/.linuxbrew`
2. `$HOME/brew`
3. `$HOME/hb`

`HOMEBREW_NO_SUDO=1` is set. This is the supported custom-prefix flow
([Installation](https://docs.brew.sh/Installation#running-without-sudo),
[Homebrew/install README](https://github.com/Homebrew/install#install-homebrew-on-macos-or-linux)) —
not a third-party tarball into `~/.local/Homebrew`. Very long `$HOME` paths can exceed
the length limit; then create a writable default prefix or shorten `$HOME`.

Build tools (`build-essential` / equivalent) are still expected by Homebrew on Linux;
those usually need root once on the distro, independent of Homebrew’s prefix.

## Default prefixes (bottles + sudo once)

When the default prefix is writable or passwordless/`sudo -n` works: Linux →
`/home/linuxbrew/.linuxbrew`; macOS → `/opt/homebrew` or `/usr/local`. After that,
formula installs are user-owned. Some casks still need elevation.

## Shell

stackr loads `brew shellenv` via `env:` from the prefixes above (including the home
fallback). No hand-edited rc required.

## Scope

This app is the `brew` CLI only. Other stackr apps still use `nix` / `npm` / …;
run `brew install <formula>` yourself unless a recipe wraps it.
