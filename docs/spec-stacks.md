# stackr: Specification addendum, Stacks (M3b)

> Extends SPEC.md v1.1. Section numbers continue from it (§17). Where this addendum and SPEC.md disagree about stacks, this addendum wins.

---

## 17. Stacks

A **stack** is a directory of app definitions with the same layout as `core-apps/`:

```
<stack root>/
├── stack.yml            # optional manifest (§17.2)
├── <id>/
│   ├── <id>.md          # app definition
│   └── …                # helper files referenced by relative path
└── …
```

The embedded core apps are the built-in stack, named `core`. Any other stack is **external**. It comes from a local directory or a git repository, so people can:
- add extra app collections,
- maintain their own stack,
- ship a preconfigured stack inside another project, which stackr then adds, enables and installs non-interactively (Docker images, dev containers, onboarding scripts).

Design principle 1 still holds: **stackr reads only `apps/`.** Adding or syncing a stack *copies* its apps into `apps/` through the core-sync machinery (§9.2). Once copied, they are ordinary app files the user owns.

### 17.1 Sources

| Form | Example | Meaning |
|---|---|---|
| Local path | `./stack`, `~/stacks/dev`, `/opt/app/stack` | Read in place on every `add`/`sync`. Stored as an absolute path. |
| Git URL | `https://github.com/o/r.git`, `git@github.com:o/r.git`, `ssh://…`, `file:///srv/r.git` | Cloned with the `git` CLI into `$STACKR_DIR/cache/stacks/<name>/`. |
| Git URL + ref/subdir | `https://github.com/o/r.git#v2:stacks/dev`, `…#main`, `…#:stacks/dev` | `#<ref>` is a branch, tag or commit. `:<subdir>` after it is the stack root inside the repo. |

- A source is a git URL when it starts with `https://`, `http://`, `ssh://`, `git://` or `file://`, matches `user@host:path`, or ends in `.git`. Anything else is a local path. A local path that is itself a git work tree is still read as a plain directory.
- `--ref` and `--subdir` override the `#ref:subdir` suffix.
- stackr runs `git` as a subprocess only, with `GIT_TERMINAL_PROMPT=0` so it never hangs on a credential prompt. There is no libgit2. A missing `git` is a clear error.
- Each fetch is a fresh shallow clone (`--depth 1 --branch <ref>`). When that fails, for example because the ref is a commit hash, stackr does a full clone followed by `git checkout --detach <ref>`. The resolved commit is recorded.

### 17.2 Manifest: `stack.yml` (optional)

```yaml
name: acme-dev                 # stack name, kebab-case; default: derived from the source
description: Tools for Acme services
default: [node, acme-cli]      # what `--enable default` enables
```

stackr never writes this file. The name `core` is reserved. If there is no manifest, the name comes from `--name`, else from the last component of the subdir or repo/dir name (with `.git` stripped), lowercased to kebab-case.

### 17.3 Tracking: `$STACKR_DIR/stacks.json`

Machine-managed, written atomically like `state.json` (§5). It lives outside `apps/` (§17.6).

```json
{
  "schema": 1,
  "stacks": {
    "acme-dev": {
      "source": "https://github.com/acme/tools.git",
      "kind": "git",
      "ref": "v2",
      "subdir": "stacks/dev",
      "commit": "3f2c…",
      "added_at": "2026-11-28T18:00:00Z",
      "synced_at": "2026-11-28T18:00:00Z",
      "apps": ["acme-cli", "node-acme"]
    }
  }
}
```

`apps` lists the ids this stack **owns**. Core ownership comes from `.core-version` (§9.2). An app in `apps/` that no source owns is a **user app**.

### 17.4 Sync rules

`stack add` and `stack sync` use the core-sync table (§9.2) for the stack's own apps: new apps are copied in with `enabled: false`, unchanged apps are left alone, changed apps get the replace/keep prompt (`--replace-all` / `--keep-all`, non-interactive = keep), and a replace preserves `enabled`/`pin` and writes a backup (§17.6). Apps the stack dropped upstream stay in place and are reported. They stop being owned by the stack.

**Id collisions.** If a stack provides an id that already exists in `apps/` and belongs to someone else (core, another stack, or a user app), stackr **refuses** the whole operation and lists the collisions. Nothing is written. `--on-conflict keep` skips those ids: the existing file stays, and so does its owner. `--on-conflict replace` replaces them with the stack's version, writing a backup and keeping `enabled`/`pin`, and moves ownership to the stack. Nothing is ever shadowed silently. Core sync skips ids owned by a stack and reports them.

### 17.5 Commands

| Command | Behavior |
|---|---|
| `stackr stack add <src> [--ref R] [--subdir D] [--name N] [--enable all\|default\|<id,…>] [--install] [--on-conflict refuse\|keep\|replace]` | Fetch, check collisions, copy apps (§17.4), record in `stacks.json`. `--enable` sets `enabled: true` on the chosen stack apps and their deps. `--install` also installs them, as `stackr install <ids>` would. With `--yes` this is fully non-interactive. A name that's already tracked is an error: use `stack sync`. |
| `stackr stack list` | Table (or `--json`): name, kind, source, ref, subdir, commit, app count, last sync. `core` is listed first. |
| `stackr stack sync [<name>…] [--replace-all\|--keep-all] [--on-conflict …]` | Re-fetch and sync each named stack, or all of them. `stack sync core` is `core sync`. |
| `stackr stack remove <name> [--purge-files]` | Stop tracking. App files stay unless `--purge-files` is given. Then app dirs owned by the stack are deleted, except apps that are enabled or installed, which are kept and reported (disable/uninstall them first). |

All of these take the global `--yes`, `--dry-run` and `--json` flags. Every prompt has a flag.

### 17.6 `apps/` as a git repository

Users may `git init` their `apps/` directory, or clone their own repo there.
- stackr never creates, edits or deletes dotfiles in `apps/` (`.git`, `.gitignore`, `.gitattributes`, …). Dot-directories are ignored when loading apps.
- The lock, logs, cache, `state.json`, `stacks.json` and `.core-version` all live in `$STACKR_DIR`, outside `apps/`.
- `enabled`/`pin` edits are single-line edits (§4.1), so diffs stay one line.
- **Backups:** when `apps/` is inside a git work tree (`apps/.git` exists), replace backups go to `$STACKR_DIR/backups/<id>.md.<UTC timestamp>.bak` instead of `apps/<id>/<id>.md.bak`, so they never show up as untracked files. Otherwise the §9.2 location is used.

### 17.7 Containers

See `docs/docker.md`. The pattern: copy the stack in its own early layer, then run `stackr stack add ./stack --enable default --install --yes` in the next layer. Docker's layer cache then reuses the installed tools until the stack changes. What persists and caches well is §12: user-level installs under `$HOME`.

### 17.8 Milestone

**M3b** (after M3, reuses core sync). Done when: tests cover a local-dir stack; a local git repo used as a `file://` remote, with subdir and ref; sync new/changed/keep; collision refusal and both overrides; non-interactive enable + install from a manifest; and `apps/` as a git repo staying clean apart from the intended lines.
