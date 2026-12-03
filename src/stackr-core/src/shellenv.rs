//! The shell files stackr manages: `$STACKR_DIR/env.sh` (POSIX) and `env.fish` (fish).
//!
//! Apps declare the lines they need in new shells (`env:`, plus the implicit
//! lines from typed sources). stackr writes the lines of the apps it installed
//! into `env.sh`, dependencies first, and sources that file from shell rc files
//! with a single guarded line. Fish gets `env.fish`, which imports exports from
//! `env.sh` via bash (no bass plugin). Recipes never edit rc files themselves.

use crate::error::{IoContext, Result};
use std::path::{Path, PathBuf};

/// POSIX env file name inside the stackr dir.
pub const FILE: &str = "env.sh";
/// Fish companion that loads [`FILE`] through bash.
pub const FISH_FILE: &str = "env.fish";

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

/// Fish file that sources POSIX `env.sh` via bash and imports new exports.
///
/// `env_sh` is the path fish should pass to bash (`$HOME/...` when under home).
pub fn render_fish(env_sh: &str) -> String {
    // bash dumps name=value for vars that appear only after sourcing env.sh.
    // fish then `set -gx` each one. PATH is split on ':' into a fish list.
    format!(
        r#"# Managed by stackr: loads env.sh via bash and imports new exports. Don't edit.
if not set -q __stackr_env
  set -g __stackr_env 1
  set -l __stackr_env_sh "{env_sh}"
  if test -f $__stackr_env_sh
    set -l __stackr_dump (
      bash -c '
        before=$(export -p)
        set -a
        # shellcheck disable=SC1090
        . "$1" >/dev/null 2>&1 || true
        after=$(export -p)
        printf "%s\n" "$after" | while IFS= read -r line; do
          case "$line" in
            declare\ -x\ *=*) ;;
            *) continue ;;
          esac
          printf "%s\n" "$before" | grep -Fxq -- "$line" && continue
          printf "%s\n" "$line"
        done
      ' bash $__stackr_env_sh
    )
    for __stackr_line in $__stackr_dump
      # declare -x NAME="value"  or declare -x NAME="a:b"
      set -l __stackr_rest (string replace -r '^declare -x ' '' -- $__stackr_line)
      set -l __stackr_name (string split -m 1 = -- $__stackr_rest)[1]
      set -l __stackr_val (string split -m 1 = -- $__stackr_rest)[2]
      set -l __stackr_val (string trim -c \"\" -- $__stackr_val)
      if test $__stackr_name = PATH
        set -gx PATH (string split : -- $__stackr_val)
      else if test -n $__stackr_name
        set -gx $__stackr_name $__stackr_val
      end
    end
  end
end
"#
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

/// Fish config line that sources `env.fish`.
pub fn fish_rc_line(env_fish: &Path, home: &Path) -> String {
    let p = match env_fish.strip_prefix(home) {
        Ok(rel) => format!("$HOME/{}", rel.display()),
        Err(_) => env_fish.display().to_string(),
    };
    format!("test -f \"{p}\"; and source \"{p}\" {MARKER}")
}

/// Path text for embedding in fish/bash when referring to env.sh under home.
fn home_rel_or_abs(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rel) => format!("$HOME/{}", rel.display()),
        Err(_) => path.display().to_string(),
    }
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

fn ensure_line(path: &Path, line: &str) -> Result<bool> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    if text.lines().any(|l| l.trim() == line) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    let sep = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .at(path)?;
    use std::io::Write;
    write!(f, "{sep}\n{line}\n").at(path)?;
    Ok(true)
}

/// Write `env.sh` / `env.fish` (only when changed) and make sure rc files source them.
/// Returns whether anything was written.
pub fn write(stackr_dir: &Path, home: &Path, content: &str) -> Result<bool> {
    let file = stackr_dir.join(FILE);
    let fish_file = stackr_dir.join(FISH_FILE);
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
        if fish_file.exists() {
            std::fs::remove_file(&fish_file).at(&fish_file)?;
            changed = true;
        }
        return Ok(changed);
    }

    let env_sh_ref = home_rel_or_abs(&file, home);
    let fish_content = render_fish(&env_sh_ref);
    let fish_current = std::fs::read_to_string(&fish_file).unwrap_or_default();
    if fish_current != fish_content {
        crate::fsutil::write_atomic(&fish_file, fish_content.as_bytes())?;
        changed = true;
    }

    let line = rc_line(&file, home);
    for rc in rc_files(home) {
        if ensure_line(&rc, &line)? {
            changed = true;
        }
    }

    let fish_line = fish_rc_line(&fish_file, home);
    let fish_rc = home.join(".config/fish/config.fish");
    if ensure_line(&fish_rc, &fish_line)? {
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
    fn render_fish_points_at_env_sh() {
        let s = render_fish("$HOME/.stackr/env.sh");
        assert!(
            s.contains("__stackr_env_sh \"$HOME/.stackr/env.sh\"")
                || s.contains("$HOME/.stackr/env.sh"),
            "{s}"
        );
        assert!(s.contains("set -g __stackr_env 1"), "{s}");
        assert!(s.contains("set -gx PATH"), "{s}");
    }

    #[test]
    fn write_adds_posix_and_fish_rc_and_removes_empty() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let dir = home.join(".stackr");
        std::fs::write(home.join(".zshrc"), "x=1").unwrap();
        let c = render(&[("a".into(), vec!["export FOO=hi".into()])]);
        assert!(write(&dir, home, &c).unwrap());
        assert!(!write(&dir, home, &c).unwrap(), "idempotent");
        let line = "if [ -f \"$HOME/.stackr/env.sh\" ]; then . \"$HOME/.stackr/env.sh\"; fi # added by stackr";
        for f in [".bashrc", ".profile", ".zshrc"] {
            let s = std::fs::read_to_string(home.join(f)).unwrap();
            assert_eq!(s.matches(line).count(), 1, "{f}: {s}");
        }
        assert!(!home.join(".bash_profile").exists());
        assert!(dir.join(FISH_FILE).is_file());
        let fish_line = "test -f \"$HOME/.stackr/env.fish\"; and source \"$HOME/.stackr/env.fish\" # added by stackr";
        let fish_rc = std::fs::read_to_string(home.join(".config/fish/config.fish")).unwrap();
        assert_eq!(fish_rc.matches(fish_line).count(), 1, "{fish_rc}");
        assert!(write(&dir, home, "").unwrap());
        assert!(!dir.join(FILE).exists());
        assert!(!dir.join(FISH_FILE).exists());
    }
}
