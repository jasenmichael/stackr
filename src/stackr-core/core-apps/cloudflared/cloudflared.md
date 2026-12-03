---
schema: 1
label: cloudflared
enabled: false
description: Cloudflare Tunnel client
category: cli
tags: [network, cloudflare]
repo: https://github.com/cloudflare/cloudflared
website: https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/
docs: [https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/, https://www.nixhub.io/packages/cloudflared]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: cloudflared }
source: { type: nix, package: cloudflared }
purge: rm -rf "$HOME/.cloudflared"
---
# cloudflared

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#cloudflared`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

Running a tunnel as a system service (`cloudflared service install`) needs root;
stackr only installs the binary.
