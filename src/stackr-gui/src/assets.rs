//! Embedded SVG / image assets for the window (nav icons + brand).

use anyhow::Result;
use gpui::{AssetSource, RenderImage, SharedString};
use image::Frame;
use smallvec::SmallVec;
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Some(match path {
            "icons/dashboard.svg" => Cow::Borrowed(include_bytes!("../assets/icons/dashboard.svg")),
            "icons/apps.svg" => Cow::Borrowed(include_bytes!("../assets/icons/apps.svg")),
            "icons/setup.svg" => Cow::Borrowed(include_bytes!("../assets/icons/setup.svg")),
            "icons/stacks.svg" => Cow::Borrowed(include_bytes!("../assets/icons/stacks.svg")),
            "icons/services.svg" => Cow::Borrowed(include_bytes!("../assets/icons/services.svg")),
            "icons/doctor.svg" => Cow::Borrowed(include_bytes!("../assets/icons/doctor.svg")),
            "icons/settings.svg" => Cow::Borrowed(include_bytes!("../assets/icons/settings.svg")),
            "icons/github.svg" => Cow::Borrowed(include_bytes!("../assets/icons/github.svg")),
            "icons/collapse.svg" => Cow::Borrowed(include_bytes!("../assets/icons/collapse.svg")),
            "icon.png" => Cow::Borrowed(include_bytes!("../assets/stackr-48.png")),
            _ => return Ok(None),
        }))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

pub const REPO_URL: &str = "https://github.com/jasenmichael/stackr";

pub const SIDEBAR_MIN: f32 = 56.;
/// Below this width: icon rail only. Must stay ≥ ~label+icon so mid-drag
/// widths never wrap nav text into a vertical column.
pub const SIDEBAR_ICON: f32 = 148.;
pub const SIDEBAR_DEFAULT: f32 = 256.;
pub const SIDEBAR_MAX: f32 = 360.;
/// Drag release between ICON and this snaps open to DEFAULT (dead zone).
pub const SIDEBAR_SNAP_OPEN: f32 = 180.;

/// Brand mark decoded once (BGRA). Prefer this over async AssetSource img load —
/// the sidebar must show the mark on first paint next to "stackr".
pub fn brand_mark() -> Arc<RenderImage> {
    static BRAND: OnceLock<Arc<RenderImage>> = OnceLock::new();
    BRAND
        .get_or_init(|| {
            let bytes = include_bytes!("../assets/stackr-48.png");
            let decoded = image::load_from_memory(bytes)
                .unwrap_or_else(|e| panic!("stackr brand PNG decode failed: {e}"));
            let mut rgba = decoded.into_rgba8();
            assert!(
                rgba.width() > 0 && rgba.height() > 0,
                "stackr brand PNG is empty"
            );
            let (pixels, remainder) = rgba.as_chunks_mut::<4>();
            debug_assert!(remainder.is_empty());
            for px in pixels {
                px.swap(0, 2); // RGBA → BGRA (gpui)
            }
            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(rgba), 1)))
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_mark_has_pixels() {
        let mark = brand_mark();
        assert_eq!(mark.frame_count(), 1);
        let bytes = mark.as_bytes(0).expect("frame 0");
        assert_eq!(bytes.len(), 48 * 48 * 4);
        // Center pixel should be warm (stack red/orange), not flat gray.
        let i = ((24 * 48) + 24) * 4;
        let (b, g, r) = (bytes[i], bytes[i + 1], bytes[i + 2]);
        assert!(
            r > 180 && g < 150,
            "expected warm center, got BGR ({b},{g},{r})"
        );
    }
}
