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
    let mut lines = BufReader::new(stdin.lock()).lines();
    while let Some(line) = lines.next() {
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
        other => Err(json!({
            "code": -32602,
            "message": format!("unknown tool: {other}")
        })),
    }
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
        assert!(names.contains(&"list_apps"));
        assert!(names.contains(&"info_app"));
    }
}
