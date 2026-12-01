//! Exclusive advisory lock on `.lock` for mutating commands (§6.6).

use crate::error::{Error, IoContext, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Held while a mutating command runs; released on drop.
#[derive(Debug)]
pub struct LockGuard {
    _file: File,
}

/// Try to take the lock; fails fast with the holder's pid.
pub fn acquire(path: &Path) -> Result<LockGuard> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).at(d)?;
    }
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .at(path)?;
    match file.try_lock() {
        Ok(()) => {
            file.set_len(0).at(path)?;
            file.seek(SeekFrom::Start(0)).at(path)?;
            writeln!(file, "{}", std::process::id()).at(path)?;
            file.flush().at(path)?;
            Ok(LockGuard { _file: file })
        }
        Err(std::fs::TryLockError::WouldBlock) => {
            let mut s = String::new();
            let _ = file.read_to_string(&mut s);
            let pid = s.trim();
            Err(Error::Locked {
                pid: if pid.is_empty() {
                    "unknown".into()
                } else {
                    pid.to_string()
                },
            })
        }
        Err(std::fs::TryLockError::Error(e)) => Err(Error::io(path, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_lock_fails_with_pid() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(".lock");
        let g = acquire(&p).unwrap();
        match acquire(&p) {
            Err(Error::Locked { pid }) => assert_eq!(pid, std::process::id().to_string()),
            other => panic!("{other:?}"),
        }
        drop(g);
        // macOS CI has flaked on an immediate re-acquire after drop (fd release lag).
        let mut last = None;
        for _ in 0..50 {
            match acquire(&p) {
                Ok(_) => return,
                Err(e) => {
                    last = Some(e);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
        panic!("re-acquire after drop failed: {last:?}");
    }
}
