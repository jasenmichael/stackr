---
schema: 1
label: Ollama
enabled: false
description: Run large language models locally (system service)
category: ai
tags: [llm, system]
repo: https://github.com/ollama/ollama
website: https://ollama.com
docs: [https://docs.ollama.com/linux, https://github.com/ollama/ollama/blob/main/docs/linux.mdx]
platforms: [linux-x86_64, linux-aarch64]
exposes:
  - { kind: cli, name: ollama }
  - { kind: api, service: default }
source: { type: script }
version: ollama --version
check: github:ollama/ollama
install: |
  # Download first, then run (a cut-off download never runs half a script).
  tmp="$(mktemp -d)" && trap 'rm -rf "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL -o "$tmp/i.sh" https://ollama.com/install.sh && sh "$tmp/i.sh"
uninstall: |
  # Only remove what Ollama's installer puts in place; anything else isn't ours.
  bin="$(command -v ollama || true)"
  if [ "$bin" != /usr/local/bin/ollama ]; then
    echo "ollama is at '${bin:-nowhere on PATH}', not /usr/local/bin/ollama (where its installer puts it); not removing it. Remove it by hand." >&2
    exit 1
  fi
  # The steps from Ollama's Linux docs.
  if command -v systemctl >/dev/null && [ -e /etc/systemd/system/ollama.service ]; then
    sudo systemctl stop ollama || true
    sudo systemctl disable ollama || true
    sudo rm -f /etc/systemd/system/ollama.service
  fi
  sudo rm -rf /usr/local/lib/ollama
  sudo rm -f /usr/local/bin/ollama
purge: |
  if id ollama >/dev/null 2>&1; then sudo userdel ollama; fi
  if getent group ollama >/dev/null; then sudo groupdel ollama; fi
  sudo rm -rf /usr/share/ollama
  rm -rf "$HOME/.ollama"
sudo: true
services:
  - id: default
    label: Ollama API
    type: api
    start: ollama serve
    port: 11434
    url: http://127.0.0.1:11434/
---
# Ollama

**Needs sudo.** The official Linux installer puts `ollama` in `/usr/local/bin`, creates
an `ollama` system user, and installs and starts a systemd service, so it can't be a
user-level package. Linux only; on macOS use the Ollama app.

`uninstall` follows Ollama's Linux uninstall steps (service, libraries, binary).
`--purge` also removes the `ollama` user and group and `/usr/share/ollama`, which is
where the service keeps downloaded models.
