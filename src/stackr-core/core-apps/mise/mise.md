---
schema: 1
label: mise
enabled: false
description: Per-project tool versions, env vars and tasks
category: cli
tags: [versions]
repo: https://github.com/jdx/mise
website: https://mise.jdx.dev
docs: [https://mise.jdx.dev/getting-started.html, https://www.nixhub.io/packages/mise]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: mise }
source: { type: nix, package: mise }
purge: rm -rf "$HOME/.local/share/mise" "$HOME/.local/state/mise" "$HOME/.cache/mise"
---
# mise

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#mise`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Mostly for git projects (applications, APIs, services) that pin their tools in
`mise.toml`. Activate it in your shell: `eval "$(mise activate bash)"` in `~/.bashrc`;
stackr doesn't edit your rc for this. `mise self-update` doesn't apply to a Nix install.
