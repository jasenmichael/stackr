# Docker examples

| Path | What |
| --- | --- |
| [Dockerfile](./Dockerfile) | Minimal image: Debian user + `install.sh`. Pattern from [docs/docker.md](../../docs/docker.md). |
| [tests/e2e/stack-example](../../tests/e2e/stack-example/) | Runnable fixture stack (build proves `stack add --install`). |
| [tests/e2e/core-apps](../../tests/e2e/core-apps/) | Persistence E2E (`/nix` + `$HOME` volumes). Needs network. |

```sh
docker build -f examples/docker/Dockerfile -t stackr-example .
docker run --rm -it stackr-example
```
