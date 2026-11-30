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

/// Default destination: `~/.claude/skills`.
pub fn default_target(home: &Path) -> PathBuf {
    home.join(".claude").join("skills")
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

#[cfg(test)]
mod tests {
    #[test]
    fn installs_both_skills() {
        let t = tempfile::tempdir().unwrap();
        let files = super::install(t.path()).unwrap();
        assert_eq!(super::names(), vec!["stackr-app-improve", "stackr-new-app"]);
        assert!(t.path().join("stackr-new-app/SKILL.md").exists());
        assert!(files.len() >= 2);
        let s = std::fs::read_to_string(t.path().join("stackr-new-app/SKILL.md")).unwrap();
        assert!(s.starts_with("---\nname: stackr-new-app\n"));
    }
}
