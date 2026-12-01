# stackr app icon

**Canonical mark:** the orange→purple→blue stack art (`stackr-source.jpeg` →
`stackr.png` / `stackr-*.png`). Not the UI accent green.

Used for:

- Linux desktop: `stackr-gui.desktop` + `hicolor/*/apps/stackr-gui.png`
- Web UI: `src/webui/public/favicon.ico`, `favicon.png`, `icon.png`
- Gui window brand: embedded `src/stackr-gui/assets/stackr-48.png`

Nav stroke icons (dashboard, settings, …) live in `assets/icons/` and use
`currentColor` — those are chrome, not the app mark.

When regenerating rasters from `stackr-source.jpeg`:

1. Crop to the rounded card (drop the outer gray photo matte).
2. Inset past the neon orange→cyan rim into the navy fill (~56px on
   2048 source / ~4% of the card) — that rim is JPEG chrome, not the mark.
3. Apply a rounded-rect alpha mask (~22% radius) so tray/favicon corners stay
   transparent (no gray wedges).
4. Write into `assets/icon/`, `src/stackr/assets/icon/`,
   `src/stackr-gui/assets/`, and `src/webui/public/` (+ website favicon).

Gui brand embeds `stackr-48.png` (28px, same as webui). Bump `?v=` on favicon /
`icon.png` links in `nuxt.config.ts` / `app.vue` after regenerating.
