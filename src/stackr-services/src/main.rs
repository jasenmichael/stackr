//! Manage long-running services. Stopping this process does not stop services.
//!
//! - **standalone:** `$STACKR_DIR/services/<id>/service.yml` — list id `<id>`, kind `standalone`
//! - **app:** recipe `services:` — list id `<app>/<svc>`, kind `app`
//! - **core:** built-in packages (mvp: `mcp-server`) — list id `<id>`, kind `core`

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(
    name = "stackr-services",
    about = "Start/stop/status for stackr services (standalone, app, core)"
)]
struct Args {
    #[arg(long, env = "STACKR_DIR")]
    dir: PathBuf,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// List known services (core + standalone folders + apps with services:)
    List,
    /// Start a service by id (`mcp-server`, standalone id, or `app/svc`)
    Start { id: String },
    /// Stop a service by id
    Stop { id: String },
    /// Show status for one id
    Status { id: String },
}

#[derive(Debug, Deserialize, Serialize, Default)]
struct ServiceYml {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    start: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    pre_start: Option<String>,
    #[serde(default)]
    post_start: Option<String>,
    #[serde(default)]
    pre_stop: Option<String>,
    #[serde(default)]
    post_stop: Option<String>,
    /// Optional health URL (HTTP GET; 2xx = healthy).
    #[serde(default)]
    health: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PidFile {
    pid: u32,
    start: String,
}

#[derive(Debug, Clone, Default)]
struct Hooks {
    pre_start: Option<String>,
    post_start: Option<String>,
    pre_stop: Option<String>,
    post_stop: Option<String>,
}

/// Built-in core package services (always listed).
const CORE_IDS: &[&str] = &["mcp-server"];

#[derive(Debug, Clone)]
enum ServiceRef {
    Core(String),
    Host(String),
    App { app: String, svc: String },
}

impl ServiceRef {
    fn parse(id: &str) -> Result<Self> {
        if CORE_IDS.contains(&id) {
            return Ok(Self::Core(id.to_string()));
        }
        if let Some((app, svc)) = id.split_once('/') {
            if app.is_empty() || svc.is_empty() || svc.contains('/') {
                bail!("app service id must be app/svc, got {id:?}");
            }
            Ok(Self::App {
                app: app.to_string(),
                svc: svc.to_string(),
            })
        } else {
            if id.is_empty() || id.contains('/') {
                bail!("invalid service id {id:?}");
            }
            Ok(Self::Host(id.to_string()))
        }
    }

    fn list_id(&self) -> String {
        match self {
            Self::Core(id) | Self::Host(id) => id.clone(),
            Self::App { app, svc } => format!("{app}/{svc}"),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Core(_) => "core",
            Self::Host(_) => "standalone",
            Self::App { .. } => "app",
        }
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let layout = stackr_core::dirs::Layout::new(&args.dir);
    match args.cmd {
        Cmd::List => {
            let mut rows: Vec<(String, String, &'static str)> = Vec::new();
            for id in CORE_IDS {
                let r = ServiceRef::Core((*id).into());
                rows.push((r.list_id(), status_of(&layout, &r)?, r.kind()));
            }
            for id in list_host_ids(&layout)? {
                if CORE_IDS.contains(&id.as_str()) {
                    continue; // core wins over a host folder with the same name
                }
                let r = ServiceRef::Host(id.clone());
                rows.push((id, status_of(&layout, &r)?, "standalone"));
            }
            for (app, svc) in list_app_services(&layout)? {
                let r = ServiceRef::App {
                    app: app.clone(),
                    svc: svc.clone(),
                };
                rows.push((r.list_id(), status_of(&layout, &r)?, "app"));
            }
            rows.sort_by(|a, b| a.0.cmp(&b.0));
            for (id, st, kind) in rows {
                println!("{id}\t{st}\t{kind}");
            }
        }
        Cmd::Start { id } => {
            let r = ServiceRef::parse(&id)?;
            start_of(&layout, &r)?;
            println!("started {}", r.list_id());
        }
        Cmd::Stop { id } => {
            let r = ServiceRef::parse(&id)?;
            stop_of(&layout, &r)?;
            println!("stopped {}", r.list_id());
        }
        Cmd::Status { id } => {
            let r = ServiceRef::parse(&id)?;
            println!("{}", status_of(&layout, &r)?);
        }
    }
    Ok(())
}

fn host_dir(layout: &stackr_core::dirs::Layout, id: &str) -> PathBuf {
    layout.service_dir(id)
}

fn list_host_ids(layout: &stackr_core::dirs::Layout) -> Result<Vec<String>> {
    let root = layout.root.join("services");
    let Ok(rd) = fs::read_dir(&root) else {
        return Ok(vec![]);
    };
    let mut out = Vec::new();
    for e in rd {
        let e = e?;
        if e.file_type()?.is_dir() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('_') || name.starts_with('.') {
                continue;
            }
            if e.path().join("service.yml").is_file() {
                out.push(name);
            }
        }
    }
    Ok(out)
}

fn list_app_services(layout: &stackr_core::dirs::Layout) -> Result<Vec<(String, String)>> {
    let reg = stackr_core::registry::Registry::load(&layout.apps())?;
    let mut out = Vec::new();
    for (app_id, app) in &reg.apps {
        let resolved = match stackr_core::userconfig::resolve(&app.def, layout, app_id) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("warning: skip app services for {app_id}: {e}");
                continue;
            }
        };
        for svc in &resolved.def.services {
            out.push((app_id.clone(), svc.id.clone()));
        }
    }
    Ok(out)
}

fn load_service(layout: &stackr_core::dirs::Layout, id: &str) -> Result<ServiceYml> {
    let path = host_dir(layout, id).join("service.yml");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    Ok(serde_saphyr::from_str(&text)?)
}

fn pid_path(layout: &stackr_core::dirs::Layout, r: &ServiceRef) -> PathBuf {
    let name = match r {
        ServiceRef::Core(id) => format!("service-core-{id}.json"),
        ServiceRef::Host(id) => format!("service-{id}.json"),
        ServiceRef::App { app, svc } => format!("service-app-{app}-{svc}.json"),
    };
    layout.run().join(name)
}

fn mcp_status_path(layout: &stackr_core::dirs::Layout) -> PathBuf {
    layout.run().join("mcp-server.yml")
}

fn read_mcp_pid(layout: &stackr_core::dirs::Layout) -> Option<u32> {
    let text = fs::read_to_string(mcp_status_path(layout)).ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("pid:") {
            return rest.trim().parse().ok();
        }
    }
    None
}

fn find_mcp_server_bin() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("STACKR_MCP_SERVER").map(PathBuf::from)
        && p.is_file()
    {
        return Ok(p);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("stackr-mcp-server");
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    // Workspace checkout: build/stackr/{debug,release}/stackr-mcp-server
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(|p| p.to_path_buf());
        for _ in 0..8 {
            let Some(d) = dir else { break };
            for profile in ["debug", "release"] {
                let p = d
                    .join("build/stackr")
                    .join(profile)
                    .join("stackr-mcp-server");
                if p.is_file() {
                    return Ok(p);
                }
            }
            if d.join("src/Cargo.toml").is_file() && d.join("src/stackr-mcp-server").is_dir() {
                for profile in ["debug", "release"] {
                    let p = d
                        .join("build/stackr")
                        .join(profile)
                        .join("stackr-mcp-server");
                    if p.is_file() {
                        return Ok(p);
                    }
                }
            }
            dir = d.parent().map(|p| p.to_path_buf());
        }
    }
    for dir in std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default()
    {
        let c = dir.join("stackr-mcp-server");
        if c.is_file() {
            return Ok(c);
        }
    }
    bail!("stackr-mcp-server not found (set STACKR_MCP_SERVER, build the package, or install it)")
}

type ResolvedStart = (
    String,
    Option<PathBuf>,
    Vec<(String, String)>,
    Hooks,
    Option<String>,
);

fn resolve_app_service(
    layout: &stackr_core::dirs::Layout,
    app_id: &str,
    svc_id: &str,
) -> Result<ResolvedStart> {
    let reg = stackr_core::registry::Registry::load(&layout.apps())?;
    let app = reg
        .apps
        .get(app_id)
        .with_context(|| format!("unknown app {app_id}"))?;
    let resolved = stackr_core::userconfig::resolve(&app.def, layout, app_id)?;
    let svc = resolved
        .def
        .services
        .iter()
        .find(|s| s.id == svc_id)
        .with_context(|| format!("app {app_id} has no service {svc_id}"))?
        .clone();
    let cwd = svc.cwd.as_ref().map(|c| shellexpand(c));
    let env: Vec<(String, String)> = resolved.service_env.into_iter().collect();
    let hooks = Hooks {
        pre_start: svc.pre_start,
        post_start: svc.post_start,
        pre_stop: svc.pre_stop,
        post_stop: svc.post_stop,
    };
    Ok((svc.start, cwd, env, hooks, svc.health))
}

/// HTTP GET health URL via curl (2xx = ok). No network in unit tests that skip this.
fn health_ok(url: &str) -> bool {
    Command::new("curl")
        .args(["-sf", "--max-time", "2", "--connect-timeout", "2", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn wait_for_health(url: &str) -> Result<()> {
    for _ in 0..15 {
        if health_ok(url) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    bail!("health check failed for {url}")
}

fn run_hook(name: &str, script: &str, cwd: Option<&Path>, env: &[(String, String)]) -> Result<()> {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(script);
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    let status = cmd
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("spawn {name}"))?;
    if !status.success() {
        bail!("{name} exited with {status}");
    }
    Ok(())
}

fn start_of(layout: &stackr_core::dirs::Layout, r: &ServiceRef) -> Result<()> {
    if status_of(layout, r)? == "running" {
        bail!("{} already running", r.list_id());
    }
    match r {
        ServiceRef::Core(id) if id == "mcp-server" => start_mcp_server(layout),
        ServiceRef::Core(id) => bail!("unknown core service {id}"),
        ServiceRef::Host(id) => {
            let svc = load_service(layout, id)?;
            let start = svc
                .start
                .clone()
                .filter(|s| !s.trim().is_empty())
                .with_context(|| format!("services/{id}/service.yml missing start"))?;
            let cwd = if let Some(c) = &svc.cwd {
                Some(shellexpand(c))
            } else {
                Some(host_dir(layout, id))
            };
            let hooks = Hooks {
                pre_start: svc.pre_start,
                post_start: svc.post_start,
                pre_stop: svc.pre_stop,
                post_stop: svc.post_stop,
            };
            start_command(
                layout,
                r,
                &start,
                cwd.as_deref(),
                &[],
                &hooks,
                svc.health.as_deref(),
            )
        }
        ServiceRef::App { app, svc } => {
            let (start, cwd, env, hooks, health) = resolve_app_service(layout, app, svc)?;
            start_command(
                layout,
                r,
                &start,
                cwd.as_deref(),
                &env,
                &hooks,
                health.as_deref(),
            )
        }
    }
}

fn start_command(
    layout: &stackr_core::dirs::Layout,
    r: &ServiceRef,
    start: &str,
    cwd: Option<&Path>,
    env: &[(String, String)],
    hooks: &Hooks,
    health: Option<&str>,
) -> Result<()> {
    if let Some(pre) = &hooks.pre_start {
        run_hook("pre_start", pre, cwd, env)?;
    }
    fs::create_dir_all(layout.run())?;
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(start);
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = cmd.spawn().context("spawn service")?;
    let pid = child.id();
    std::mem::forget(child);
    let pf = PidFile {
        pid,
        start: start.to_string(),
    };
    fs::write(pid_path(layout, r), serde_json::to_string_pretty(&pf)?)?;
    if let Some(post) = &hooks.post_start
        && let Err(e) = run_hook("post_start", post, cwd, env)
    {
        let _ = Command::new("kill").arg(pid.to_string()).status();
        let _ = fs::remove_file(pid_path(layout, r));
        return Err(e);
    }
    if let Some(url) = health
        && let Err(e) = wait_for_health(url)
    {
        let _ = Command::new("kill").arg(pid.to_string()).status();
        let _ = fs::remove_file(pid_path(layout, r));
        return Err(e);
    }
    Ok(())
}

fn start_mcp_server(layout: &stackr_core::dirs::Layout) -> Result<()> {
    fs::create_dir_all(layout.run())?;
    let bin = find_mcp_server_bin()?;
    let mut cmd = Command::new(&bin);
    cmd.arg("--dir").arg(&layout.root);
    cmd.env("STACKR_DIR", &layout.root);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = cmd.spawn().context("spawn stackr-mcp-server")?;
    let pid = child.id();
    std::mem::forget(child);
    // mcp-server writes run/mcp-server.yml after bind
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(p) = read_mcp_pid(layout)
            && alive(p)
        {
            return Ok(());
        }
        if alive(pid) {
            // still starting
            continue;
        }
        bail!("stackr-mcp-server exited before writing status");
    }
    if read_mcp_pid(layout).is_some_and(alive) || alive(pid) {
        return Ok(());
    }
    bail!("stackr-mcp-server did not report ready (run/mcp-server.yml)")
}

fn stop_of(layout: &stackr_core::dirs::Layout, r: &ServiceRef) -> Result<()> {
    match r {
        ServiceRef::Core(id) if id == "mcp-server" => stop_mcp_server(layout),
        ServiceRef::Core(id) => bail!("unknown core service {id}"),
        ServiceRef::Host(id) => {
            let svc = load_service(layout, id).ok();
            let hooks = svc
                .as_ref()
                .map(|s| Hooks {
                    pre_start: s.pre_start.clone(),
                    post_start: s.post_start.clone(),
                    pre_stop: s.pre_stop.clone(),
                    post_stop: s.post_stop.clone(),
                })
                .unwrap_or_default();
            let cwd = svc
                .as_ref()
                .and_then(|s| s.cwd.as_ref().map(|c| shellexpand(c)));
            stop_tracked(layout, r, cwd.as_deref(), &[], &hooks)
        }
        ServiceRef::App { app, svc } => {
            let resolved = resolve_app_service(layout, app, svc).ok();
            let (cwd, env, hooks) = match resolved {
                Some((_, cwd, env, hooks, _)) => (cwd, env, hooks),
                None => (None, Vec::new(), Hooks::default()),
            };
            stop_tracked(layout, r, cwd.as_deref(), &env, &hooks)
        }
    }
}

fn stop_tracked(
    layout: &stackr_core::dirs::Layout,
    r: &ServiceRef,
    cwd: Option<&Path>,
    env: &[(String, String)],
    hooks: &Hooks,
) -> Result<()> {
    let path = pid_path(layout, r);
    let text =
        fs::read_to_string(&path).with_context(|| format!("not tracked: {}", r.list_id()))?;
    let pf: PidFile = serde_json::from_str(&text)?;
    if let Some(pre) = &hooks.pre_stop {
        let _ = run_hook("pre_stop", pre, cwd, env);
    }
    let _ = Command::new("kill").arg(pf.pid.to_string()).status();
    let _ = fs::remove_file(path);
    if let Some(post) = &hooks.post_stop {
        let _ = run_hook("post_stop", post, cwd, env);
    }
    Ok(())
}

fn stop_mcp_server(layout: &stackr_core::dirs::Layout) -> Result<()> {
    let path = mcp_status_path(layout);
    let pid = read_mcp_pid(layout).with_context(|| "not tracked: mcp-server".to_string())?;
    let _ = Command::new("kill").arg(pid.to_string()).status();
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(pid_path(layout, &ServiceRef::Core("mcp-server".into())));
    Ok(())
}

fn health_for(layout: &stackr_core::dirs::Layout, r: &ServiceRef) -> Option<String> {
    match r {
        ServiceRef::Host(id) => load_service(layout, id).ok().and_then(|s| s.health),
        ServiceRef::App { app, svc } => resolve_app_service(layout, app, svc)
            .ok()
            .and_then(|(_, _, _, _, h)| h),
        ServiceRef::Core(_) => None,
    }
}

fn status_of(layout: &stackr_core::dirs::Layout, r: &ServiceRef) -> Result<String> {
    if let ServiceRef::Core(id) = r
        && id == "mcp-server"
    {
        return Ok(if read_mcp_pid(layout).is_some_and(alive) {
            "running".into()
        } else {
            let _ = fs::remove_file(mcp_status_path(layout));
            "stopped".into()
        });
    }
    let path = pid_path(layout, r);
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok("stopped".into());
    };
    let pf: PidFile = serde_json::from_str(&text)?;
    if !alive(pf.pid) {
        let _ = fs::remove_file(path);
        return Ok("stopped".into());
    }
    if let Some(url) = health_for(layout, r)
        && !health_ok(&url)
    {
        return Ok("unhealthy".into());
    }
    Ok("running".into())
}

fn alive(pid: u32) -> bool {
    // /proc exists only on Linux. kill(pid, 0) works on Linux and macOS.
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn shellexpand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/")
        && let Some(h) = dirs_home()
    {
        return h.join(rest);
    }
    PathBuf::from(p)
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_stop_re_adopt_survives_manager() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = stackr_core::dirs::Layout::new(tmp.path());
        let id = "demo";
        let dir = layout.service_dir(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("service.yml"), "start: sleep 60\n").unwrap();
        let r = ServiceRef::Host(id.into());
        start_of(&layout, &r).unwrap();
        assert_eq!(status_of(&layout, &r).unwrap(), "running");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(status_of(&layout, &r).unwrap(), "running");
        stop_of(&layout, &r).unwrap();
        assert_eq!(status_of(&layout, &r).unwrap(), "stopped");
    }

    #[test]
    fn status_unhealthy_when_health_url_down() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = stackr_core::dirs::Layout::new(tmp.path());
        let id = "sick";
        let dir = layout.service_dir(id);
        fs::create_dir_all(&dir).unwrap();
        // Port 1 should refuse connections on loopback.
        fs::write(
            dir.join("service.yml"),
            "start: sleep 60\nhealth: http://127.0.0.1:1/\n",
        )
        .unwrap();
        let r = ServiceRef::Host(id.into());
        // Start without waiting forever: temporarily clear health for spawn, then restore.
        fs::write(dir.join("service.yml"), "start: sleep 60\n").unwrap();
        start_of(&layout, &r).unwrap();
        fs::write(
            dir.join("service.yml"),
            "start: sleep 60\nhealth: http://127.0.0.1:1/\n",
        )
        .unwrap();
        assert_eq!(status_of(&layout, &r).unwrap(), "unhealthy");
        stop_of(&layout, &r).unwrap();
    }

    #[test]
    fn hooks_run_on_host_start_stop() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = stackr_core::dirs::Layout::new(tmp.path());
        let id = "hooked";
        let dir = layout.service_dir(id);
        fs::create_dir_all(&dir).unwrap();
        let marker = tmp.path().join("hooks.log");
        let m = marker.display();
        fs::write(
            dir.join("service.yml"),
            format!(
                "start: sleep 60\npre_start: echo pre >> '{m}'\npost_start: echo post >> '{m}'\npre_stop: echo prestop >> '{m}'\npost_stop: echo poststop >> '{m}'\n"
            ),
        )
        .unwrap();
        let r = ServiceRef::Host(id.into());
        start_of(&layout, &r).unwrap();
        stop_of(&layout, &r).unwrap();
        let log = fs::read_to_string(&marker).unwrap();
        assert!(log.contains("pre\n"), "{log}");
        assert!(log.contains("post\n"), "{log}");
        assert!(log.contains("prestop\n"), "{log}");
        assert!(log.contains("poststop\n"), "{log}");
    }

    #[test]
    fn list_includes_app_services_from_md() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = stackr_core::dirs::Layout::new(tmp.path());
        let app_dir = layout.apps().join("opencode");
        fs::create_dir_all(&app_dir).unwrap();
        fs::write(
            app_dir.join("opencode.md"),
            "---\nschema: 1\nlabel: OpenCode\nenabled: false\ndescription: d\nexposes: [opencode]\nsource: { type: npm, package: \"opencode-ai\" }\nservices:\n  - id: default\n    type: webui\n    start: sleep 60\n    port: 4096\n  - id: api\n    type: api\n    start: sleep 60\n    port: 4097\n---\n",
        )
        .unwrap();
        let mut apps = list_app_services(&layout).unwrap();
        apps.sort();
        assert_eq!(
            apps,
            vec![
                ("opencode".into(), "api".into()),
                ("opencode".into(), "default".into())
            ]
        );
        let r = ServiceRef::parse("opencode/default").unwrap();
        assert!(matches!(r, ServiceRef::App { .. }));
        start_of(&layout, &r).unwrap();
        stop_of(&layout, &r).unwrap();
    }

    #[test]
    fn parse_core_and_rejects_bad_app_id() {
        assert!(matches!(
            ServiceRef::parse("mcp-server").unwrap(),
            ServiceRef::Core(_)
        ));
        assert_eq!(ServiceRef::parse("mcp-server").unwrap().kind(), "core");
        assert!(ServiceRef::parse("opencode/").is_err());
        assert!(ServiceRef::parse("/default").is_err());
        assert!(ServiceRef::parse("a/b/c").is_err());
    }

    #[test]
    fn core_mcp_listed_even_without_host_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = stackr_core::dirs::Layout::new(tmp.path());
        let r = ServiceRef::Core("mcp-server".into());
        assert_eq!(status_of(&layout, &r).unwrap(), "stopped");
    }
}
