//! HTTP MCP for stackr on loopback. Own process; webui may start/stop/monitor it.

use anyhow::{Context, Result, bail};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(name = "stackr-mcp-server", about = "HTTP MCP server for stackr")]
struct Args {
    #[arg(long, env = "STACKR_DIR")]
    dir: Option<PathBuf>,
    /// Config file (default: $STACKR_DIR/mcp-server.yml)
    #[arg(long)]
    config: Option<PathBuf>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
struct Config {
    host: String,
    port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 3921,
        }
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let layout_root = args
        .dir
        .clone()
        .or_else(|| std::env::var_os("STACKR_DIR").map(PathBuf::from));
    let cfg_path = args
        .config
        .or_else(|| layout_root.as_ref().map(|r| r.join("mcp-server.yml")));
    let cfg = load_config(cfg_path.as_deref())?;
    if cfg.host != "127.0.0.1" && cfg.host != "localhost" && cfg.host != "::1" {
        bail!("refusing to bind non-loopback host '{}'", cfg.host);
    }
    let bind = format!("{}:{}", cfg.host, cfg.port);
    let listener = TcpListener::bind(&bind).with_context(|| format!("bind {bind}"))?;
    if let Some(root) = &layout_root {
        write_status(root, &cfg, std::process::id())?;
    }
    eprintln!("stackr-mcp-server listening on http://{bind}/mcp");
    for stream in listener.incoming() {
        let stream = stream?;
        let dir = layout_root.clone();
        if let Err(e) = handle_client(stream, dir.as_deref()) {
            eprintln!("request error: {e:#}");
        }
    }
    Ok(())
}

fn load_config(path: Option<&Path>) -> Result<Config> {
    let Some(path) = path else {
        return Ok(Config::default());
    };
    match std::fs::read_to_string(path) {
        Ok(t) => {
            Ok(serde_saphyr::from_str(&t).with_context(|| format!("parse {}", path.display()))?)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
    }
}

fn write_status(root: &Path, cfg: &Config, pid: u32) -> Result<()> {
    let run = root.join("run");
    std::fs::create_dir_all(&run)?;
    let body = format!("pid: {pid}\nhost: {}\nport: {}\n", cfg.host, cfg.port);
    std::fs::write(run.join("mcp-server.yml"), body)?;
    Ok(())
}

fn handle_client(mut stream: TcpStream, dir: Option<&Path>) -> Result<()> {
    let mut buf = [0u8; 65536];
    let n = stream.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let (status, content_type, body) = if req.starts_with("GET /health") {
        (200, "application/json", json!({"ok": true}).to_string())
    } else if req.starts_with("POST /mcp") {
        let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<Value>(body) {
            Ok(v) => {
                let resp = mcp_handle(&v, dir);
                (200, "application/json", serde_json::to_string(&resp)?)
            }
            Err(e) => (
                400,
                "application/json",
                json!({"error": e.to_string()}).to_string(),
            ),
        }
    } else {
        (404, "text/plain", "not found".into())
    };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes())?;
    Ok(())
}

fn mcp_handle(req: &Value, dir: Option<&Path>) -> Value {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    if id.is_null() && method.starts_with("notifications/") {
        return Value::Null;
    }
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "stackr-mcp-server", "version": env!("CARGO_PKG_VERSION") }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "list_apps",
                    "description": "List stackr apps",
                    "inputSchema": { "type": "object", "properties": {} }
                }
            ]
        })),
        "tools/call" => {
            let name = req
                .pointer("/params/name")
                .and_then(|n| n.as_str())
                .unwrap_or("");
            if name == "list_apps" {
                match stackr_core::cliwrap::list_apps(dir) {
                    Ok(v) => Ok(json!({
                        "content": [{ "type": "text", "text": v.to_string() }],
                        "isError": false
                    })),
                    Err(e) => Ok(json!({
                        "content": [{ "type": "text", "text": e.to_string() }],
                        "isError": true
                    })),
                }
            } else {
                Err(json!({"code": -32602, "message": format!("unknown tool: {name}")}))
            }
        }
        _ => Err(json!({"code": -32601, "message": format!("method not found: {method}")})),
    };
    match result {
        Ok(r) => json!({"jsonrpc":"2.0","id": id, "result": r}),
        Err(e) => json!({"jsonrpc":"2.0","id": id, "error": e}),
    }
}
