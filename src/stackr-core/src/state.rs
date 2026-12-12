//! `state.json` (§5): ownership claims for apps stackr installed or adopted.

use crate::error::{Error, Result};
use crate::fsutil::write_atomic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CURRENT_SCHEMA: u32 = 2;

/// How stackr acquired responsibility for an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstallHow {
    Installed,
    Adopted,
    LegacyUnknown,
}

/// Package ownership detected for an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    pub provider: String,
    pub package: String,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

/// Per-app record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppRecord {
    /// Kept for readers that predate state schema 2.
    pub installed_by_stackr: bool,
    pub installed_at: chrono::DateTime<chrono::Utc>,
    pub how: InstallHow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Owner>,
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
            schema: CURRENT_SCHEMA,
            apps: BTreeMap::new(),
        }
    }
}

impl State {
    /// Load; a missing file yields an empty state.
    pub fn load(path: &Path) -> Result<State> {
        match std::fs::read(path) {
            Ok(bytes) => load_bytes(path, &bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(Error::io(path, e)),
        }
    }

    /// Save atomically.
    pub fn save(&self, path: &Path) -> Result<()> {
        if self.schema != CURRENT_SCHEMA {
            return Err(state_error(
                path,
                format!(
                    "refusing to write state schema {}; supported schema is {CURRENT_SCHEMA}",
                    self.schema
                ),
            ));
        }
        let mut s = serde_json::to_vec_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        s.push(b'\n');
        write_atomic(path, &s)
    }

    pub fn installed_by_stackr(&self, id: &str) -> bool {
        // Schema-1 claims are not trusted for destructive planning until redetected.
        self.apps.get(id).is_some_and(|record| {
            record.installed_by_stackr && record.how != InstallHow::LegacyUnknown
        })
    }

    pub fn has_ownership_claim(&self, id: &str) -> bool {
        self.apps
            .get(id)
            .is_some_and(|record| record.installed_by_stackr)
    }

    pub fn record_install(&mut self, id: &str, files: Vec<PathBuf>) {
        self.record(id, InstallHow::Installed, None, files);
    }

    pub fn record_adoption(&mut self, id: &str, owner: Option<Owner>) {
        self.record(id, InstallHow::Adopted, owner, vec![]);
    }

    fn record(&mut self, id: &str, how: InstallHow, owner: Option<Owner>, files: Vec<PathBuf>) {
        self.apps.insert(
            id.to_string(),
            AppRecord {
                installed_by_stackr: true,
                installed_at: chrono::Utc::now(),
                how,
                owner,
                files,
            },
        );
    }

    pub fn forget(&mut self, id: &str) -> Option<AppRecord> {
        self.apps.remove(id)
    }
}

#[derive(Deserialize)]
struct SchemaHeader {
    schema: u32,
}

#[derive(Deserialize)]
struct LegacyState {
    #[serde(default)]
    apps: BTreeMap<String, LegacyAppRecord>,
}

#[derive(Deserialize)]
struct LegacyAppRecord {
    installed_by_stackr: bool,
    installed_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    files: Vec<PathBuf>,
}

fn load_bytes(path: &Path, bytes: &[u8]) -> Result<State> {
    let header: SchemaHeader =
        serde_json::from_slice(bytes).map_err(|error| state_error(path, error.to_string()))?;
    match header.schema {
        1 => {
            let legacy: LegacyState = serde_json::from_slice(bytes)
                .map_err(|error| state_error(path, error.to_string()))?;
            Ok(State {
                schema: CURRENT_SCHEMA,
                apps: legacy
                    .apps
                    .into_iter()
                    .map(|(id, record)| {
                        (
                            id,
                            AppRecord {
                                installed_by_stackr: record.installed_by_stackr,
                                installed_at: record.installed_at,
                                how: InstallHow::LegacyUnknown,
                                owner: None,
                                files: record.files,
                            },
                        )
                    })
                    .collect(),
            })
        }
        CURRENT_SCHEMA => {
            serde_json::from_slice(bytes).map_err(|error| state_error(path, error.to_string()))
        }
        schema if schema > CURRENT_SCHEMA => Err(state_error(
            path,
            format!(
                "state schema {schema} is newer than supported schema {CURRENT_SCHEMA}; refusing to modify it"
            ),
        )),
        schema => Err(state_error(
            path,
            format!(
                "unsupported state schema {schema}; supported schemas are 1 and {CURRENT_SCHEMA}"
            ),
        )),
    }
}

fn state_error(path: &Path, message: String) -> Error {
    Error::State {
        path: path.to_path_buf(),
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_two_roundtrip_keeps_legacy_ownership_flag() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        assert_eq!(State::load(&p).unwrap(), State::default());
        let mut s = State::default();
        s.record_install("nix", vec![]);
        s.record_adoption(
            "jq",
            Some(Owner {
                provider: "apt".into(),
                package: "jq".into(),
                reference: None,
            }),
        );
        s.save(&p).unwrap();
        let l = State::load(&p).unwrap();
        assert_eq!(l.schema, 2);
        assert!(l.installed_by_stackr("nix"));
        assert!(l.installed_by_stackr("jq"));
        assert!(!l.installed_by_stackr("x"));
        assert_eq!(l.apps["nix"].how, InstallHow::Installed);
        assert_eq!(l.apps["nix"].owner, None);
        assert_eq!(l.apps["jq"].how, InstallHow::Adopted);
        assert_eq!(l.apps["jq"].owner.as_ref().unwrap().provider, "apt");
        let txt = std::fs::read_to_string(&p).unwrap();
        assert!(txt.contains("\"installed_by_stackr\": true"));
        assert!(txt.contains("\"how\": \"installed\""));
        assert!(txt.contains("\"how\": \"adopted\""));
        // no temp files left behind
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
    }

    #[test]
    fn migrates_schema_one_records_to_legacy_unknown() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        std::fs::write(
            &p,
            r#"{
  "schema": 1,
  "apps": {
    "nix": {
      "installed_by_stackr": true,
      "installed_at": "2026-01-01T00:00:00Z",
      "files": ["/tmp/nix"]
    }
  }
}
"#,
        )
        .unwrap();

        let state = State::load(&p).unwrap();

        assert_eq!(state.schema, 2);
        assert_eq!(state.apps["nix"].how, InstallHow::LegacyUnknown);
        assert_eq!(state.apps["nix"].owner, None);
        assert_eq!(state.apps["nix"].files, vec![PathBuf::from("/tmp/nix")]);
        assert!(state.apps["nix"].installed_by_stackr);
        assert!(state.has_ownership_claim("nix"));
        assert!(
            !state.installed_by_stackr("nix"),
            "legacy records need owner redetection before planner trust"
        );

        state.save(&p).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!(json["schema"], 2);
        assert_eq!(json["apps"]["nix"]["installed_by_stackr"], true);
        assert_eq!(json["apps"]["nix"]["how"], "legacy-unknown");
    }

    #[test]
    fn schema_two_loads_adopted_owner() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        std::fs::write(
            &p,
            r#"{
  "schema": 2,
  "apps": {
    "jq": {
      "installed_by_stackr": true,
      "installed_at": "2026-01-01T00:00:00Z",
      "how": "adopted",
      "owner": {
        "provider": "apt",
        "package": "jq",
        "ref": "1.7"
      }
    }
  }
}
"#,
        )
        .unwrap();

        let state = State::load(&p).unwrap();

        assert_eq!(state.apps["jq"].how, InstallHow::Adopted);
        assert_eq!(
            state.apps["jq"].owner,
            Some(Owner {
                provider: "apt".into(),
                package: "jq".into(),
                reference: Some("1.7".into()),
            })
        );
        assert!(state.installed_by_stackr("jq"));
    }

    #[test]
    fn newer_schema_is_a_safe_error_and_is_not_rewritten() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        let future = br#"{"schema":3,"apps":{"future":{"different":"shape"}}}"#;
        std::fs::write(&p, future).unwrap();

        let error = State::load(&p).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("state schema 3 is newer than supported schema 2"),
            "{error}"
        );
        assert_eq!(std::fs::read(&p).unwrap(), future);
    }

    #[test]
    fn corrupt_is_error() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("state.json");
        std::fs::write(&p, "{nope").unwrap();
        assert!(State::load(&p).is_err());
    }
}
