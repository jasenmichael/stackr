//! Linux `.desktop` + hicolor icons for `stackr-gui`.
//!
//! Wayland/X11 match the window `app_id` to this entry for the taskbar icon.
//! Prod `stackr gui` installs these under `~/.local/share` before launching.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const APP_ID: &str = "stackr-gui";

const ICON_48: &[u8] = include_bytes!("../assets/icon/stackr-48.png");
const ICON_128: &[u8] = include_bytes!("../assets/icon/stackr-128.png");
const ICON_256: &[u8] = include_bytes!("../assets/icon/stackr-256.png");
const ICON_512: &[u8] = include_bytes!("../assets/icon/stackr-512.png");

/// Install user icons + `stackr-gui.desktop` pointing at `gui_bin`. Best-effort.
pub fn ensure_gui_desktop(gui_bin: &Path) -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "HOME is unset; cannot install .desktop",
        )
    })?;
    let home = PathBuf::from(home);
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));

    write_icons(&data)?;
    let desktop_path = data.join("applications").join(format!("{APP_ID}.desktop"));
    fs::create_dir_all(desktop_path.parent().unwrap())?;
    let exe = gui_bin
        .canonicalize()
        .unwrap_or_else(|_| gui_bin.to_path_buf());
    let body = format!(
        "\
[Desktop Entry]
Type=Application
Version=1.0
Name=stackr
GenericName=Tool manager
Comment=Declarative user-level tool manager
Exec={}
Icon={APP_ID}
Terminal=false
Categories=Utility;System;Development;
StartupNotify=true
StartupWMClass={APP_ID}
Keywords=stackr;apps;tools;
",
        shell_escape(&exe)
    );
    fs::write(&desktop_path, body)?;
    let _ = std::process::Command::new("update-desktop-database")
        .arg(data.join("applications"))
        .status();
    let _ = std::process::Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(data.join("icons/hicolor"))
        .status();
    Ok(desktop_path)
}

fn write_icons(data: &Path) -> io::Result<()> {
    let sizes: &[(u32, &[u8])] = &[
        (48, ICON_48),
        (128, ICON_128),
        (256, ICON_256),
        (512, ICON_512),
    ];
    for &(size, bytes) in sizes {
        let dir = data
            .join("icons/hicolor")
            .join(format!("{size}x{size}"))
            .join("apps");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{APP_ID}.png")), bytes)?;
    }
    Ok(())
}

/// Escape a path for a Desktop Entry `Exec=` key (spaces / special chars).
fn shell_escape(path: &Path) -> String {
    let s = path.to_string_lossy();
    if s.chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\\' | '$' | '`'))
    {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        s.into_owned()
    }
}

/// Try `gio launch` / `gtk-launch` for the installed desktop entry. Returns true if started.
pub fn try_launch_desktop(desktop_path: &Path) -> bool {
    if let Ok(status) = std::process::Command::new("gio")
        .args(["launch", &desktop_path.to_string_lossy()])
        .status()
        && status.success()
    {
        return true;
    }
    if let Ok(status) = std::process::Command::new("gtk-launch")
        .arg(APP_ID)
        .status()
    {
        return status.success();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp() -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("stackr-desktop-{n}"));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn writes_desktop_and_icons() {
        let root = tmp();
        let bin = root.join("stackr-gui");
        fs::write(&bin, b"#!/bin/sh\n").unwrap();
        // SAFETY: test-only env for XDG paths.
        unsafe {
            std::env::set_var("HOME", &root);
            std::env::set_var("XDG_DATA_HOME", root.join("share"));
        }
        let desk = ensure_gui_desktop(&bin).unwrap();
        assert!(desk.is_file());
        let text = fs::read_to_string(&desk).unwrap();
        assert!(text.contains("Icon=stackr-gui"));
        assert!(text.contains("StartupWMClass=stackr-gui"));
        assert!(
            root.join("share/icons/hicolor/256x256/apps/stackr-gui.png")
                .is_file()
        );
        unsafe {
            std::env::remove_var("XDG_DATA_HOME");
        }
        let _ = fs::remove_dir_all(&root);
    }
}
