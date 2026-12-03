//! Agent skills (§11.2). Content lives in the repo `skills/` tree and is managed
//! via `npx skills` (see change 0024). The binary no longer embeds skill files.

use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

/// Bundled stackr skill package names (repo `skills/<name>/`).
pub const BUNDLED_NAMES: &[&str] = &[
    "stackr-app-improve",
    "stackr-create-issue",
    "stackr-migrate-apps",
    "stackr-new-app",
    "stackr-troubleshoot",
];

/// Names of stackr's own skills (stable list for docs/CLI).
pub fn names() -> Vec<String> {
    BUNDLED_NAMES.iter().map(|s| (*s).to_string()).collect()
}

/// Default Claude Code destination: `~/.claude/skills`.
pub fn default_target(home: &Path) -> PathBuf {
    home.join(".claude").join("skills")
}

/// Agents / Cursor shared skills dir: `~/.agents/skills` (same place `npx skills` uses).
pub fn agents_target(home: &Path) -> PathBuf {
    home.join(".agents").join("skills")
}

/// Former embed copy API. Skills are no longer inside the binary.
pub fn install(_target: &Path) -> Result<Vec<PathBuf>> {
    Err(Error::Other(
        "skills are no longer embedded in the stackr binary; use `stackr skills sync` \
         (npx skills + stackr.yml) once the skills manager is available"
            .into(),
    ))
}

/// Former dual-home embed install. See [`install`].
pub fn install_defaults(_home: &Path) -> Result<Vec<PathBuf>> {
    install(Path::new(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_list_the_five_stackr_skills() {
        assert_eq!(
            names(),
            vec![
                "stackr-app-improve",
                "stackr-create-issue",
                "stackr-migrate-apps",
                "stackr-new-app",
                "stackr-troubleshoot"
            ]
        );
    }

    #[test]
    fn install_no_longer_embeds_files() {
        let t = tempfile::tempdir().unwrap();
        let err = install(t.path()).unwrap_err().to_string();
        assert!(
            err.contains("no longer embedded"),
            "unexpected error: {err}"
        );
        assert!(!t.path().join("stackr-new-app/SKILL.md").exists());
    }

    #[test]
    fn install_defaults_also_refuses_embed() {
        let home = tempfile::tempdir().unwrap();
        assert!(install_defaults(home.path()).is_err());
    }
}
