# Docker

All Dockerfiles, compose files, and the build-context ignore file live here. E2E scripts
and fixture data stay under `tests/e2e/`. Human guide: [docs/docker.md](../docs/docker.md).

**Ignore file:** [`docker/.dockerignore`](./.dockerignore). Builds still use context `.`
(`docker build -f docker/…/Dockerfile .`) and must pass
`--ignorefile docker/.dockerignore` so Docker does not look for a root `.dockerignore`.

| Path | What |
| --- | --- |
| [example/Dockerfile](./example/Dockerfile) | Minimal image: Debian user + `install.sh` |
| [stack-example/Dockerfile](./stack-example/Dockerfile) | Build stackr + install fixture stack (`tests/e2e/stack-example/stack`) |
| [core-apps/](./core-apps/) | Real core-apps E2E (`Dockerfile`, `build.Dockerfile`, `compose.yml`); drive with `tests/e2e/core-apps/run.sh` |

```sh
# Sample
docker build -f docker/example/Dockerfile --ignorefile docker/.dockerignore -t stackr-example .

# Fixture stack E2E (from repo root)
docker build -f docker/stack-example/Dockerfile --ignorefile docker/.dockerignore -t stackr-stack-example .
docker run --rm stackr-stack-example

# Core-apps E2E (network; slow)
tests/e2e/core-apps/run.sh debian:bookworm
```
