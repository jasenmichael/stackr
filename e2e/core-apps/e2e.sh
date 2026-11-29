#!/usr/bin/env bash
# Runs inside the container as user `dev`.
set -euxo pipefail
stackr --version
stackr app validate
# Everything except nix (needs /nix + sudo; covered separately below when available)
stackr enable node bun rust ripgrep claude-code devbox
stackr install --yes
stackr list
stackr doctor
stackr check --refresh || true    # network/rate limits must not fail the run
# Fresh login shell sees the tools
bash -lc 'rg --version && cargo --version && node --version && claude --version && bun --version && devbox version'
# nix via devbox (passwordless sudo in this image)
stackr install nix --yes || echo "nix install failed (see log)"
stackr doctor
stackr uninstall claude-code ripgrep bun devbox --purge --yes --cascade || true
stackr uninstall rust node --purge --yes
stackr list --installed
stackr doctor
