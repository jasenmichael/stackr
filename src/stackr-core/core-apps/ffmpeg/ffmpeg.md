---
schema: 1
label: FFmpeg
enabled: false
description: Record, convert and stream audio and video
category: cli
tags: [media]
repo: https://github.com/FFmpeg/FFmpeg
website: https://ffmpeg.org
docs: [https://ffmpeg.org/documentation.html, https://www.nixhub.io/packages/ffmpeg]
platforms: [linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64]
exposes:
  - { kind: cli, name: ffmpeg }
  - { kind: cli, name: ffprobe }
source: { type: nix, package: ffmpeg }
version: ffmpeg -version
version_regex: 'ffmpeg version n?(\d+\.\d+(?:\.\d+)?)'
---
# FFmpeg

Installed from nixpkgs into your user Nix profile (`nix profile install nixpkgs#ffmpeg`),
as your user. It needs the `nix` app (sudo once, to create `/nix`); after that, no sudo.

The Nix closure is large (several hundred MB).
