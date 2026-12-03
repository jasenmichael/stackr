//! Bundled agent skills (§11.2), embedded in the binary.

use crate::error::{IoContext, Result};
use crate::fsutil::write_atomic;
use include_dir::{Dir, include_dir};
use std::path::{Path, PathBuf};

static SKILLS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/skills");

/// Names of the bundled skills.
pub fn names() -> Vec<String> {
    let mut v: Vec<String> = SKILLS
        .dirs()
        .filter_map(|d| {
            d.path()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .collect();
    v.sort();
    v
}

/// Default Claude Code destination: `~/.claude/skills`.
pub fn default_target(home: &Path) -> PathBuf {
    home.join(".claude").join("skills")
}

/// Agents / Cursor shared skills dir: `~/.agents/skills` (same place `npx skills` uses).
pub fn agents_target(home: &Path) -> PathBuf {
    home.join(".agents").join("skills")
}

fn write_dir(d: &Dir<'_>, dest_root: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for f in d.files() {
        let dest = dest_root.join(f.path());
        write_atomic(&dest, f.contents())?;
        out.push(dest);
    }
    for sub in d.dirs() {
        write_dir(sub, dest_root, out)?;
    }
    Ok(())
}

/// Copy every bundled skill into `target/<skill>/…` (overwriting older copies).
pub fn install(target: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(target).at(target)?;
    let mut out = Vec::new();
    write_dir(&SKILLS, target, &mut out)?;
    Ok(out)
}

/// Install into Claude skills **and** `~/.agents/skills` (both default homes).
///
/// When `extra` is set (explicit `--dir`), only that directory is written.
pub fn install_defaults(home: &Path) -> Result<Vec<PathBuf>> {
    let mut out = install(&default_target(home))?;
    out.extend(install(&agents_target(home))?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn installs_both_skills() {
        let t = tempfile::tempdir().unwrap();
        let files = super::install(t.path()).unwrap();
        assert_eq!(
            super::names(),
            vec![
                "stackr-app-improve",
                "stackr-create-issue",
                "stackr-migrate-apps",
                "stackr-new-app",
                "stackr-troubleshoot"
            ]
        );
        assert!(t.path().join("stackr-new-app/SKILL.md").exists());
        assert!(t.path().join("stackr-create-issue/SKILL.md").exists());
        assert!(t.path().join("stackr-migrate-apps/SKILL.md").exists());
        assert!(t.path().join("stackr-troubleshoot/SKILL.md").exists());
        assert!(files.len() >= 5);
        let s = std::fs::read_to_string(t.path().join("stackr-new-app/SKILL.md")).unwrap();
        assert!(s.starts_with("---\nname: stackr-new-app\n"));
    }

    #[test]
    fn install_defaults_writes_claude_and_agents() {
        let home = tempfile::tempdir().unwrap();
        let files = super::install_defaults(home.path()).unwrap();
        assert!(
            home.path()
                .join(".claude/skills/stackr-new-app/SKILL.md")
                .exists()
        );
        assert!(
            home.path()
                .join(".agents/skills/stackr-troubleshoot/SKILL.md")
                .exists()
        );
        assert!(files.len() >= 10);
    }
}
