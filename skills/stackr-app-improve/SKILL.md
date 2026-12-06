---
name: stackr-app-improve
description: Improve an existing stackr app definition by filling in missing fields (check, purge, exposes, docs, platforms) and tightening its version regex. Use when the user asks to improve, complete or fix a stackr app file. Input is an app id.
---

# stackr-app-improve

Make an existing app file more complete and accurate **without** changing the user's choices.

## Steps
1. `stackr app path <id>`, then read the file. `stackr info <id> --json` shows the resolved commands.
2. Read the app's `docs`, `repo` and `website` (official sources only).
3. Fill in missing fields where the official sources support them:
   - `check`: latest version — prefer `github:owner/repo` / `npm:` / `crates:` / `nixhub:`, or a shell command if no registry fits. Distinct from `version` (installed).
   - `purge`: the config, data and cache directories the tool creates (official docs only)
   - `exposes`: full **catalog** — every CLI/desktop PATH command as `{ kind: cli|gui, name }`, plus `{ kind: webui|api|…, service: <id> }` for each `services:` entry
   - `services:`: if the app has a local webui/api, declare `id`, optional `label`, `type`, `start`, `port`, `url` (definition SoT; exposes only link)
   - `docs`: install and usage pages
   - `platforms`: only if the project doesn't support some OS/arch pairs
   - for `source: repo`, ensure `url` or frontmatter `repo:`, and add `setup:` when the
     checkout needs a build step (`npm install`, etc.); consider `pre_install` / `post_install`
4. **Tighten the version regex:** run the app's `version` command (only if the app is
   installed), look at the real output, and add a `version_regex` with one capture group if the
   default extraction would pick up the wrong number.
5. Validate in a loop with `stackr app validate <id>` until it's clean.
6. Summarize what you changed.

## Rules
- **Never change `enabled` or `pin`.**
- Don't change `install`/`uninstall` semantics unless they're wrong according to official docs,
  and say so if you do.
- Keep comments and formatting the user wrote. Edit only the lines you need.
