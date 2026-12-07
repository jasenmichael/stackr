//! The one shell file stackr manages: `$STACKR_DIR/env.sh`.
//!
//! Apps declare the lines they need in new shells (`env:`, plus the implicit
//! `devbox global shellenv` line of `source: devbox`). stackr writes the lines of the
//! apps it installed into `env.sh`, dependencies first, and sources that file from the
//! shell rc files with a single guarded line. Recipes never edit rc files themselves.

use crate::error::{IoContext, Result};
use std::path::{Path, PathBuf};

/// File name inside the stackr dir.
pub const FILE: &str = "env.sh";

/// Marker on the line stackr adds to rc files.
const MARKER: &str = "# added by stackr";

/// Render `env.sh` from `(app id, lines)` pairs, in order. Identical lines are kept
/// once (first wins). The body runs once per shell even when several rc files source it.
pub fn render(apps: &[(String, Vec<String>)]) -> String {
    let mut seen = std::collections::BTreeSet::new();
    let mut body = String::new();
    for (id, lines) in apps {
        let fresh: Vec<&String> = lines.iter().filter(|l| seen.insert(l.as_str())).collect();
        if fresh.is_empty() {
            continue;
        }
        body.push_str(&format!("  # {id}\n"));
        for l in fresh {
            for part in l.lines() {
                body.push_str(&format!("  {part}\n"));
            }
        }
    }
    if body.is_empty() {
        return String::new();
    }
    format!(
        "# Managed by stackr: shell setup for the apps it installed. Rewritten on every\n\
         # install/uninstall; don't edit. Sourced from your shell rc files.\n\
         if [ -z \"${{__stackr_env:-}}\" ]; then\n  __stackr_env=1\n{body}fi\n"
    )
}

/// The rc line that sources `env.sh` (`$HOME`-relative when it lives under home, so a
/// home directory mounted elsewhere keeps working).
pub fn rc_line(env_file: &Path, home: &Path) -> String {
    let p = match env_file.strip_prefix(home) {
        Ok(rel) => format!("$HOME/{}", rel.display()),
        Err(_) => env_file.display().to_string(),
    };
    format!("if [ -f \"{p}\" ]; then . \"{p}\"; fi {MARKER}")
}

/// rc files that get the source line: `~/.bashrc` and `~/.profile` always (Debian's
/// `.bashrc` returns early in non-interactive shells), `~/.bash_profile` and `~/.zshrc`
/// when they exist.
fn rc_files(home: &Path) -> Vec<PathBuf> {
    let mut v = vec![home.join(".bashrc"), home.join(".profile")];
    for f in [".bash_profile", ".zshrc"] {
        let p = home.join(f);
        if p.exists() {
            v.push(p);
        }
    }
    v
}

/// Write `env.sh` (only when it changed) and, if it has content, make sure every rc
/// file sources it. Returns whether anything was written.
pub fn write(stackr_dir: &Path, home: &Path, content: &str) -> Result<bool> {
    let file = stackr_dir.join(FILE);
    let current = std::fs::read_to_string(&file).unwrap_or_default();
    let mut changed = false;
    if current != content {
        if content.is_empty() {
            if file.exists() {
                std::fs::remove_file(&file).at(&file)?;
            }
        } else {
            std::fs::create_dir_all(stackr_dir).at(stackr_dir)?;
            crate::fsutil::write_atomic(&file, content.as_bytes())?;
        }
        changed = true;
    }
    if content.is_empty() {
        return Ok(changed);
    }
    let line = rc_line(&file, home);
    for rc in rc_files(home) {
        let text = std::fs::read_to_string(&rc).unwrap_or_default();
        if text.lines().any(|l| l.trim() == line) {
            continue;
        }
        let sep = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&rc)
            .at(&rc)?;
        use std::io::Write;
        write!(f, "{sep}\n{line}\n").at(&rc)?;
        changed = true;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_dedups_and_guards() {
        let s = render(&[
            ("nix".into(), vec!["a".into()]),
            ("jq".into(), vec!["d".into()]),
            ("yq".into(), vec!["d".into()]),
            ("node".into(), vec!["p1\np2".into()]),
        ]);
        assert_eq!(s.matches("  d\n").count(), 1, "{s}");
        assert!(!s.contains("# yq"), "{s}");
        assert!(s.find("  a\n") < s.find("  d\n"));
        assert!(s.contains("  p1\n  p2\n"));
        assert!(s.contains("if [ -z \"${__stackr_env:-}\" ]; then"));
        assert_eq!(render(&[("x".into(), vec![])]), "");
    }

    #[test]
    fn write_adds_one_rc_line_per_file_and_removes_empty() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let dir = home.join(".stackr");
        std::fs::write(home.join(".zshrc"), "x=1").unwrap();
        let c = render(&[("a".into(), vec!["echo hi".into()])]);
        assert!(write(&dir, home, &c).unwrap());
        assert!(!write(&dir, home, &c).unwrap(), "idempotent");
        let line = "if [ -f \"$HOME/.stackr/env.sh\" ]; then . \"$HOME/.stackr/env.sh\"; fi # added by stackr";
        for f in [".bashrc", ".profile", ".zshrc"] {
            let s = std::fs::read_to_string(home.join(f)).unwrap();
            assert_eq!(s.matches(line).count(), 1, "{f}: {s}");
        }
        assert!(!home.join(".bash_profile").exists());
        assert!(write(&dir, home, "").unwrap());
        assert!(!dir.join(FILE).exists());
    }
}
