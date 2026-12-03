---
name: stackr-migrate-apps
description: >
  Repair a user's $STACKR_DIR/apps after a stackr upgrade when recipes are stale
  (unknown source variants, old exposes shape, core version mismatch). Prefer
  core sync --replace-all, then validate. Use when list/validate fails after
  update, doctor reports core sync needed, or agents see parse errors on core
  apps. Not for filing GitHub issues (see stackr-create-issue) and not for
  adding new tools.
---

# stackr-migrate-apps

**Audience:** agents USING stackr on a user's machine after an upgrade (or after
switching to a newer `STACKR_BIN` / PATH binary) when **app files no longer parse**
or core sync says the directory was written by another version.

Goal: make `$STACKR_DIR` match the **running** stackr binary again — usually by
replacing changed **core** app recipes while keeping `enabled:` / `pin:`.

## When to use

- Notice: `core apps were synced by a different stackr version; run 'stackr core sync'`
- Parse errors like `unknown variant '…'` on `source` / `exposes` after an update
- `stackr list` / gui / webui / MCP fail on the first invalid app
- Binary understands structured `exposes` / new sources but disk recipes are old

## When **not** to use

- Single bad **user** or **external stack** app (fix that file; do not blind replace-all)
- Want upstream bug filed → after repair (or if repair cannot help), use
  **`stackr-create-issue`**
- Normal “enabled but not installed” → `stackr install` / doctor, not migrate

## Steps

1. **Confirm versions.**  
   `stackr --version`  
   Note which binary the UI/MCP uses (`STACKR_BIN`, `which stackr`). Mismatched
   PATH vs debug build is a common false alarm — align binaries first.
2. **Preview.**  
   `stackr core sync --dry-run` (or without apply flags) and summarize: new /
   changed / removed-upstream core apps. Quote the important recipe shifts
   (e.g. `devbox` → `nix`, bare `exposes` → `{ kind: cli, name }`).
3. **Ask.** Do not replace until the user/operator agrees. Offer:
   1. **Replace all changed core apps** — `stackr core sync --replace-all -y`
      (keeps `enabled` / `pin`; writes `.bak` beside replaced files)
   2. **Keep local copies** — `stackr core sync --keep-all` (or interactive keep)
   3. **Abort**
4. **Apply** the chosen plan. Then:  
   `stackr app validate`  
   `stackr doctor --json` (read-only summary)
5. **Leftovers.** Apps “no longer a core app” (e.g. removed upstream) stay on disk
   disabled — say so; delete only if the user asks.
6. **Still broken?** Non-core apps, stack collisions, or validate failures after a
   clean sync → troubleshoot, then **`stackr-create-issue`** with repro + proposed fix.
7. **Tell the session** what changed (counts replaced, new core apps, backups path
   pattern `apps/<id>/<id>.md.bak`).

## Rules

- **Consent** before `--replace-all` / any write. Prefer `--dry-run` first.
- Prefer **core sync** over hand-rewriting YAML. stackr only auto-edits `enabled:` /
  `pin:` via its own commands; sync is the supported upgrade path for core recipes.
- Do not `rm -rf` `$STACKR_DIR`. Do not purge installs unless asked.
- Do not open GitHub issues from this skill; hand off to **`stackr-create-issue`**.
- Never send sudo passwords through MCP.
