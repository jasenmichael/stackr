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
exposes: [ollama]
source: { type: script }
version: ollama --version
check: github:ollama/ollama
install: curl -fsSL https://ollama.com/install.sh | sh
uninstall: |
  # The steps from Ollama's Linux docs.
  if command -v systemctl >/dev/null && [ -e /etc/systemd/system/ollama.service ]; then
    sudo systemctl stop ollama || true
    sudo systemctl disable ollama || true
    sudo rm -f /etc/systemd/system/ollama.service
  fi
  bin="$(command -v ollama)"
  sudo rm -rf "$(dirname "$(dirname "$bin")")/lib/ollama"
  sudo rm -f "$bin"
purge: |
  if id ollama >/dev/null 2>&1; then sudo userdel ollama; fi
  if getent group ollama >/dev/null; then sudo groupdel ollama; fi
  sudo rm -rf /usr/share/ollama
  rm -rf "$HOME/.ollama"
sudo: true
---
# Ollama

**Needs sudo.** The official Linux installer puts `ollama` in `/usr/local/bin`, creates
an `ollama` system user, and installs and starts a systemd service, so it can't be a
user-level package. Linux only; on macOS use the Ollama app.

`uninstall` follows Ollama's Linux uninstall steps (service, libraries, binary).
`--purge` also removes the `ollama` user and group and `/usr/share/ollama`, which is
where the service keeps downloaded models.
