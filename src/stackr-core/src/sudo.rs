//! Find the real `sudo`. Never from stackr's augmented PATH: that PATH includes user
//! dirs (`~/.local/bin`, nix profile, npm, cargo bins) that installers write to, so a planted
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

/// A sudo ticket stackr created with `sudo -v`. Dropping it runs `sudo -k`, so an early
/// return or a panic still drops the ticket. While it lives, SIGINT/SIGTERM/SIGHUP also
/// run `sudo -k` before stackr dies (handler uses only fork/execv/waitpid/raise).
#[derive(Debug)]
pub struct Ticket {
    sudo: PathBuf,
}

impl Ticket {
    /// Call after a successful `sudo -v` with `sudo`.
    pub fn created(sudo: PathBuf) -> Ticket {
        signals::arm(&sudo);
        Ticket { sudo }
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        signals::disarm();
        let _ = std::process::Command::new(&self.sudo)
            .arg("-k")
            .stdin(std::process::Stdio::null())
            .status();
    }
}

#[cfg(unix)]
mod signals {
    use std::ffi::CString;
    use std::path::Path;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};

    static ARGV: OnceLock<(CString, CString)> = OnceLock::new();
    static ARMED: AtomicBool = AtomicBool::new(false);
    const SIGNALS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

    extern "C" fn on_signal(sig: libc::c_int) {
        if ARMED.swap(false, Ordering::SeqCst)
            && let Some((path, k)) = ARGV.get()
        {
            let argv = [path.as_ptr(), k.as_ptr(), std::ptr::null()];
            // SAFETY: fork, execv, _exit and waitpid are async-signal-safe; argv points
            // into a static that is never freed.
            unsafe {
                let pid = libc::fork();
                if pid == 0 {
                    libc::execv(path.as_ptr(), argv.as_ptr());
                    libc::_exit(127);
                }
                if pid > 0 {
                    let mut st = 0;
                    libc::waitpid(pid, &mut st, 0);
                }
            }
        }
        // Default action, then die from the same signal.
        // SAFETY: signal and raise are async-signal-safe.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    pub fn arm(sudo: &Path) {
        use std::os::unix::ffi::OsStrExt;
        let Ok(path) = CString::new(sudo.as_os_str().as_bytes()) else {
            return;
        };
        let Ok(k) = CString::new("-k") else { return };
        let _ = ARGV.set((path, k));
        ARMED.store(true, Ordering::SeqCst);
        for s in SIGNALS {
            // SAFETY: installing a handler that only calls async-signal-safe functions.
            unsafe {
                libc::signal(s, on_signal as *const () as libc::sighandler_t);
            }
        }
    }

    pub fn disarm() {
        ARMED.store(false, Ordering::SeqCst);
        for s in SIGNALS {
            // SAFETY: restoring the default disposition.
            unsafe {
                libc::signal(s, libc::SIG_DFL);
            }
        }
    }
}

#[cfg(not(unix))]
mod signals {
    pub fn arm(_: &std::path::Path) {}
    pub fn disarm() {}
}

/// A dir holding a `sudo` that runs the resolved sudo with `-n`, for non-interactive
/// steps: a step's own `sudo` can then never sit at a password prompt (stop detection
/// only sees the direct child). Removed on drop.
#[derive(Debug)]
pub struct NonInteractiveShim {
    dir: PathBuf,
}

impl NonInteractiveShim {
    pub fn create(parent: &Path, sudo: &Path) -> std::io::Result<NonInteractiveShim> {
        let dir = crate::fsutil::unique_temp_dir(parent, "sudo-n")
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let quoted = format!("'{}'", sudo.to_string_lossy().replace('\'', "'\\''"));
        let script = format!(
            "#!/bin/sh\n# stackr: non-interactive run, never prompt\nexec {quoted} -n \"$@\"\n"
        );
        let p = dir.join("sudo");
        std::fs::write(&p, script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(NonInteractiveShim { dir })
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for NonInteractiveShim {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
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
        assert_eq!(
            resolve_from(std::slice::from_ref(&fake), |_| Ok(())).unwrap(),
            fake
        );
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

    #[cfg(unix)]
    #[test]
    fn shim_runs_sudo_with_n() {
        let t = tempfile::tempdir().unwrap();
        let fake = t.path().join("real sudo's");
        std::fs::write(&fake, "#!/bin/sh\nprintf '%s,' \"$@\"\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let shim = NonInteractiveShim::create(t.path(), &fake).unwrap();
        let out = std::process::Command::new(shim.dir().join("sudo"))
            .args(["apt-get", "install", "x y"])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "-n,apt-get,install,x y,"
        );
        let d = shim.dir().to_path_buf();
        drop(shim);
        assert!(!d.exists());
    }

    #[cfg(unix)]
    #[test]
    fn ticket_drop_runs_sudo_k() {
        let t = tempfile::tempdir().unwrap();
        let fake = t.path().join("sudo");
        let log = t.path().join("log");
        std::fs::write(
            &fake,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display()),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let r = std::panic::catch_unwind(|| {
            let _t = Ticket::created(fake.clone());
            panic!("early exit");
        });
        assert!(r.is_err());
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "-k\n");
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
