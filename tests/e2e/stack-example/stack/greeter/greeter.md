---
schema: 1
label: greeter
enabled: false
description: Fixture tool that depends on hello
depends: [hello]
exposes:
  - { kind: cli, name: greeter-stackr }
source: { type: script }
version: greeter-stackr --version
install: |
  hello-stackr   # proves the dependency is on PATH in the same run
  mkdir -p "$HOME/.local/bin"
  printf '#!/bin/sh\necho "greeter-stackr 2.0.0"\n' > "$HOME/.local/bin/greeter-stackr"
  chmod +x "$HOME/.local/bin/greeter-stackr"
uninstall: rm -f "$HOME/.local/bin/greeter-stackr"
---
# greeter
