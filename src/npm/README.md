# @jasenmichael/stackr

Installs the `stackr` release binary for this package's version.

```sh
npm i -g @jasenmichael/stackr
```

Package version matches the GitHub release tag (`0.x.y` → download `v0.x.y`). Linux and macOS
x64/arm64 only. Downloads `stackr-<arch>-linux.tar.gz` / `stackr-<arch>-darwin.tar.gz` from that
tag (same short names as `install.sh` and `stackr update stackr`), verifies the archive against
the release `SHA256SUMS` before extracting, and caps HTTPS redirects.

The source of this package is the `src/npm/` directory of [jasenmichael/stackr](https://github.com/jasenmichael/stackr).
