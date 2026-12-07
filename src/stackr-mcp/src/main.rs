//! stdio MCP server for stackr. Agents spawn this process; no long-lived HTTP server.

use anyhow::{Context, Result};
use clap::Parser;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "stackr-mcp", about = "stdio MCP server for stackr")]
struct Args {
    /// stackr directory (passed as `stackr --dir`)
    #[arg(long, env = "STACKR_DIR")]
    dir: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let lines = BufReader::new(stdin.lock()).lines();
    for line in lines {
        let line = line.context("reading stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = serde_json::from_str(&line).context("parse JSON-RPC")?;
        if let Some(resp) = handle(&req, args.dir.as_deref()) {
            writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn handle(req: &Value, dir: Option<&std::path::Path>) -> Option<Value> {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    // Notifications have no id / no response.
    if id.is_null() && method.starts_with("notifications/") {
        return None;
    }
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "stackr-mcp", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "list_apps",
                    "description": "List stackr apps (stackr --json list)",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "info_app",
                    "description": "Show one app (stackr --json info <id>)",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "id": { "type": "string" } },
                        "required": ["id"]
                    }
                },
                {
                    "name": "doctor",
                    "description": "Run stackr doctor (read-only JSON issues)",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "check",
                    "description": "Check installed vs latest (stackr --json check [ids…])",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "ids": {
                                "type": "array",
                                "items": { "type": "string" },
                                "description": "Optional app ids; omit for all enabled"
                            }
                        }
                    }
                },
                {
                    "name": "status",
                    "description": "Installed/enabled status (stackr --json status [ids…])",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "ids": {
                                "type": "array",
                                "items": { "type": "string" }
                            }
                        }
                    }
                },
                {
                    "name": "skills_list",
                    "description": "List desired skills from stackr.yml (stackr --json skills list)",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "skills_sync",
                    "description": "Reconcile skills: via npx skills (stackr --json --yes skills sync)",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "skills_add",
                    "description": "Add a skill package to stackr.yml and install it",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "package": { "type": "string" } },
                        "required": ["package"]
                    }
                },
                {
                    "name": "skills_remove",
                    "description": "Remove a skill package from stackr.yml and uninstall it",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "package": { "type": "string" } },
                        "required": ["package"]
                    }
                },
                {
                    "name": "skills_update",
                    "description": "Update installed skills (optional names)",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "names": {
                                "type": "array",
                                "items": { "type": "string" }
                            }
                        }
                    }
                }
            ]
        })),
        "tools/call" => tools_call(req, dir),
        _ => Err(json!({
            "code": -32601,
            "message": format!("method not found: {method}")
        })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(err) => json!({ "jsonrpc": "2.0", "id": id, "error": err }),
    })
}

fn tools_call(req: &Value, dir: Option<&std::path::Path>) -> Result<Value, Value> {
    let params = req.get("params").cloned().unwrap_or(json!({}));
    let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    match name {
        "list_apps" => match stackr_core::cliwrap::list_apps(dir) {
            Ok(v) => Ok(tool_text(&v)),
            Err(e) => Ok(tool_err(&e.to_string())),
        },
        "info_app" => {
            let id = args
                .get("id")
                .and_then(|x| x.as_str())
                .ok_or_else(|| json!({"code": -32602, "message": "id required"}))?;
            match stackr_core::cliwrap::info_app(dir, id) {
                Ok(v) => Ok(tool_text(&v)),
                Err(e) => Ok(tool_err(&e.to_string())),
            }
        }
        "doctor" => match stackr_core::cliwrap::doctor(dir) {
            Ok(v) => Ok(tool_text(&v)),
            Err(e) => Ok(tool_err(&e.to_string())),
        },
        "check" | "status" => {
            let ids = id_list(&args);
            let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
            let res = if name == "check" {
                stackr_core::cliwrap::check(dir, &refs)
            } else {
                stackr_core::cliwrap::status(dir, &refs)
            };
            match res {
                Ok(v) => Ok(tool_text(&v)),
                Err(e) => Ok(tool_err(&e.to_string())),
            }
        }
        "skills_list" => match stackr_core::cliwrap::skills_list(dir) {
            Ok(v) => Ok(tool_text(&v)),
            Err(e) => Ok(tool_err(&e.to_string())),
        },
        "skills_sync" => match stackr_core::cliwrap::skills_sync(dir) {
            Ok(v) => Ok(tool_text(&v)),
            Err(e) => Ok(tool_err(&e.to_string())),
        },
        "skills_add" => {
            let package = args
                .get("package")
                .and_then(|x| x.as_str())
                .ok_or_else(|| json!({"code": -32602, "message": "package required"}))?;
            match stackr_core::cliwrap::skills_add(dir, package) {
                Ok(v) => Ok(tool_text(&v)),
                Err(e) => Ok(tool_err(&e.to_string())),
            }
        }
        "skills_remove" => {
            let package = args
                .get("package")
                .and_then(|x| x.as_str())
                .ok_or_else(|| json!({"code": -32602, "message": "package required"}))?;
            match stackr_core::cliwrap::skills_remove(dir, package) {
                Ok(v) => Ok(tool_text(&v)),
                Err(e) => Ok(tool_err(&e.to_string())),
            }
        }
        "skills_update" => {
            let names = id_list_names(&args);
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            match stackr_core::cliwrap::skills_update(dir, &refs) {
                Ok(v) => Ok(tool_text(&v)),
                Err(e) => Ok(tool_err(&e.to_string())),
            }
        }
        other => Err(json!({
            "code": -32602,
            "message": format!("unknown tool: {other}")
        })),
    }
}

fn id_list_names(args: &Value) -> Vec<String> {
    args.get("names")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn id_list(args: &Value) -> Vec<String> {
    args.get("ids")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn tool_text(v: &Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_default() }],
        "isError": false
    })
}

fn tool_err(msg: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": msg }],
        "isError": true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_and_list_tools() {
        let init = handle(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            None,
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "stackr-mcp");
        let tools = handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), None).unwrap();
        let names: Vec<_> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for want in [
            "list_apps",
            "info_app",
            "doctor",
            "check",
            "status",
            "skills_list",
            "skills_sync",
            "skills_add",
            "skills_remove",
            "skills_update",
        ] {
            assert!(names.contains(&want), "missing {want} in {names:?}");
        }
    }
}
