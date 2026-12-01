//! `state.json` (§5): which apps stackr itself installed.

use crate::error::{Error, Result};
use crate::fsutil::write_atomic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Per-app record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppRecord {
    pub installed_by_stackr: bool,
    pub installed_at: chrono::DateTime<chrono::Utc>,
    /// Files placed by built-in installers (github-release), for removal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<PathBuf>,
}

/// The state file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub schema: u32,
    #[serde(default)]
    pub apps: BTreeMap<String, AppRecord>,
}

impl Default for State {
    fn default() -> Self {
        State {
            schema: 1,
            apps: BTreeMap::new(),
        }
    }
}

impl State {
    /// Load; a missing file yields an empty state.
    pub fn load(path: &Path) -> Result<State> {
        match std::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| Error::State {
                path: path.to_path_buf(),
                message: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(Error::io(path, e)),
        }
    }

    /// Save atomically.
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut s = serde_json::to_vec_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        s.push(b'\n');
        write_atomic(path, &s)
    }

    pub fn installed_by_stackr(&self, id: &str) -> bool {
        self.apps.get(id).is_some_and(|r| r.installed_by_stackr)
    }

    pub fn record_install(&mut self, id: &str, files: Vec<PathBuf>) {
        self.apps.insert(
            id.to_string(),
            AppRecord {
                installed_by_stackr: true,
                installed_at: chrono::Utc::now(),
                files,
            },
        );
    }

    pub fn forget(&mut self, id: &str) -> Option<AppRecord> {
        self.apps.remove(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_missing() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        assert_eq!(State::load(&p).unwrap(), State::default());
        let mut s = State::default();
        s.record_install("devbox", vec![]);
        s.save(&p).unwrap();
        let l = State::load(&p).unwrap();
        assert!(l.installed_by_stackr("devbox"));
        assert!(!l.installed_by_stackr("x"));
        let txt = std::fs::read_to_string(&p).unwrap();
        assert!(txt.contains("\"installed_by_stackr\": true"));
        // no temp files left behind
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
    }

    #[test]
    fn corrupt_is_error() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        std::fs::write(&p, "{nope").unwrap();
        assert!(State::load(&p).is_err());
    }
}
