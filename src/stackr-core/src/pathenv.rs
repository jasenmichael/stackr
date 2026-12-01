//! Fresh-shell PATH refresh (§6.3).

use crate::runner::{self, Env};
use std::path::Path;
use std::time::Duration;

/// Marker around the printed PATH.
pub const MARKER: &str = "__STACKR_PATH__";

/// Extract the PATH between markers from noisy shell output.
pub fn extract_marked(output: &str) -> Option<String> {
    let start = output.find(MARKER)? + MARKER.len();
    let rest = &output[start..];
    let end = rest.find(MARKER)?;
    let v = &rest[..end];
    if v.trim().is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

/// Remove duplicate and empty entries, keeping first occurrence order.
pub fn dedupe(path: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    path.split(':')
        .filter(|p| !p.is_empty() && seen.insert(*p))
        .collect::<Vec<_>>()
        .join(":")
}

/// The program and args that print PATH from a login + interactive shell.
pub fn refresh_invocation(shell: Option<&str>) -> (String, Vec<String>) {
    let posix = format!("printf \"{MARKER}%s{MARKER}\" \"$PATH\"");
    let shell = shell.filter(|s| !s.is_empty());
    let base = shell
        .and_then(|s| Path::new(s).file_name())
        .map(|s| s.to_string_lossy().into_owned());
    match (shell, base.as_deref()) {
        (Some(s), Some("fish")) => (
            s.to_string(),
            vec![
                "-lic".into(),
                format!("printf \"{MARKER}%s{MARKER}\" (string join : $PATH)"),
            ],
        ),
        (Some(s), Some("bash" | "zsh" | "sh" | "dash" | "ksh" | "mksh")) => {
            (s.to_string(), vec!["-lic".into(), posix])
        }
        _ => ("bash".into(), vec!["-lic".into(), posix]),
    }
}

/// Result of a refresh attempt.
#[derive(Debug, Clone, PartialEq)]
pub enum Refresh {
    /// New PATH (deduplicated).
    Path(String),
    /// Kept the old PATH; reason.
    Failed(String),
}

/// System dirs only. Login rc / `env.sh` add the rest.
///
/// Must not inherit the caller's PATH — gui, webui, and a random terminal would
/// otherwise disagree on `doctor` / `list` (e.g. `~/.bun/bin` only in one process).
pub fn baseline_path() -> String {
    if cfg!(windows) {
        std::env::var("Path").unwrap_or_else(|_| std::env::var("PATH").unwrap_or_default())
    } else {
        "/usr/local/bin:/usr/bin:/bin".into()
    }
}

/// Start `$SHELL -lic` and read the PATH it ends up with.
///
/// The child starts from [`baseline_path`], not `current.path`, so probes are
/// stable across front ends. `current.vars` (e.g. test `HOME`) still apply.
pub fn fresh_shell_path(shell: Option<&str>, current: &Env, timeout: Duration) -> Refresh {
    let (prog, args) = refresh_invocation(shell);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    let env = Env {
        path: baseline_path(),
        vars: current.vars.clone(),
    };
    match runner::capture(&prog, &argv, None, &env, Some(timeout)) {
        Err(e) => Refresh::Failed(format!("PATH refresh: could not start {prog}: {e}")),
        Ok(c) if c.timed_out => Refresh::Failed(format!(
            "PATH refresh: {prog} timed out after {}s",
            timeout.as_secs()
        )),
        Ok(c) => match extract_marked(&c.stdout) {
            Some(p) => Refresh::Path(dedupe(&p)),
            None => Refresh::Failed(format!("PATH refresh: {prog} printed no PATH markers")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_from_noise() {
        let out = format!("Welcome!\nbanner {MARKER}/a:/b{MARKER} trailing\n");
        assert_eq!(extract_marked(&out).as_deref(), Some("/a:/b"));
        assert_eq!(extract_marked("no markers"), None);
        assert_eq!(extract_marked(&format!("{MARKER}/a")), None);
        assert_eq!(extract_marked(&format!("{MARKER}{MARKER}")), None);
    }

    #[test]
    fn dedupes_keeping_order() {
        assert_eq!(dedupe("/a:/b::/a:/c:/b"), "/a:/b:/c");
    }

    #[test]
    fn invocation_per_shell() {
        assert_eq!(refresh_invocation(Some("/usr/bin/zsh")).0, "/usr/bin/zsh");
        assert!(refresh_invocation(Some("/usr/bin/fish")).1[1].contains("string join"));
        assert_eq!(refresh_invocation(Some("/usr/bin/nu")).0, "bash");
        assert_eq!(refresh_invocation(None).0, "bash");
    }

    #[test]
    fn refresh_reads_rc_file() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(
            home.path().join(".bash_profile"),
            "echo noisy banner\nexport PATH=\"$HOME/fresh-bin:$PATH\"\n",
        )
        .unwrap();
        let env = Env {
            path: std::env::var("PATH").unwrap_or_default(),
            vars: vec![("HOME".into(), home.path().display().to_string())],
        };
        match fresh_shell_path(Some("bash"), &env, Duration::from_secs(20)) {
            Refresh::Path(p) => assert!(p.contains("fresh-bin"), "{p}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn refresh_ignores_caller_path_pollution() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(".bash_profile"), "true\n").unwrap();
        let leak = home.path().join("should-not-leak");
        std::fs::create_dir_all(&leak).unwrap();
        let env = Env {
            // Contaminated like a GUI/agent session that already had extra bins.
            path: format!("{}:/usr/bin:/bin", leak.display()),
            vars: vec![("HOME".into(), home.path().display().to_string())],
        };
        match fresh_shell_path(Some("bash"), &env, Duration::from_secs(20)) {
            Refresh::Path(p) => {
                assert!(
                    !p.split(':').any(|e| e == leak.to_string_lossy()),
                    "caller PATH leaked into refresh: {p}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn refresh_failure_keeps_going() {
        let env = Env {
            path: std::env::var("PATH").unwrap_or_default(),
            vars: vec![],
        };
        assert!(matches!(
            fresh_shell_path(Some("/nonexistent/bash"), &env, Duration::from_secs(2)),
            Refresh::Failed(_)
        ));
    }
}
