# better-interface review — stackr webui (+ cheap gui)

**Branch:** `ui/flint-interface-pass` (from `origin/development`)  
**Scope:** Dashboard, Apps, Services, Doctor, Settings + shell/nav.  
**Out of scope:** Skills sync / Add package (change 0024 T6).  
**Status:** shipped — merged to `development` in #26, released in v0.5.0.

**Stack:** Nuxt 4 + Vue 3 custom CSS (`.card`, `.btn`, `.toolbar`, `.metric`); no shadcn-vue. Gui: gpui.  
**Conventions:** `AGENTS.md`, `.agents/docs/spec-ui.md`.

## Coverage

| Domain | Evidence inspected | Result |
| --- | --- | --- |
| Accessibility | `app.vue`, pages, focus rings, live log Escape | Clear after fixes |
| Layout | mobile shell ≤800px, metrics, apps header | Clear after fixes |
| Writing | Dashboard/Settings/Services copy | Clear after fixes |
| Typography | headers, mobile padding | Clear after fixes |
| Colors | alert border + turquoise text (not color alone) | Clear |
| UI | hover gating, metric affordance | Clear after fixes |
| Motion | `prefers-reduced-motion` on metric/sidebar | Clear |

## Findings → status

| Severity | Domain | Location | Status |
| --- | --- | --- | --- |
| HIGH | Layout | Mobile sidebar wrap at ≤800px | **Fixed** — sticky horizontal-scroll icon-row nav |
| HIGH | Layout | Dashboard metrics all → `/apps` | **Fixed** — `?filter=` deep-links + apps query sync |
| HIGH | Accessibility | Metric tiles no focus/hover | **Fixed** — `:focus-visible` + `@media (hover: hover)` |
| MEDIUM | Layout | Apps search crowds ≤375px | **Fixed** — stack header on narrow |
| MEDIUM | Layout | `filter` ignored query | **Fixed** — parse + chip `setFilter` / clear |
| MEDIUM | Writing | Vague dashboard blurb / Settings hex dump | **Fixed** — clearer copy + Entry points card |
| MEDIUM | UI | Bare `:hover` on btn/app-row/setup-row | **Fixed** |
| MEDIUM | Layout/UI | Density + mobile padding | **Fixed** |
| LOW | Accessibility | Live log Hide name / Escape | **Fixed** |

## What changed

### stackr-webui
- Mobile (≤800px): sticky top chrome, horizontal-scroll primary nav, hide collapse toggle + dir meta, denser padding.
- Dashboard: clearer blurb; header **Refresh** restored for gui parity (wraps under title on narrow); metric deep-links; attention Open uses `?q=`.
- Apps: honor `?filter=`; chips update query; empty CTAs; mobile search full-width.
- Services / Doctor: empty-state CTAs.
- Settings: **Entry points** card; shorter Appearance; skills UI owned by #25 (sync/add/remove/update).
- Shell: `aria-current="page"`; live log Escape + `aria-label`.

### stackr-gui
- Content padding tighten; Settings **Entry points** + shorter Appearance. Skills install unchanged.

## Screenshots

| File | Viewport |
| --- | --- |
| `dashboard-desktop.png` | 1366×768 |
| `dashboard-mobile.png` | 375×812 |
| `apps-desktop.png` | 1366×768 |
| `apps-mobile.png` | 375×812 |
| `services-desktop.png` | 1366×768 |
| `services-mobile.png` | 375×812 |
| `settings-desktop.png` | 1366×768 |
| `settings-mobile.png` | 375×812 |
| `doctor-desktop.png` | 1366×768 |
| `doctor-mobile.png` | 375×812 |

All under `.agents/docs/changes/flint-interface-pass/`. Captured via Playwright + system Chrome against Nuxt `127.0.0.1:7447` with temp `$STACKR_DIR`.

## Verification

| Check | Result |
| --- | --- |
| better-interface domains loaded | Done |
| Implement HIGH/MEDIUM on this branch | Done |
| Screenshots desktop + mobile | Done |
| Skills Install → Sync / Add package | **Not changed** (T6) |
| Contrast meter on rendered pairs | **Not verified** numerically |

## Verdict

**Approve** — no open HIGH findings in scope.

Awaiting human screenshot review before merge to `development`.
