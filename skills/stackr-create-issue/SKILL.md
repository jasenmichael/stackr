---
name: stackr-create-issue
description: >
  For agents USING stackr (CLI, MCP, skills) that hit a real bug, error, or
  misconfiguration. Investigate, tell the session, offer fix / migrate / file
  upstream issue options, and only open a GitHub issue on jasenmichael/stackr
  after explicit consent. Use when stackr errors, validate fails after upgrade,
  MCP/CLI returns unexpected failures, or a local workaround needs upstream
  tracking. Not for vague feature wishes.
---

# stackr-create-issue

**Audience:** agents driving stackr on a user's machine — not humans clicking
GitHub, and not agents whose only job is developing the stackr repo.

When you hit a **real problem** (error, broken config, post-upgrade invalid apps,
wrong probe, MCP/CLI failure), do **not** silently open an issue. Investigate,
explain, then ask how to proceed.

## When to use

- `stackr` / MCP returned an error you cannot explain away
- `app validate` / `list` / `doctor` fails after an upgrade or sync
- Install/update left the machine wrong and docs/skills do not already fix it
- You need an upstream change and want a tracked issue with a concrete fix sketch

## When **not** to use

- Vague “would be nice” features with no failing command
- User mistakes (wrong id, no network) once explained
- Problems fixed by **`stackr-migrate-apps`** / `core sync` alone — run that first
- Duplicate of an open issue (search before filing)

## Steps

1. **Investigate (read-only).** Collect:
   - Exact command or MCP tool + args
   - Full error / last ~40 log lines from `$STACKR_DIR/logs/` when relevant
   - `stackr --version` (and note if GUI/webui uses a different binary via `STACKR_BIN` / PATH)
   - `stackr doctor --json` (and `stackr app validate <id>` when an app is involved)
   - App id(s), `$STACKR_DIR`, OS/arch if relevant
2. **Classify.** Prefer local repair first:
   - Version / schema drift (`unknown variant`, old `exposes`, core sync notice) →
     load **`stackr-migrate-apps`** before filing.
   - Clear user fix (`enable`, `install`, PATH) → propose that; no issue unless it still fails.
   - Suspected stackr bug or missing upstream behavior → continue here.
3. **Tell the session.** Short plain summary: what failed, evidence, likely cause.
4. **Offer choices** (stop until the user/agent operator picks one):
   1. **Ignore / continue** without changing disk or GitHub
   2. **Fix locally** (commands or a minimal app-md / config edit you show first)
   3. **Create a GitHub issue** on `jasenmichael/stackr` (and optionally still apply a local workaround)
5. **Only if they chose issue:** search existing issues
   (`gh issue list -R jasenmichael/stackr --search "…"`, or the GitHub UI).
   If a duplicate exists, link it and stop.
6. **Draft the issue** with this shape, then create with `gh issue create` **after** they
   approve the draft text:

   ```markdown
   ## Summary
   One sentence: what is broken.

   ## Environment
   - stackr: <version / commit if known>
   - OS:
   - STACKR_DIR:
   - How invoked: CLI / MCP stdio / MCP HTTP / gui / webui

   ## Repro
   1. …
   2. …
   Exact command(s).

   ## Expected
   …

   ## Actual
   ```
   <paste error / validate / doctor snippet>
   ```

   ## Proposed fix (code)
   Concrete patch sketch: recipe YAML, Rust/API change outline, or CLI flag — not
   “please fix.” Prefer a minimal before/after.

   ```diff
   - source: { type: old }
   + source: { type: nix, package: … }
   ```

   ## Workaround (if any)
   What you did locally so the agent could continue.
   ```

7. **Create:**  
   `gh issue create -R jasenmichael/stackr --title "<concise symptom>" --body-file …`  
   Labels if available: `bug` for defects. Paste the issue URL back into the session.
8. **Local patch (optional, same consent).** If they also want a workaround, show the
   diff/plan first (`--dry-run` when stackr can), then apply. Prefer `stackr` commands over
   hand-editing `enabled:` / `pin:`.

## Rules

- **Consent required** before `gh issue create` and before mutating the user's stackr dir.
- **No secrets** in issues (sudo passwords, tokens, private paths beyond `$STACKR_DIR` shape).
- MCP stays read-only for sudo; never channel passwords through MCP.
- Prefer **`stackr-troubleshoot`** for diagnosis-only; this skill is for **escalation +
  optional workaround** after diagnosis.
- Prefer **`stackr-migrate-apps`** when the failure is “binary newer than app files” /
  removed source types / structured `exposes`.
- One problem per issue. Attach the proposed fix as code, not vibes.
