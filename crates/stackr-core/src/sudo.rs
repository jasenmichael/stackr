//! Find the real `sudo`. Never from stackr's augmented PATH: that PATH includes user
//! dirs (`~/.local/bin`, devbox, npm, cargo bins) that installers write to, so a planted
//! `sudo` there would receive the user's password.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Bin names a `github-release` app may not place (they'd shadow privilege tools).
pub const RESERVED_BINS: &[&str] = &["sudo", "su", "doas"];

/// Fixed system locations, in order. `/usr/local/bin` only on macOS (where it's
/// root-owned by default); `/run/wrappers/bin` is NixOS's setuid wrapper dir.
pub fn candidates() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/usr/bin/sudo"), PathBuf::from("/bin/sudo")];
    if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/usr/local/bin/sudo"));
    }
    if cfg!(target_os = "linux") {
        v.push(PathBuf::from("/run/wrappers/bin/sudo"));
    }
    v
}

/// The resolved sudo, cached for the process. Err explains why none is usable.
pub fn resolve() -> Result<PathBuf, String> {
    static CACHE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            if let Some(p) = test_override() {
                return Ok(p);
            }
            resolve_from(&candidates(), owned_by_root)
        })
        .clone()
}

/// Debug builds only (the integration tests): `STACKR_TEST_SUDO=<path>` uses a fake
/// sudo without the root-owner check. Release builds ignore it.
fn test_override() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        std::env::var_os("STACKR_TEST_SUDO").map(PathBuf::from)
    } else {
        None
    }
}

/// First candidate that exists. If it exists but fails `check`, refuse (don't fall
/// through to a later, possibly worse, location).
pub fn resolve_from(
    candidates: &[PathBuf],
    check: impl Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    for c in candidates {
        if std::fs::metadata(c).is_ok() {
            check(c)?;
            return Ok(c.clone());
        }
    }
    Err(format!(
        "sudo not found in {}",
        candidates
            .iter()
            .map(|c| c.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

/// The file (after symlinks) is a regular file owned by root and not writable by
/// group or others.
pub fn owned_by_root(p: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if !m.is_file() {
            return Err(format!(
                "refusing to use {}: not a regular file",
                p.display()
            ));
        }
        if m.uid() != 0 {
            return Err(format!(
                "refusing to use {}: it is not owned by root (uid {})",
                p.display(),
                m.uid()
            ));
        }
        if m.mode() & 0o022 != 0 {
            return Err(format!(
                "refusing to use {}: it is writable by group or others",
                p.display()
            ));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        Err(format!("sudo is not supported here ({})", p.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_owned_sudo_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let fake = t.path().join("sudo");
        std::fs::write(&fake, "#!/bin/sh\n").unwrap();
        let missing = t.path().join("nope/sudo");
        // Tests don't run as root, so a file we just wrote isn't root-owned.
        if !crate::exec::is_root() {
            let e = resolve_from(&[missing.clone(), fake.clone()], owned_by_root).unwrap_err();
            assert!(e.contains("not owned by root"), "{e}");
        }
        let e = resolve_from(&[missing], owned_by_root).unwrap_err();
        assert!(e.contains("sudo not found"), "{e}");
        assert_eq!(resolve_from(std::slice::from_ref(&fake), |_| Ok(())).unwrap(), fake);
    }

    #[cfg(unix)]
    #[test]
    fn system_sudo_passes_if_present() {
        // On a normal host /usr/bin/sudo is root-owned 4755.
        for c in candidates() {
            if std::fs::metadata(&c).is_ok() {
                owned_by_root(&c).unwrap();
                break;
            }
        }
    }

    #[test]
    fn candidates_never_include_user_dirs() {
        for c in candidates() {
            let s = c.display().to_string();
            assert!(!s.contains(".local") && !s.contains("home"), "{s}");
            if !cfg!(target_os = "macos") {
                assert!(!s.starts_with("/usr/local"), "{s}");
            }
        }
    }
}
