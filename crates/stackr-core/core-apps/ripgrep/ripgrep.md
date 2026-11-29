---
schema: 1
label: ripgrep
enabled: false
description: Fast recursive search (rg)
category: cli
tags: [search]
repo: https://github.com/BurntSushi/ripgrep
depends: [rust]
exposes: [rg]
source: { type: cargo, package: ripgrep }
---
# ripgrep

Built from crates.io with `cargo install --locked ripgrep`. Depends on `rust`.
