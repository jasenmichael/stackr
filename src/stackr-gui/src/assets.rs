//! Embedded SVG / image assets for the window (nav icons + brand).

use anyhow::Result;
use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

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
pub const SIDEBAR_ICON: f32 = 72.;
pub const SIDEBAR_DEFAULT: f32 = 256.;
pub const SIDEBAR_MAX: f32 = 360.;
