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
        // Stack is pink (top) / turquoise (mid) / ginger (bottom). Scan for each.
        let mut pink = false;
        let mut turquoise = false;
        let mut ginger = false;
        for chunk in bytes.as_chunks::<4>().0 {
            let (b, g, r, a) = (chunk[0], chunk[1], chunk[2], chunk[3]);
            if a < 200 {
                continue;
            }
            // BGRA after swap
            if r > 200 && g > 150 && b > 130 && g < 220 {
                pink = true; // #F3C6B6-ish
            }
            if g > 140 && b > 120 && r < 100 {
                turquoise = true; // #2EC4B6-ish
            }
            if r > 180 && g < 140 && b < 80 {
                ginger = true; // #D9621C-ish
            }
        }
        assert!(
            pink && turquoise && ginger,
            "expected pink+turquoise+ginger stack, got pink={pink} turquoise={turquoise} ginger={ginger}"
        );
    }
}
