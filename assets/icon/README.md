# stackr app icon

**Canonical mark:** the stacked cubes on navy (`stackr-source.jpeg` → `stackr.png` /
`stackr-*.png`), recolored to brand **ginger `#D9621C`** (warm faces) and **pink
`#F3C6B6`** (cool faces). Not the old red/blue art, not a green UI accent.

Used for:

- Linux desktop: `stackr-gui.desktop` + `hicolor/*/apps/stackr-gui.png`
- Web UI: `src/webui/public/favicon.ico`, `favicon.png`, `icon.png`
- Docs site: `src/website/public/favicon.*` / `icon.png`
- Gui window brand: embedded `src/stackr-gui/assets/stackr-48.png`

Nav stroke icons (dashboard, settings, …) live in `assets/icons/` and use
`currentColor` — those are chrome, not the app mark.

When regenerating rasters from `stackr-source.jpeg`:

1. Crop to the rounded card (drop the outer gray photo matte).
2. Inset past the neon rim into the navy fill (~56px on 2048 source / ~4% of the
   card) — that rim is JPEG chrome, not the mark.
3. Apply a rounded-rect alpha mask (~22% radius) so tray/favicon corners stay
   transparent (no gray wedges).
4. Recolor: warm hues → ginger `#D9621C`, cool hues → pink `#F3C6B6` (preserve
   relative value for isometric faces).
5. Write into `assets/icon/`, `src/stackr/assets/icon/`,
   `src/stackr-gui/assets/`, `src/webui/public/`, and `src/website/public/`.

Gui brand embeds `stackr-48.png` (28px, same as webui). Bump `?v=` on favicon /
`icon.png` links in webui after regenerating.
