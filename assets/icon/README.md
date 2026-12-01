# stackr app icon

**Canonical mark:** the orange→purple→blue stack art (`stackr-source.jpeg` →
`stackr.png` / `stackr-*.png`). Not the UI accent green.

Used for:

- Linux desktop: `stackr-gui.desktop` + `hicolor/*/apps/stackr-gui.png`
- Web UI: `src/webui/public/favicon.ico`, `favicon.png`, `icon.png`
- Gui window brand: embedded `src/stackr-gui/assets/stackr-48.png`

Nav stroke icons (dashboard, settings, …) live in `assets/icons/` and use
`currentColor` — those are chrome, not the app mark.

When regenerating rasters from `stackr-source.jpeg`, copy into
`src/stackr/assets/icon/`, `src/stackr-gui/assets/`, and `src/webui/public/`.
Bump `?v=` on favicon links in `nuxt.config.ts` / `app.vue` so browsers drop cache.
