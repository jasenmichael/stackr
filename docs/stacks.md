# Stacks

Canonical rules: SPEC.md §17 (detail in [.agents/docs/spec-stacks.md](../.agents/docs/spec-stacks.md)).

A **stack** is a directory of app files (local path or git URL), optionally with a
manifest of default apps. You sync it on top of the built-in core set.

```sh
stackr stack add ./my-stack --enable default --install --yes
stackr stack add https://github.com/me/dotstack#v1.2:stacks/dev --enable default --install --yes
stackr stack list
stackr stack sync
stackr stack remove <name>
```

Provenance lives in `$STACKR_DIR/stacks.json` (machine JSON), not inside your apps git
repo. Collisions with core or another stack: `--on-conflict refuse|keep|replace`
(default `refuse`); changed files on sync: `--replace-all` / `--keep-all` or prompts.

Fixture example used in Docker E2E: `tests/e2e/stack-example/stack` with
`docker/stack-example/Dockerfile`. See [docker.md](docker.md).
