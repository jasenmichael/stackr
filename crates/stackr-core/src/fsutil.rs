//! Small filesystem helpers: unique temp names, atomic writes, directory fsync.

use crate::error::{IoContext, Result};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn suffix() -> String {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("{}-{t:x}-{n}", std::process::id())
}

/// Create a new, uniquely named file in `dir` (`create_new`, never reuses a name).
pub fn unique_temp_file(dir: &Path, prefix: &str) -> Result<(File, PathBuf)> {
    std::fs::create_dir_all(dir).at(dir)?;
    loop {
        let p = dir.join(format!(".{prefix}.{}.tmp", suffix()));
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((f, p)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(crate::Error::io(&p, e)),
        }
    }
}

/// Create a new, uniquely named directory under `parent`.
#[allow(dead_code)] // used by github/self-update work dirs (next commit)
pub fn unique_temp_dir(parent: &Path, prefix: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(parent).at(parent)?;
    loop {
        let p = parent.join(format!("{prefix}-{}", suffix()));
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(crate::Error::io(&p, e)),
        }
    }
}

/// fsync a directory so a rename inside it is durable (no-op where unsupported).
pub fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Rename `tmp` over `dest` and fsync the parent directory.
pub fn persist(tmp: &Path, dest: &Path) -> Result<()> {
    if let Err(e) = std::fs::rename(tmp, dest) {
        let _ = std::fs::remove_file(tmp);
        return Err(crate::Error::io(dest, e));
    }
    if let Some(d) = dest.parent() {
        sync_dir(d);
    }
    Ok(())
}

/// Write a file atomically: unique temp file in the same dir, fsync, rename, fsync dir.
pub fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let (mut f, tmp) = unique_temp_file(dir, &name)?;
    let res = (|| -> Result<()> {
        f.write_all(contents).at(&tmp)?;
        f.sync_all().at(&tmp)?;
        // preserve permissions of an existing file
        if let Ok(meta) = std::fs::metadata(path) {
            let _ = std::fs::set_permissions(&tmp, meta.permissions());
        }
        Ok(())
    })();
    drop(f);
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    persist(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names_and_no_leftovers() {
        let t = tempfile::tempdir().unwrap();
        let (_a, pa) = unique_temp_file(t.path(), "x").unwrap();
        let (_b, pb) = unique_temp_file(t.path(), "x").unwrap();
        assert_ne!(pa, pb);
        let d1 = unique_temp_dir(t.path(), "w").unwrap();
        let d2 = unique_temp_dir(t.path(), "w").unwrap();
        assert_ne!(d1, d2);
        let t2 = tempfile::tempdir().unwrap();
        let p = t2.path().join("f.json");
        write_atomic(&p, b"1").unwrap();
        write_atomic(&p, b"2").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"2");
        assert_eq!(std::fs::read_dir(t2.path()).unwrap().count(), 1);
    }

    #[test]
    fn concurrent_atomic_writes_never_collide() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        std::thread::scope(|s| {
            for i in 0..8 {
                let p = &p;
                s.spawn(move || {
                    for _ in 0..20 {
                        write_atomic(p, format!("{i}").as_bytes()).unwrap();
                    }
                });
            }
        });
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
    }
}
