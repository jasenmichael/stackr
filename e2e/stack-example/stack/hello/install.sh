#!/bin/sh
set -e
mkdir -p "$HOME/.local/bin"
printf '#!/bin/sh\necho "hello-stackr 1.0.0"\n' > "$HOME/.local/bin/hello-stackr"
chmod +x "$HOME/.local/bin/hello-stackr"
