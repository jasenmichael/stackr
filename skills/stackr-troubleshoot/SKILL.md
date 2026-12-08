---
name: stackr-troubleshoot
description: Diagnose stackr install and PATH problems using doctor --json and run logs. Use when the user says something is broken, install failed, command not found, doctor complains, or asks to troubleshoot stackr.
---

# stackr-troubleshoot

Read-only diagnosis first. Propose fixes; only mutate when the user agrees.

## Inputs
- Optional app id(s). Optional symptom quote from the user.

## Steps
1. **Doctor.** Run `stackr doctor --json` (add `--dir "$STACKR_DIR"` when set). Parse the
   issue list. Prefer `kind` + `app` fields over free-form text.
2. **Logs.** List `$STACKR_DIR/logs/` (default `~/.stackr/logs`). Read the newest
   `*-install.log` / `*-update.log` / `*-uninstall.log` / `*-setup.log` that matches the
   symptom (or the newest file if unclear). Quote the failing step and last ~40 lines.
3. **Narrow.** If an app id is known: `stackr info <id> --json` (installed, provenance, enabled),
   and `stackr app validate <id>`. Check `exposes`, `depends`, `sudo`, and whether the
   binary is shadowed (`CommandShadowed` from doctor).
4. **Explain.** For each issue, say: what is wrong, evidence (doctor kind / log line), and
   the smallest fix (`stackr enable`, `stackr install`, `stackr doctor --fix`, adopt /
   reinstall, PATH/shell refresh, sudo ticket). Do not invent install URLs.
5. **Fix only with consent.** If the user wants a fix: show the plan
   (`stackr <cmd> --dry-run`) then run it. Prefer `stackr doctor` fix plans when they exist.
   Never send sudo passwords through MCP; tell the user to use CLI / gui / webui.

## Rules
- Read-only until the user asks to apply a fix.
- Prefer official docs / app `docs:` / `repo:` over random web pages.
- Do not edit `enabled:` / `pin:` by hand; use `stackr enable` / `disable` / `pin`.
- Do not delete `$STACKR_DIR` or purge unless the user explicitly asks.
