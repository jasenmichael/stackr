# Flint UI pass — review note

**Branch:** `ui/flint-interface-pass` (from `origin/development`)  
**Target:** draft PR into `development` only — do not merge to `main`.  
**Out of scope:** change 0024 skills-via-npx / release cut.

## What changed

### stackr-webui
- Mobile (≤800px): sticky top chrome, horizontal-scroll primary nav (icon + short label), hide collapse toggle + `$STACKR_DIR` meta, denser page padding.
- Dashboard: clearer blurb; dropped duplicate header Refresh; metric tiles deep-link `?filter=`; attention Open uses `?q=`; hover/focus on metrics.
- Apps: honor `?filter=`; empty states with Stacks/Setup CTAs + Clear filters.
- Services / Doctor: empty-state CTAs; sentence-case Add service.
- Settings: human copy (no agent path); **Entry points** card (`webui` / `gui` / `mcp` / MCP HTTP); Install skills sentence case.
- Shell: `aria-current="page"`; hover gated behind `@media (hover: hover)`.

### stackr-gui
- Content padding 32→24; Settings **Entry points** + shorter Appearance note. Skills install label unchanged (no 0024 sync wording).

## Screenshots

| File | Viewport |
| --- | --- |
| `.agents/docs/changes/flint-interface-pass/dashboard-desktop.png` | 1280×900 |
| `.agents/docs/changes/flint-interface-pass/dashboard-mobile.png` | 390×844 |
| `.agents/docs/changes/flint-interface-pass/apps-desktop.png` | 1280×900 |
| `.agents/docs/changes/flint-interface-pass/apps-mobile.png` | 390×844 |
| `.agents/docs/changes/flint-interface-pass/services-desktop.png` | 1280×900 |
| `.agents/docs/changes/flint-interface-pass/services-mobile.png` | 390×844 |
| `.agents/docs/changes/flint-interface-pass/settings-desktop.png` | 1280×900 |
| `.agents/docs/changes/flint-interface-pass/settings-mobile.png` | 390×844 |
| `.agents/docs/changes/flint-interface-pass/doctor-desktop.png` | 1280×900 |

Also under `/tmp/flint-ui-screenshots/`.

Runtime: Playwright + system Chrome against Nuxt on `127.0.0.1:7438` with temp `$STACKR_DIR`. Verified computed mobile styles: `navFlex=row`, `toggleDisplay=none`, `position=sticky`.

## Remaining suggestions

1. Apps header: stack search full-width under title on narrow (still a bit tight).
2. Live-log Hide → `aria-label="Hide run log"` + Escape to dismiss.
3. Optional Missing-only Apps filter (today Missing tile → Enabled).
4. Gui window: true narrow-width chrome parity is desktop-only; webui owns phone layout.
5. Main worktree kept flipping to `feat/0024` during this pass — used `/home/me/dev/stackr-flint` worktree. Keep UI work there or stash before checkouts.

## Verdict

Usable mobile nav + clearer empty/CTA paths. Draft-ready for review into `development`. Not Ready for `main`.
