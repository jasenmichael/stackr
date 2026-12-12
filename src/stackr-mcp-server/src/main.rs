//! HTTP MCP for stackr on loopback. Own process; webui may start/stop/monitor it.

use anyhow::{Context, Result, bail};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stackr_core::cliwrap::mcp_tools::{self, MutatePolicy};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

const MAX_BODY_BYTES: u64 = 1024 * 1024;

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
        .or_else(|| std::env::var_os("STACKR_DIR").map(PathBuf::from))
        .unwrap_or_else(|| {
            stackr_core::dirs::home_dir()
                .map(|home| home.join(".stackr"))
                .unwrap_or_else(|| PathBuf::from(".stackr"))
        });
    let cfg_path = args
        .config
        .or_else(|| Some(layout_root.join("mcp-server.yml")));
    let cfg = load_config(cfg_path.as_deref())?;
    if cfg.host != "127.0.0.1" && cfg.host != "localhost" && cfg.host != "::1" {
        bail!("refusing to bind non-loopback host '{}'", cfg.host);
    }
    let bind = if cfg.host == "::1" {
        format!("[::1]:{}", cfg.port)
    } else {
        format!("{}:{}", cfg.host, cfg.port)
    };
    let server = Server::http(&bind).map_err(|e| anyhow::anyhow!("bind {bind}: {e}"))?;
    let token = write_token(&layout_root)?;
    write_status(&layout_root, &cfg, std::process::id())?;
    eprintln!("stackr-mcp-server listening on http://{bind}/mcp");
    eprintln!(
        "authorization token: {}",
        layout_root.join("run/mcp-server.token").display()
    );
    for request in server.incoming_requests() {
        if let Err(e) = handle_request(request, Some(&layout_root), &token) {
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

fn write_token(root: &Path) -> Result<String> {
    let run = root.join("run");
    std::fs::create_dir_all(&run)
        .with_context(|| format!("create token directory {}", run.display()))?;

    let mut bytes = [0_u8; 40];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow::anyhow!("generate mcp-server token: {error}"))?;
    let token: String = bytes[..32]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let temp_id: String = bytes[32..]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let path = run.join("mcp-server.token");
    let temp = run.join(format!(
        ".mcp-server.token.{}.{}.tmp",
        std::process::id(),
        temp_id
    ));

    let write_result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .with_context(|| format!("create {}", temp.display()))?;
        writeln!(file, "{token}")?;
        file.sync_all()?;
        std::fs::rename(&temp, &path).with_context(|| format!("replace {}", path.display()))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    write_result?;
    Ok(token)
}

fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|header| header.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|header| header.value.as_str())
}

fn loopback_host(host: &str) -> bool {
    let hostname = if let Some(rest) = host.strip_prefix('[') {
        let Some((hostname, suffix)) = rest.split_once(']') else {
            return false;
        };
        if !suffix.is_empty()
            && (!suffix.starts_with(':')
                || suffix.len() == 1
                || !suffix[1..].bytes().all(|byte| byte.is_ascii_digit()))
        {
            return false;
        }
        hostname
    } else if host.matches(':').count() == 1 {
        let Some((hostname, port)) = host.rsplit_once(':') else {
            return false;
        };
        if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        hostname
    } else {
        host
    };

    hostname.eq_ignore_ascii_case("localhost")
        || hostname
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

fn request_is_authorized(host: Option<&str>, authorization: Option<&str>, token: &str) -> bool {
    host.is_some_and(loopback_host)
        && authorization
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|value| value == token)
}

fn respond(request: Request, status: u16, content_type: &str, body: String) -> Result<()> {
    let content_type = Header::from_bytes("Content-Type", content_type)
        .map_err(|()| anyhow::anyhow!("invalid response content type"))?;
    request
        .respond(
            Response::from_string(body)
                .with_status_code(StatusCode(status))
                .with_header(content_type),
        )
        .context("write HTTP response")
}

fn read_bounded_body(reader: &mut dyn Read, max_bytes: u64) -> Result<Option<Vec<u8>>> {
    let mut body = Vec::new();
    reader
        .take(max_bytes + 1)
        .read_to_end(&mut body)
        .context("read HTTP request body")?;
    Ok((body.len() as u64 <= max_bytes).then_some(body))
}

fn handle_request(mut request: Request, dir: Option<&Path>, token: &str) -> Result<()> {
    let host = header(&request, "Host");
    if !host.is_some_and(loopback_host) {
        return respond(request, 403, "text/plain", "loopback Host required".into());
    }

    let path = request.url().split('?').next().unwrap_or(request.url());
    if request.method() == &Method::Get && path == "/health" {
        return respond(
            request,
            200,
            "application/json",
            json!({"ok": true}).to_string(),
        );
    }
    if request.method() != &Method::Post || path != "/mcp" {
        return respond(request, 404, "text/plain", "not found".into());
    }
    if !request_is_authorized(host, header(&request, "Authorization"), token) {
        return respond(request, 401, "text/plain", "bearer token required".into());
    }

    let Some(body) = read_bounded_body(request.as_reader(), MAX_BODY_BYTES)? else {
        return respond(request, 413, "text/plain", "request body too large".into());
    };
    let body = match serde_json::from_slice::<Value>(&body) {
        Ok(value) => value,
        Err(error) => {
            return respond(
                request,
                400,
                "application/json",
                json!({"error": error.to_string()}).to_string(),
            );
        }
    };
    let response = serde_json::to_string(&mcp_handle(&body, dir))?;
    respond(request, 200, "application/json", response)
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
        "tools/list" => Ok(json!({ "tools": mcp_tools::tools_list() })),
        "tools/call" => tools_call(req, dir),
        _ => Err(json!({"code": -32601, "message": format!("method not found: {method}")})),
    };
    match result {
        Ok(r) => json!({"jsonrpc":"2.0","id": id, "result": r}),
        Err(e) => json!({"jsonrpc":"2.0","id": id, "error": e}),
    }
}

fn tools_call(req: &Value, dir: Option<&Path>) -> Result<Value, Value> {
    let name = req
        .pointer("/params/name")
        .and_then(|n| n.as_str())
        .unwrap_or("");
    let args = req
        .pointer("/params/arguments")
        .cloned()
        .unwrap_or(json!({}));
    if name.is_empty() {
        return Err(json!({"code": -32602, "message": "tool name required"}));
    }
    match mcp_tools::call_tool(dir, name, &args, MutatePolicy::Trusted) {
        Ok(v) => Ok(json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }],
            "isError": false
        })),
        Err(e) => {
            let msg = e.to_string();
            if msg.starts_with("unknown tool:") {
                Err(json!({"code": -32602, "message": msg}))
            } else {
                Ok(json!({
                    "content": [{ "type": "text", "text": msg }],
                    "isError": true
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn request_auth_requires_loopback_host_and_bearer_token() {
        assert!(request_is_authorized(
            Some("127.0.0.1:3921"),
            Some(&format!("Bearer {TOKEN}")),
            TOKEN
        ));
        assert!(request_is_authorized(
            Some("[::1]:3921"),
            Some(&format!("Bearer {TOKEN}")),
            TOKEN
        ));
        assert!(!request_is_authorized(
            Some("evil.example:3921"),
            Some(&format!("Bearer {TOKEN}")),
            TOKEN
        ));
        assert!(!request_is_authorized(Some("127.0.0.1:3921"), None, TOKEN));
        assert!(!request_is_authorized(
            Some("127.0.0.1:3921"),
            Some("Bearer wrong"),
            TOKEN
        ));
    }

    #[test]
    fn token_file_is_256_bits_and_private() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("stackr-mcp-auth-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temp root");

        let token = write_token(&root).expect("write token");
        let path = root.join("run/mcp-server.token");
        assert_eq!(token.len(), 64);
        assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(
            std::fs::read_to_string(&path).expect("read token"),
            format!("{token}\n")
        );
        assert_eq!(
            std::fs::metadata(&path)
                .expect("token metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );

        std::fs::remove_dir_all(root).expect("remove temp root");
    }

    #[test]
    fn request_body_reads_are_bounded() {
        let mut allowed = std::io::Cursor::new(vec![b'a'; 8]);
        assert_eq!(
            read_bounded_body(&mut allowed, 8).expect("read allowed body"),
            Some(vec![b'a'; 8])
        );

        let mut oversized = std::io::Cursor::new(vec![b'a'; 9]);
        assert_eq!(
            read_bounded_body(&mut oversized, 8).expect("read oversized body"),
            None
        );
    }

    #[test]
    fn tools_list_includes_parity_names() {
        let resp = mcp_handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}), None);
        let names: Vec<_> = resp["result"]["tools"]
            .as_array()
            .expect("tools array")
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for want in mcp_tools::tool_names() {
            assert!(names.contains(&want), "missing {want} in {names:?}");
        }
    }
}
