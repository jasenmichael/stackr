# stackr app icon

**Canonical mark:** the stacked cubes on navy (`stackr-source.jpeg` → `stackr.png` /
`stackr-*.png`), solid pink / turquoise / ginger slabs (one color per stack item, not vertical stripes);
transparent outside the rounded navy card (`?v=11`). Not yellow/amber UI chrome, not a green accent.

Used for:

- Linux desktop: `stackr-gui.desktop` + `hicolor/*/apps/stackr-gui.png`
- Web UI: `src/stackr-webui/public/favicon.ico`, `favicon.png`, `icon.png`
- Docs site: `src/stackr-website/public/favicon.*` / `icon.png`
- Gui window brand: embedded `src/stackr-gui/assets/stackr-48.png`

Nav stroke icons (dashboard, settings, …) live in `assets/icons/` and use
`currentColor` — those are chrome, not the app mark.

When regenerating rasters from `stackr-source.jpeg`:

1. Crop to the rounded card (drop the outer gray photo matte).
2. Inset past the neon rim into the navy fill (~56px on 2048 source / ~4% of the
   card) — that rim is JPEG chrome, not the mark.
3. Apply a rounded-rect alpha mask (~22% radius) so tray/favicon corners stay
   transparent (no gray wedges).
4. Recolor stack slabs by vertical band: top → pink `#F3C6B6`, middle → turquoise
   `#2EC4B6`, bottom → ginger `#D9621C` (preserve relative value for isometric faces;
   keep navy + white chevron).
5. Write into `assets/icon/`, `src/stackr/assets/icon/`,
   `src/stackr-gui/assets/`, `src/stackr-webui/public/`, and `src/stackr-website/public/`.

Gui brand embeds `stackr-48.png` (28px, same as webui). Bump `?v=` on favicon /
`icon.png` links in webui after regenerating (currently `?v=11`).
