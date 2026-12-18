//! Invoke the `stackr` CLI from packages (no prompts; prefer `--json` / `--yes` / `--dry-run`).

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
    run_status(dir, args, &[0]).map(|(_, out)| out)
}

/// Like [`run`], but treats any exit code in `ok_statuses` as success (stdout still returned).
pub fn run_status(dir: Option<&Path>, args: &[&str], ok_statuses: &[i32]) -> Result<(i32, String)> {
    let mut cmd = Command::new(stackr_bin());
    if let Some(d) = dir {
        cmd.arg("--dir").arg(d);
    }
    cmd.args(args);
    let out = cmd
        .output()
        .map_err(|e| Error::Other(format!("failed to run '{}': {e}", stackr_bin())))?;
    let code = out.status.code().unwrap_or(1);
    if !ok_statuses.contains(&code) {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(Error::Other(format!(
            "stackr {} failed ({}): {}",
            args.join(" "),
            out.status,
            stderr.trim()
        )));
    }
    let stdout =
        String::from_utf8(out.stdout).map_err(|e| Error::Other(format!("stdout not utf8: {e}")))?;
    Ok((code, stdout))
}

/// Like [`run`], then parse stdout as JSON. Prepends `--json`.
pub fn run_json(dir: Option<&Path>, args: &[&str]) -> Result<Value> {
    run_json_status(dir, args, &[0])
}

/// Like [`run_json`], accepting extra process exit codes (e.g. validate failures).
pub fn run_json_status(dir: Option<&Path>, args: &[&str], ok_statuses: &[i32]) -> Result<Value> {
    let mut full = Vec::with_capacity(args.len() + 1);
    full.push("--json");
    full.extend_from_slice(args);
    let (_, text) = run_status(dir, &full, ok_statuses)?;
    serde_json::from_str(text.trim())
        .map_err(|e| Error::Other(format!("invalid JSON from stackr: {e}")))
}

fn with_flags(yes: bool, dry_run: bool, rest: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    if dry_run {
        out.push("--dry-run".into());
    }
    if yes {
        out.push("--yes".into());
    }
    out.extend(rest.iter().map(|s| (*s).to_string()));
    out
}

fn run_json_owned(
    dir: Option<&Path>,
    yes: bool,
    dry_run: bool,
    rest: Vec<String>,
) -> Result<Value> {
    let mut owned = with_flags(yes, dry_run, &[]);
    owned.extend(rest);
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    run_json(dir, &refs)
}

pub fn list_apps(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["list"])
}

pub fn info_app(dir: Option<&Path>, id: impl AsRef<OsStr>) -> Result<Value> {
    let id = id.as_ref().to_string_lossy();
    run_json(dir, &["info", id.as_ref()])
}

pub fn doctor(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["doctor"])
}

pub fn check(dir: Option<&Path>, ids: &[&str]) -> Result<Value> {
    let mut args = vec!["check"];
    args.extend_from_slice(ids);
    run_json(dir, &args)
}

/// AppStatus JSON (same as `stackr --json list`). Optional `ids` filters the array.
pub fn status(dir: Option<&Path>, ids: &[&str]) -> Result<Value> {
    let v = list_apps(dir)?;
    if ids.is_empty() {
        return Ok(v);
    }
    let Some(arr) = v.as_array() else {
        return Ok(v);
    };
    let filtered: Vec<Value> = arr
        .iter()
        .filter(|row| {
            row.get("id")
                .and_then(|x| x.as_str())
                .is_some_and(|id| ids.contains(&id))
        })
        .cloned()
        .collect();
    Ok(Value::Array(filtered))
}

pub fn skills_list(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["skills", "list"])
}

pub fn skills_sync(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["--yes", "skills", "sync"])
}

pub fn skills_add(dir: Option<&Path>, package: &str) -> Result<Value> {
    run_json(dir, &["--yes", "skills", "add", package])
}

pub fn skills_remove(dir: Option<&Path>, package: &str) -> Result<Value> {
    run_json(dir, &["--yes", "skills", "remove", package])
}

pub fn skills_update(dir: Option<&Path>, names: &[&str]) -> Result<Value> {
    let mut args = vec!["--yes", "skills", "update"];
    args.extend_from_slice(names);
    run_json(dir, &args)
}

pub fn plan(dir: Option<&Path>, action: &str, ids: &[&str], extra: &[&str]) -> Result<Value> {
    let mut rest: Vec<String> = Vec::new();
    rest.push(action.into());
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    rest.extend(extra.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, false, true, rest)
}

pub fn install(
    dir: Option<&Path>,
    ids: &[&str],
    force: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["install".to_string()];
    if force {
        rest.push("--force".into());
    }
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn update(
    dir: Option<&Path>,
    ids: &[&str],
    ignore_pin: bool,
    refresh: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["update".to_string()];
    if ignore_pin {
        rest.push("--ignore-pin".into());
    }
    if refresh {
        rest.push("--refresh".into());
    }
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn uninstall(
    dir: Option<&Path>,
    ids: &[&str],
    purge: bool,
    cascade: bool,
    force: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["uninstall".to_string()];
    if purge {
        rest.push("--purge".into());
    }
    if cascade {
        rest.push("--cascade".into());
    }
    if force {
        rest.push("--force".into());
    }
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn enable(
    dir: Option<&Path>,
    ids: &[&str],
    install_now: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["enable".to_string()];
    if install_now {
        rest.push("--install".into());
    }
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

#[allow(clippy::too_many_arguments)]
pub fn disable(
    dir: Option<&Path>,
    ids: &[&str],
    uninstall_now: bool,
    purge: bool,
    cascade: bool,
    force: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["disable".to_string()];
    if uninstall_now {
        rest.push("--uninstall".into());
    }
    if purge {
        rest.push("--purge".into());
    }
    if cascade {
        rest.push("--cascade".into());
    }
    if force {
        rest.push("--force".into());
    }
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn host_scan(dir: Option<&Path>, dry_run: bool) -> Result<Value> {
    run_json_owned(dir, false, dry_run, vec!["host".into(), "scan".into()])
}

pub fn cache_status(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["cache", "status"])
}

pub fn init(dir: Option<&Path>, bootstrap: &[&str], yes: bool, dry_run: bool) -> Result<Value> {
    let mut rest = vec!["init".to_string()];
    if !bootstrap.is_empty() {
        rest.push("--bootstrap".into());
        rest.push(bootstrap.join(","));
    }
    run_json_owned(dir, yes, dry_run, rest)
}

#[allow(clippy::too_many_arguments)]
pub fn override_app(
    dir: Option<&Path>,
    id: &str,
    mode: &str,
    provider: Option<&str>,
    path: Option<&str>,
    reason: Option<&str>,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec![
        "override".to_string(),
        id.to_string(),
        "--mode".into(),
        mode.to_string(),
    ];
    if let Some(p) = provider {
        rest.push("--provider".into());
        rest.push(p.into());
    }
    if let Some(p) = path {
        rest.push("--path".into());
        rest.push(p.into());
    }
    if let Some(r) = reason {
        rest.push("--reason".into());
        rest.push(r.into());
    }
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn adopt(
    dir: Option<&Path>,
    ids: &[&str],
    reinstall: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["adopt".to_string()];
    if reinstall {
        rest.push("--reinstall".into());
    }
    rest.extend(ids.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

/// Desired-state package names from `stackr.yml` `packages:`.
pub fn packages_list(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["packages", "list"])
}

/// Add or remove one `packages:` entry (surgical `stackr.yml` edit; no install).
pub fn packages_edit(
    dir: Option<&Path>,
    op: &str,
    name: &str,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    if !matches!(op, "add" | "remove") {
        return Err(Error::Other(format!(
            "packages op must be add|remove, got {op}"
        )));
    }
    run_json_owned(
        dir,
        yes,
        dry_run,
        vec!["packages".into(), op.into(), name.into()],
    )
}

/// Show (empty `order`) or set `providers.prefer`.
pub fn providers_prefer(
    dir: Option<&Path>,
    order: &[&str],
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["providers".to_string(), "prefer".into()];
    rest.extend(order.iter().map(|s| (*s).to_string()));
    if order.is_empty() {
        return run_json_owned(dir, false, false, rest);
    }
    run_json_owned(dir, yes, dry_run, rest)
}

/// Search host/portable package managers and custom recipes.
pub fn search(dir: Option<&Path>, query: &str) -> Result<Value> {
    run_json(dir, &["search", query])
}

/// Install one package via preferred PMs (no recipe).
pub fn install_package(
    dir: Option<&Path>,
    name: &str,
    provider: Option<&str>,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["install-package".to_string(), name.into()];
    if let Some(p) = provider {
        rest.push("--provider".into());
        rest.push(p.into());
    }
    run_json_owned(dir, yes, dry_run, rest)
}

/// Install every desired-state package from `packages:`.
pub fn apply(dir: Option<&Path>, yes: bool, dry_run: bool) -> Result<Value> {
    run_json_owned(dir, yes, dry_run, vec!["apply".into()])
}

pub fn stacks_list(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["stack", "list"])
}

#[allow(clippy::too_many_arguments)]
pub fn stacks_add(
    dir: Option<&Path>,
    source: &str,
    git_ref: Option<&str>,
    subdir: Option<&str>,
    name: Option<&str>,
    enable: Option<&str>,
    install_now: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["stack".to_string(), "add".into(), source.into()];
    if let Some(r) = git_ref {
        rest.push("--ref".into());
        rest.push(r.into());
    }
    if let Some(s) = subdir {
        rest.push("--subdir".into());
        rest.push(s.into());
    }
    if let Some(n) = name {
        rest.push("--name".into());
        rest.push(n.into());
    }
    if let Some(e) = enable {
        rest.push("--enable".into());
        rest.push(e.into());
    }
    if install_now {
        rest.push("--install".into());
    }
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn stacks_sync(dir: Option<&Path>, names: &[&str], yes: bool, dry_run: bool) -> Result<Value> {
    let mut rest = vec!["stack".to_string(), "sync".into()];
    rest.extend(names.iter().map(|s| (*s).to_string()));
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn stacks_remove(
    dir: Option<&Path>,
    name: &str,
    purge_files: bool,
    yes: bool,
    dry_run: bool,
) -> Result<Value> {
    let mut rest = vec!["stack".to_string(), "remove".into(), name.into()];
    if purge_files {
        rest.push("--purge-files".into());
    }
    run_json_owned(dir, yes, dry_run, rest)
}

pub fn schema(dir: Option<&Path>) -> Result<Value> {
    run_json(dir, &["schema"])
}

pub fn app_validate(dir: Option<&Path>, ids: &[&str]) -> Result<Value> {
    let mut args = vec!["app", "validate"];
    args.extend_from_slice(ids);
    run_json_status(dir, &args, &[0, 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stackr_bin_default() {
        assert!(!stackr_bin().is_empty());
    }

    #[test]
    fn with_flags_order() {
        let v = with_flags(true, true, &["install", "jq"]);
        assert_eq!(v, vec!["--dry-run", "--yes", "install", "jq"]);
    }
}

/// Shared MCP tool catalog and dispatch for `stackr-mcp` and `stackr-mcp-server`.
pub mod mcp_tools {

    use crate::error::{Error, Result};
    use serde_json::{Value, json};
    use std::path::Path;

    /// How mutating MCP tools decide whether to pass `--yes`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MutatePolicy {
        /// stdio MCP: apply only when tool args include `"yes": true`.
        RequireExplicitYes,
        /// HTTP MCP after bearer auth: pass `--yes` unless `dry_run: true`.
        Trusted,
    }

    fn tool(name: &str, description: &str, input_schema: Value) -> Value {
        json!({"name": name, "description": description, "inputSchema": input_schema})
    }

    fn mutate_ids_schema(extra: &[(&str, &str)]) -> Value {
        let mut props = json!({
            "ids": { "type": "array", "items": { "type": "string" } },
            "yes": { "type": "boolean", "description": "Required for stdio MCP to apply; HTTP auth implies yes" },
            "dry_run": { "type": "boolean", "description": "Print plan only (no changes)" }
        });
        if let Some(obj) = props.as_object_mut() {
            for (key, desc) in extra {
                obj.insert(
                    (*key).into(),
                    json!({ "type": "boolean", "description": desc }),
                );
            }
        }
        json!({ "type": "object", "properties": props })
    }

    /// MCP `tools/list` entries.
    pub fn tools_list() -> Vec<Value> {
        vec![
            tool(
                "list_apps",
                "List stackr apps (stackr --json list)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "info_app",
                "Show one app (stackr --json info <id>)",
                json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
            ),
            tool(
                "doctor",
                "Run stackr doctor (read-only JSON issues)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "check",
                "Check installed vs latest (stackr --json check [ids…])",
                json!({ "type": "object", "properties": { "ids": { "type": "array", "items": { "type": "string" } } } }),
            ),
            tool(
                "status",
                "Installed/enabled AppStatus JSON (same as list; optional ids filter)",
                json!({ "type": "object", "properties": { "ids": { "type": "array", "items": { "type": "string" } } } }),
            ),
            tool(
                "plan",
                "Dry-run plan for install/update/uninstall/enable/disable (always --dry-run)",
                json!({
                    "type": "object",
                    "properties": {
                        "action": { "type": "string", "enum": ["install", "update", "uninstall", "enable", "disable"] },
                        "ids": { "type": "array", "items": { "type": "string" } },
                        "force": { "type": "boolean" },
                        "purge": { "type": "boolean" },
                        "cascade": { "type": "boolean" },
                        "install": { "type": "boolean" },
                        "uninstall": { "type": "boolean" },
                        "ignore_pin": { "type": "boolean" },
                        "refresh": { "type": "boolean" }
                    },
                    "required": ["action"]
                }),
            ),
            tool(
                "install",
                "Install apps (mutate; stdio needs yes:true; HTTP uses bearer auth)",
                mutate_ids_schema(&[("force", "Reinstall even if already installed")]),
            ),
            tool(
                "update",
                "Update apps (mutate; stdio needs yes:true)",
                mutate_ids_schema(&[
                    ("ignore_pin", "Update pinned apps too"),
                    ("refresh", "Ignore the check cache"),
                ]),
            ),
            tool(
                "uninstall",
                "Uninstall apps (mutate; stdio needs yes:true)",
                mutate_ids_schema(&[
                    ("purge", "Also run purge"),
                    ("cascade", "Include dependents"),
                    ("force", "Uninstall even if not installed by stackr"),
                ]),
            ),
            tool(
                "enable",
                "Enable apps (mutate; stdio needs yes:true)",
                mutate_ids_schema(&[("install", "Install right away")]),
            ),
            tool(
                "disable",
                "Disable apps (mutate; stdio needs yes:true)",
                mutate_ids_schema(&[
                    ("uninstall", "Also uninstall"),
                    ("purge", "Also purge"),
                    ("cascade", "Include dependents"),
                    ("force", "Force uninstall"),
                ]),
            ),
            tool(
                "host_scan",
                "Rescan host facts (stackr --json host scan); dry_run skips write",
                json!({ "type": "object", "properties": { "dry_run": { "type": "boolean" } } }),
            ),
            tool(
                "cache_status",
                "Show download cache usage (stackr --json cache status)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "init",
                "Provider preferences (defaults to dry-run; set yes:true to apply)",
                json!({ "type": "object", "properties": { "yes": { "type": "boolean" }, "bootstrap": { "type": "array", "items": { "type": "string" } } } }),
            ),
            tool(
                "override",
                "Set per-app provider/path override (mutate; stdio needs yes:true)",
                json!({
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "mode": { "type": "string", "enum": ["provider", "local", "external"] },
                        "provider": { "type": "string" },
                        "path": { "type": "string" },
                        "reason": { "type": "string" },
                        "yes": { "type": "boolean" },
                        "dry_run": { "type": "boolean" }
                    },
                    "required": ["id", "mode"]
                }),
            ),
            tool(
                "adopt",
                "Claim PATH installs into state (mutate; stdio needs yes:true)",
                mutate_ids_schema(&[("reinstall", "Uninstall foreign layout and reinstall")]),
            ),
            tool(
                "skills_list",
                "List desired skills from stackr.yml",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "skills_sync",
                "Reconcile skills via npx (stackr --json --yes skills sync)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "skills_add",
                "Add a skill package to stackr.yml and install it",
                json!({ "type": "object", "properties": { "package": { "type": "string" } }, "required": ["package"] }),
            ),
            tool(
                "skills_remove",
                "Remove a skill package from stackr.yml and uninstall it",
                json!({ "type": "object", "properties": { "package": { "type": "string" } }, "required": ["package"] }),
            ),
            tool(
                "skills_update",
                "Update installed skills (optional names)",
                json!({ "type": "object", "properties": { "names": { "type": "array", "items": { "type": "string" } } } }),
            ),
            tool(
                "packages_list",
                "List desired-state packages (stackr.yml packages:)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "packages_add",
                "Add a package name to stackr.yml packages: (no install; mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "name": { "type": "string" }, "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } }, "required": ["name"] }),
            ),
            tool(
                "packages_remove",
                "Remove a package name from stackr.yml packages: (does not uninstall; mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "name": { "type": "string" }, "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } }, "required": ["name"] }),
            ),
            tool(
                "providers_prefer",
                "Show providers.prefer, or set it when order is non-empty (set is a mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "order": { "type": "array", "items": { "type": "string" } }, "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } } }),
            ),
            tool(
                "search",
                "Search package managers and custom recipes (stackr --json search <query>)",
                json!({ "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] }),
            ),
            tool(
                "install_package",
                "Install a package by name via preferred PMs (or only `provider`), no recipe (mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "name": { "type": "string" }, "provider": { "type": "string", "description": "Use only this package manager (e.g. a search hit provider)" }, "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } }, "required": ["name"] }),
            ),
            tool(
                "apply",
                "Install every desired-state package from packages: (mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } } }),
            ),
            tool(
                "stacks_list",
                "List external stacks (stackr --json stack list)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "stacks_add",
                "Add a stack from path or git URL (mutate; stdio needs yes:true)",
                json!({
                    "type": "object",
                    "properties": {
                        "source": { "type": "string" },
                        "ref": { "type": "string" },
                        "subdir": { "type": "string" },
                        "name": { "type": "string" },
                        "enable": { "type": "string" },
                        "install": { "type": "boolean" },
                        "yes": { "type": "boolean" },
                        "dry_run": { "type": "boolean" }
                    },
                    "required": ["source"]
                }),
            ),
            tool(
                "stacks_sync",
                "Re-fetch and sync stacks (mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "names": { "type": "array", "items": { "type": "string" } }, "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } } }),
            ),
            tool(
                "stacks_remove",
                "Stop tracking a stack (mutate; stdio needs yes:true)",
                json!({ "type": "object", "properties": { "name": { "type": "string" }, "purge_files": { "type": "boolean" }, "yes": { "type": "boolean" }, "dry_run": { "type": "boolean" } }, "required": ["name"] }),
            ),
            tool(
                "schema",
                "JSON Schema for app frontmatter (stackr schema)",
                json!({ "type": "object", "properties": {} }),
            ),
            tool(
                "app_validate",
                "Validate app files (stackr --json app validate [ids…])",
                json!({ "type": "object", "properties": { "ids": { "type": "array", "items": { "type": "string" } } } }),
            ),
        ]
    }

    /// All tool names exposed by [`tools_list`].
    pub fn tool_names() -> Vec<&'static str> {
        vec![
            "list_apps",
            "info_app",
            "doctor",
            "check",
            "status",
            "plan",
            "install",
            "update",
            "uninstall",
            "enable",
            "disable",
            "host_scan",
            "cache_status",
            "init",
            "override",
            "adopt",
            "skills_list",
            "skills_sync",
            "skills_add",
            "skills_remove",
            "skills_update",
            "packages_list",
            "packages_add",
            "packages_remove",
            "providers_prefer",
            "search",
            "install_package",
            "apply",
            "stacks_list",
            "stacks_add",
            "stacks_sync",
            "stacks_remove",
            "schema",
            "app_validate",
        ]
    }

    struct MutateFlags {
        yes: bool,
        dry_run: bool,
    }

    fn mutate_flags(args: &Value, policy: MutatePolicy) -> Result<MutateFlags> {
        let yes = bool_arg(args, "yes");
        let dry_run = bool_arg(args, "dry_run");
        match policy {
            MutatePolicy::RequireExplicitYes if dry_run => Ok(MutateFlags {
                yes: false,
                dry_run: true,
            }),
            MutatePolicy::RequireExplicitYes if yes => Ok(MutateFlags {
                yes: true,
                dry_run: false,
            }),
            MutatePolicy::RequireExplicitYes => Err(Error::Other(
                "mutating tool refused: set yes:true to apply, or dry_run:true / use plan".into(),
            )),
            MutatePolicy::Trusted if dry_run => Ok(MutateFlags {
                yes: false,
                dry_run: true,
            }),
            MutatePolicy::Trusted => Ok(MutateFlags {
                yes: true,
                dry_run: false,
            }),
        }
    }

    fn require_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
        args.get(key)
            .and_then(|v| v.as_str())
            .ok_or_else(|| Error::Other(format!("{key} required")))
    }
    fn bool_arg(args: &Value, key: &str) -> bool {
        args.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
    }
    fn str_list(args: &Value, key: &str) -> Vec<String> {
        args.get(key)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn call_plan(dir: Option<&Path>, args: &Value) -> Result<Value> {
        let action = require_str(args, "action")?;
        match action {
            "install" | "update" | "uninstall" | "enable" | "disable" => {}
            other => {
                return Err(Error::Other(format!(
                    "plan action must be install|update|uninstall|enable|disable, got {other}"
                )));
            }
        }
        let ids = str_list(args, "ids");
        let mut extra: Vec<String> = Vec::new();
        match action {
            "install" if bool_arg(args, "force") => extra.push("--force".into()),
            "update" => {
                if bool_arg(args, "ignore_pin") {
                    extra.push("--ignore-pin".into());
                }
                if bool_arg(args, "refresh") {
                    extra.push("--refresh".into());
                }
            }
            "uninstall" | "disable" => {
                if action == "disable" && bool_arg(args, "uninstall") {
                    extra.push("--uninstall".into());
                }
                if bool_arg(args, "purge") {
                    extra.push("--purge".into());
                }
                if bool_arg(args, "cascade") {
                    extra.push("--cascade".into());
                }
                if bool_arg(args, "force") {
                    extra.push("--force".into());
                }
            }
            "enable" if bool_arg(args, "install") => extra.push("--install".into()),
            _ => {}
        }
        let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let extra_refs: Vec<&str> = extra.iter().map(String::as_str).collect();
        super::plan(dir, action, &id_refs, &extra_refs)
    }

    /// Dispatch a `tools/call` by name.
    pub fn call_tool(
        dir: Option<&Path>,
        name: &str,
        args: &Value,
        policy: MutatePolicy,
    ) -> Result<Value> {
        match name {
            "list_apps" => super::list_apps(dir),
            "info_app" => super::info_app(dir, require_str(args, "id")?),
            "doctor" => super::doctor(dir),
            "check" => {
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                super::check(dir, &refs)
            }
            "status" => {
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                super::status(dir, &refs)
            }
            "plan" => call_plan(dir, args),
            "install" => {
                let flags = mutate_flags(args, policy)?;
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                super::install(
                    dir,
                    &refs,
                    bool_arg(args, "force"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "update" => {
                let flags = mutate_flags(args, policy)?;
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                super::update(
                    dir,
                    &refs,
                    bool_arg(args, "ignore_pin"),
                    bool_arg(args, "refresh"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "uninstall" => {
                let flags = mutate_flags(args, policy)?;
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                if refs.is_empty() {
                    return Err(Error::Other("ids required".into()));
                }
                super::uninstall(
                    dir,
                    &refs,
                    bool_arg(args, "purge"),
                    bool_arg(args, "cascade"),
                    bool_arg(args, "force"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "enable" => {
                let flags = mutate_flags(args, policy)?;
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                if refs.is_empty() {
                    return Err(Error::Other("ids required".into()));
                }
                super::enable(
                    dir,
                    &refs,
                    bool_arg(args, "install"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "disable" => {
                let flags = mutate_flags(args, policy)?;
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                if refs.is_empty() {
                    return Err(Error::Other("ids required".into()));
                }
                super::disable(
                    dir,
                    &refs,
                    bool_arg(args, "uninstall"),
                    bool_arg(args, "purge"),
                    bool_arg(args, "cascade"),
                    bool_arg(args, "force"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "host_scan" => super::host_scan(dir, bool_arg(args, "dry_run")),
            "cache_status" => super::cache_status(dir),
            "init" => {
                let apply = bool_arg(args, "yes");
                let bootstrap = str_list(args, "bootstrap");
                let refs: Vec<&str> = bootstrap.iter().map(String::as_str).collect();
                let _ = policy;
                super::init(dir, &refs, apply, !apply)
            }
            "override" => {
                let flags = mutate_flags(args, policy)?;
                super::override_app(
                    dir,
                    require_str(args, "id")?,
                    require_str(args, "mode")?,
                    args.get("provider").and_then(|v| v.as_str()),
                    args.get("path").and_then(|v| v.as_str()),
                    args.get("reason").and_then(|v| v.as_str()),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "adopt" => {
                let flags = mutate_flags(args, policy)?;
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                if refs.is_empty() {
                    return Err(Error::Other("ids required".into()));
                }
                super::adopt(
                    dir,
                    &refs,
                    bool_arg(args, "reinstall"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "skills_list" => super::skills_list(dir),
            "skills_sync" => super::skills_sync(dir),
            "skills_add" => super::skills_add(dir, require_str(args, "package")?),
            "skills_remove" => super::skills_remove(dir, require_str(args, "package")?),
            "skills_update" => {
                let names = str_list(args, "names");
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                super::skills_update(dir, &refs)
            }
            "packages_list" => super::packages_list(dir),
            "packages_add" | "packages_remove" => {
                let package = require_str(args, "name")?;
                let flags = mutate_flags(args, policy)?;
                let op = if name == "packages_add" {
                    "add"
                } else {
                    "remove"
                };
                super::packages_edit(dir, op, package, flags.yes, flags.dry_run)
            }
            "providers_prefer" => {
                let order = str_list(args, "order");
                let refs: Vec<&str> = order.iter().map(String::as_str).collect();
                if refs.is_empty() {
                    super::providers_prefer(dir, &[], false, false)
                } else {
                    let flags = mutate_flags(args, policy)?;
                    super::providers_prefer(dir, &refs, flags.yes, flags.dry_run)
                }
            }
            "search" => super::search(dir, require_str(args, "query")?),
            "install_package" => {
                let name = require_str(args, "name")?;
                let flags = mutate_flags(args, policy)?;
                super::install_package(
                    dir,
                    name,
                    args.get("provider").and_then(|v| v.as_str()),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "apply" => {
                let flags = mutate_flags(args, policy)?;
                super::apply(dir, flags.yes, flags.dry_run)
            }
            "stacks_list" => super::stacks_list(dir),
            "stacks_add" => {
                let flags = mutate_flags(args, policy)?;
                super::stacks_add(
                    dir,
                    require_str(args, "source")?,
                    args.get("ref").and_then(|v| v.as_str()),
                    args.get("subdir").and_then(|v| v.as_str()),
                    args.get("name").and_then(|v| v.as_str()),
                    args.get("enable").and_then(|v| v.as_str()),
                    bool_arg(args, "install"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "stacks_sync" => {
                let flags = mutate_flags(args, policy)?;
                let names = str_list(args, "names");
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                super::stacks_sync(dir, &refs, flags.yes, flags.dry_run)
            }
            "stacks_remove" => {
                let flags = mutate_flags(args, policy)?;
                super::stacks_remove(
                    dir,
                    require_str(args, "name")?,
                    bool_arg(args, "purge_files"),
                    flags.yes,
                    flags.dry_run,
                )
            }
            "schema" => super::schema(dir),
            "app_validate" => {
                let ids = str_list(args, "ids");
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                super::app_validate(dir, &refs)
            }
            other => Err(Error::Other(format!("unknown tool: {other}"))),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn catalog_includes_parity_tools() {
            let tools = tools_list();
            let listed: Vec<_> = tools
                .iter()
                .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
                .collect();
            for want in tool_names() {
                assert!(listed.contains(&want), "missing {want}");
            }
        }

        #[test]
        fn stdio_mutate_requires_yes() {
            let err = call_tool(
                None,
                "install",
                &json!({ "ids": ["jq"] }),
                MutatePolicy::RequireExplicitYes,
            )
            .unwrap_err();
            assert!(err.to_string().contains("yes:true"), "{err}");
        }

        #[test]
        fn catalog_includes_desired_state_tools() {
            let tools = tools_list();
            let listed: Vec<_> = tools
                .iter()
                .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
                .collect();
            for want in [
                "packages_list",
                "packages_add",
                "packages_remove",
                "providers_prefer",
                "search",
                "install_package",
                "apply",
            ] {
                assert!(listed.contains(&want), "tools/list missing {want}");
                assert!(tool_names().contains(&want), "tool_names missing {want}");
            }
            assert_eq!(listed.len(), tool_names().len());
        }

        #[test]
        fn stdio_desired_state_mutates_require_yes() {
            for (tool, args) in [
                ("packages_add", json!({ "name": "jq" })),
                ("packages_remove", json!({ "name": "jq" })),
                ("providers_prefer", json!({ "order": ["nix", "apt"] })),
                ("install_package", json!({ "name": "jq" })),
                ("apply", json!({})),
            ] {
                let err =
                    call_tool(None, tool, &args, MutatePolicy::RequireExplicitYes).unwrap_err();
                assert!(err.to_string().contains("yes:true"), "{tool}: {err}");
            }
        }

        #[test]
        fn desired_state_tools_require_their_arguments() {
            for (tool, key) in [
                ("packages_add", "name"),
                ("packages_remove", "name"),
                ("install_package", "name"),
                ("search", "query"),
            ] {
                let err = call_tool(
                    None,
                    tool,
                    &json!({ "yes": true }),
                    MutatePolicy::RequireExplicitYes,
                )
                .unwrap_err();
                assert!(
                    err.to_string().contains(&format!("{key} required")),
                    "{tool}: {err}"
                );
            }
        }

        #[test]
        fn stdio_mutate_allows_dry_run_without_yes() {
            let err = call_tool(
                None,
                "install",
                &json!({ "ids": ["jq"], "dry_run": true }),
                MutatePolicy::RequireExplicitYes,
            );
            if let Err(e) = err {
                assert!(
                    !e.to_string().contains("yes:true"),
                    "dry_run should skip yes gate: {e}"
                );
            }
        }
    }
}
