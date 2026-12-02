//! Built-in `appimage` / `deb` installers: download beside the app md, place
//! bins in `~/.local/bin`. User-level only (no `dpkg -i`, no sudo).

use crate::download;
use crate::error::{Error, IoContext, Result};
use crate::github::{user_bin_dir, valid_bin_name};
use std::path::{Path, PathBuf};
use std::process::Command;

fn check_bins(bins: &[String]) -> Result<()> {
    match bins.iter().find(|b| !valid_bin_name(b)) {
        Some(b) => Err(Error::Other(format!(
            "invalid bin name '{b}': must be a plain file name (no '/', '\\', '..' or leading '.'), and not sudo/su/doas"
        ))),
        None => Ok(()),
    }
}

#[cfg(unix)]
fn chmod_755(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).at(path)
}

#[cfg(not(unix))]
fn chmod_755(_path: &Path) -> Result<()> {
    Ok(())
}

fn link_or_copy(src: &Path, dest: &Path, out: &mut dyn FnMut(&str)) -> Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    let _ = std::fs::remove_file(dest);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dest).at(dest)?;
        out(&format!("linked {} -> {}", dest.display(), src.display()));
    }
    #[cfg(not(unix))]
    {
        std::fs::copy(src, dest).at(dest)?;
        out(&format!("placed {}", dest.display()));
    }
    Ok(())
}

/// Download an AppImage (cached in `app_dir`) and link `bins` into `~/.local/bin`.
pub fn install_appimage(
    app_dir: &Path,
    url: &str,
    bins: &[String],
    home: &Path,
    force: bool,
    out: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>> {
    check_bins(bins)?;
    if bins.is_empty() {
        return Err(Error::Other(
            "appimage source needs at least one bin".into(),
        ));
    }
    out(&format!("downloading AppImage from {url}"));
    let cached = download::ensure_cached(app_dir, url, force)?;
    chmod_755(&cached)?;
    let bin_dir = user_bin_dir(home);
    std::fs::create_dir_all(&bin_dir).at(&bin_dir)?;
    let mut placed = Vec::new();
    for b in bins {
        let dest = bin_dir.join(b);
        link_or_copy(&cached, &dest, out)?;
        placed.push(dest);
    }
    Ok(placed)
}

fn find_in_root(root: &Path, name: &str) -> Option<PathBuf> {
    let preferred = [
        root.join("usr/bin").join(name),
        root.join("usr/local/bin").join(name),
        root.join("bin").join(name),
    ];
    for p in preferred {
        if p.is_file() {
            return Some(p);
        }
    }
    fn walk(dir: &Path, name: &str, out: &mut Option<PathBuf>) {
        if out.is_some() {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, name, out);
            } else if p.file_name().and_then(|s| s.to_str()) == Some(name) {
                *out = Some(p);
                return;
            }
        }
    }
    let mut found = None;
    walk(root, name, &mut found);
    found
}

/// Download a `.deb`, extract with `dpkg-deb -x` into `app_dir/root`, place bins.
pub fn install_deb(
    app_dir: &Path,
    url: &str,
    bins: &[String],
    home: &Path,
    force: bool,
    out: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>> {
    check_bins(bins)?;
    if bins.is_empty() {
        return Err(Error::Other("deb source needs at least one bin".into()));
    }
    out(&format!("downloading .deb from {url}"));
    let cached = download::ensure_cached(app_dir, url, force)?;
    let root = app_dir.join("root");
    if root.exists() {
        std::fs::remove_dir_all(&root).at(&root)?;
    }
    std::fs::create_dir_all(&root).at(&root)?;
    out(&format!(
        "extracting {} -> {}",
        cached.display(),
        root.display()
    ));
    let st = Command::new("dpkg-deb")
        .args(["-x"])
        .arg(&cached)
        .arg(&root)
        .status()
        .map_err(|e| Error::Other(format!("dpkg-deb: {e}")))?;
    if !st.success() {
        return Err(Error::Other(format!(
            "dpkg-deb -x failed with {}",
            st.code().unwrap_or(-1)
        )));
    }
    let bin_dir = user_bin_dir(home);
    std::fs::create_dir_all(&bin_dir).at(&bin_dir)?;
    let mut placed = Vec::new();
    for b in bins {
        let src = find_in_root(&root, b).ok_or_else(|| {
            Error::Other(format!(
                "'{b}' not found inside extracted .deb under {}",
                root.display()
            ))
        })?;
        chmod_755(&src)?;
        let dest = bin_dir.join(b);
        link_or_copy(&src, &dest, out)?;
        placed.push(dest);
    }
    Ok(placed)
}

/// Remove placed bins (and optional deb extract tree).
pub fn uninstall(
    bins: &[String],
    recorded: &[PathBuf],
    home: &Path,
    deb_root: Option<&Path>,
    out: &mut dyn FnMut(&str),
) -> Result<()> {
    check_bins(bins)?;
    let bin_dir = user_bin_dir(home);
    let targets: Vec<PathBuf> = if recorded.is_empty() {
        bins.iter().map(|b| bin_dir.join(b)).collect()
    } else {
        recorded.to_vec()
    };
    for p in targets {
        if !p.starts_with(&bin_dir) {
            return Err(Error::Other(format!(
                "refusing to remove '{}' (outside {})",
                p.display(),
                bin_dir.display()
            )));
        }
        if p.exists() || p.symlink_metadata().is_ok() {
            std::fs::remove_file(&p).at(&p)?;
            out(&format!("removed {}", p.display()));
        }
    }
    if let Some(root) = deb_root
        && root.exists()
    {
        std::fs::remove_dir_all(root).at(root)?;
        out(&format!("removed {}", root.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appimage_links_into_local_bin() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let app = t.path().join("app");
        std::fs::create_dir_all(&app).unwrap();
        let img = app.join("Tool.AppImage");
        std::fs::write(&img, b"#!/bin/sh\necho ok\n").unwrap();
        chmod_755(&img).unwrap();
        // file:// URL via ensure_cached needs HTTP — call link path by using install with
        // a pre-cached basename: write via ensure_cached mock = just install from local by
        // putting the file and using a path URL won't work. Place manually then link API.
        let mut logs = Vec::new();
        let dest = user_bin_dir(&home).join("tool");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        link_or_copy(&img, &dest, &mut |s| logs.push(s.to_string())).unwrap();
        assert!(dest.symlink_metadata().unwrap().file_type().is_symlink() || dest.is_file());
        assert!(!logs.is_empty());
    }

    #[test]
    fn find_prefers_usr_bin() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let nested = root.join("usr/share/doc/x");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("tool"), b"no").unwrap();
        let bin = root.join("usr/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("tool"), b"yes").unwrap();
        assert_eq!(find_in_root(root, "tool").unwrap(), bin.join("tool"));
    }
}
