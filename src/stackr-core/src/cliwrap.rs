//! Invoke the `stackr` CLI from packages (no prompts; prefer `--json` / `--yes`).

use crate::error::{Error, Result};
use serde_json::Value;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

/// Resolve the `stackr` binary: `STACKR_BIN`, else `stackr` on PATH.
pub fn stackr_bin() -> String {
    std::env::var("STACKR_BIN").unwrap_or_else(|_| "stackr".into())
}

/// Run `stackr` with `--dir` when `dir` is set, plus `args`. Captures stdout.
pub fn run(dir: Option<&Path>, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(stackr_bin());
    if let Some(d) = dir {
        cmd.arg("--dir").arg(d);
    }
    cmd.args(args);
    let out = cmd
        .output()
        .map_err(|e| Error::Other(format!("failed to run '{}': {e}", stackr_bin())))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(Error::Other(format!(
            "stackr {} failed ({}): {}",
            args.join(" "),
            out.status,
            stderr.trim()
        )));
    }
    String::from_utf8(out.stdout).map_err(|e| Error::Other(format!("stdout not utf8: {e}")))
}

/// Like [`run`], then parse stdout as JSON.
pub fn run_json(dir: Option<&Path>, args: &[&str]) -> Result<Value> {
    let mut full = vec!["--json"];
    full.extend_from_slice(args);
    let text = run(dir, &full)?;
    serde_json::from_str(text.trim())
        .map_err(|e| Error::Other(format!("invalid JSON from stackr: {e}")))
}

/// Convenience: `stackr --json list`.
pub fn list_apps(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["list"])
}

/// Convenience: `stackr --json info <id>`.
pub fn info_app(dir: Option<&Path>, id: impl AsRef<OsStr>) -> Result<Value> {
    let id = id.as_ref().to_string_lossy();
    run_json(dir, &["info", id.as_ref()])
}

/// `stackr --json doctor` (read-only).
pub fn doctor(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["doctor"])
}

/// `stackr --json check` (optional app ids).
pub fn check(dir: Option<&Path>, ids: &[&str]) -> Result<Value> {
    let mut args = vec!["check"];
    args.extend_from_slice(ids);
    run_json(dir, &args)
}

/// `stackr --json status` (optional app ids).
pub fn status(dir: Option<&Path>, ids: &[&str]) -> Result<Value> {
    let mut args = vec!["status"];
    args.extend_from_slice(ids);
    run_json(dir, &args)
}

/// `stackr --json skills list` (desired packages + notes).
pub fn skills_list(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["skills", "list"])
}

/// `stackr --json --yes skills sync` (reconcile config → npx).
pub fn skills_sync(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["--yes", "skills", "sync"])
}

/// `stackr --json --yes skills add <package>`.
pub fn skills_add(dir: Option<&Path>, package: &str) -> Result<Value> {
    run_json(dir, &["--yes", "skills", "add", package])
}

/// `stackr --json --yes skills remove <package>`.
pub fn skills_remove(dir: Option<&Path>, package: &str) -> Result<Value> {
    run_json(dir, &["--yes", "skills", "remove", package])
}

/// `stackr --json --yes skills update [names…]`.
pub fn skills_update(dir: Option<&Path>, names: &[&str]) -> Result<Value> {
    let mut args = vec!["--yes", "skills", "update"];
    args.extend_from_slice(names);
    run_json(dir, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stackr_bin_default() {
        // Don't assert PATH contents; just that the helper returns something.
        assert!(!stackr_bin().is_empty());
    }
}
