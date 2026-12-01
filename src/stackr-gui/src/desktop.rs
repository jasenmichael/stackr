//! Install user `.desktop` + hicolor icons when the window starts (direct launches).

use std::fs;
use std::path::{Path, PathBuf};

const APP_ID: &str = "stackr-gui";

const ICON_48: &[u8] = include_bytes!("../assets/stackr-48.png");
const ICON_128: &[u8] = include_bytes!("../assets/stackr-128.png");
const ICON_256: &[u8] = include_bytes!("../assets/stackr-256.png");
const ICON_512: &[u8] = include_bytes!("../assets/stackr-512.png");

/// Best-effort: write icons and a `.desktop` whose Exec is this binary.
pub fn ensure_identity() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.canonicalize().unwrap_or(exe);
    let _ = write_desktop(&exe);
}

fn write_desktop(gui_bin: &Path) -> std::io::Result<()> {
    let home = std::env::var_os("HOME")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "HOME unset"))?;
    let home = PathBuf::from(home);
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));

    for (size, bytes) in [
        (48u32, ICON_48),
        (128, ICON_128),
        (256, ICON_256),
        (512, ICON_512),
    ] {
        let dir = data
            .join("icons/hicolor")
            .join(format!("{size}x{size}"))
            .join("apps");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{APP_ID}.png")), bytes)?;
    }

    let desktop_path = data.join("applications").join(format!("{APP_ID}.desktop"));
    fs::create_dir_all(desktop_path.parent().unwrap())?;
    let exec = if gui_bin
        .to_string_lossy()
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\\'))
    {
        format!(
            "\"{}\"",
            gui_bin
                .to_string_lossy()
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
        )
    } else {
        gui_bin.to_string_lossy().into_owned()
    };
    let body = format!(
        "\
[Desktop Entry]
Type=Application
Version=1.0
Name=stackr
GenericName=Tool manager
Comment=Declarative user-level tool manager
Exec={exec}
Icon={APP_ID}
Terminal=false
Categories=Utility;System;Development;
StartupNotify=true
StartupWMClass={APP_ID}
Keywords=stackr;apps;tools;
"
    );
    fs::write(desktop_path, body)?;
    Ok(())
}

pub fn app_id() -> &'static str {
    APP_ID
}
