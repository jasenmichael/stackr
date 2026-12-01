//! Manage long-running services. Stopping this process does not stop services.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Parser, Debug)]
#[command(
    name = "stackr-services",
    about = "Start/stop/status for stackr services"
)]
struct Args {
    #[arg(long, env = "STACKR_DIR")]
    dir: PathBuf,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// List known services (host folders + stackr apps with services:)
    List,
    /// Start a host service by id
    Start { id: String },
    /// Stop a host service by id
    Stop { id: String },
    /// Show status for one id
    Status { id: String },
}

#[derive(Debug, Deserialize, Serialize)]
struct ServiceYml {
    #[serde(default)]
    name: Option<String>,
    start: String,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    port: Option<u16>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PidFile {
    pid: u32,
    start: String,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let layout = stackr_core::dirs::Layout::new(&args.dir);
    match args.cmd {
        Cmd::List => {
            let mut ids = list_host_ids(&layout)?;
            ids.sort();
            for id in ids {
                let st = status_host(&layout, &id)?;
                println!("{id}\t{st}");
            }
        }
        Cmd::Start { id } => {
            start_host(&layout, &id)?;
            println!("started {id}");
        }
        Cmd::Stop { id } => {
            stop_host(&layout, &id)?;
            println!("stopped {id}");
        }
        Cmd::Status { id } => {
            println!("{}", status_host(&layout, &id)?);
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

fn load_service(layout: &stackr_core::dirs::Layout, id: &str) -> Result<ServiceYml> {
    let path = host_dir(layout, id).join("service.yml");
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    Ok(serde_saphyr::from_str(&text)?)
}

fn pid_path(layout: &stackr_core::dirs::Layout, id: &str) -> PathBuf {
    layout.run().join(format!("service-{id}.json"))
}

fn start_host(layout: &stackr_core::dirs::Layout, id: &str) -> Result<()> {
    if status_host(layout, id)? == "running" {
        bail!("{id} already running");
    }
    let svc = load_service(layout, id)?;
    fs::create_dir_all(layout.run())?;
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(&svc.start);
    if let Some(cwd) = &svc.cwd {
        cmd.current_dir(shellexpand(cwd));
    } else {
        cmd.current_dir(host_dir(layout, id));
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = cmd.spawn().context("spawn service")?;
    let pid = child.id();
    // Detach: drop Child without wait so process keeps running when we exit.
    std::mem::forget(child);
    let pf = PidFile {
        pid,
        start: svc.start,
    };
    fs::write(pid_path(layout, id), serde_json::to_string_pretty(&pf)?)?;
    Ok(())
}

fn stop_host(layout: &stackr_core::dirs::Layout, id: &str) -> Result<()> {
    let path = pid_path(layout, id);
    let text = fs::read_to_string(&path).with_context(|| format!("not tracked: {id}"))?;
    let pf: PidFile = serde_json::from_str(&text)?;
    let _ = Command::new("kill").arg(pf.pid.to_string()).status();
    let _ = fs::remove_file(path);
    Ok(())
}

fn status_host(layout: &stackr_core::dirs::Layout, id: &str) -> Result<String> {
    let path = pid_path(layout, id);
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok("stopped".into());
    };
    let pf: PidFile = serde_json::from_str(&text)?;
    if alive(pf.pid) {
        Ok("running".into())
    } else {
        let _ = fs::remove_file(path);
        Ok("stopped".into())
    }
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

fn shellexpand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(h) = dirs_home() {
            return h.join(rest);
        }
    }
    PathBuf::from(p)
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn start_stop_re_adopt_survives_manager() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = stackr_core::dirs::Layout::new(tmp.path());
        let id = "demo";
        let dir = layout.service_dir(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("service.yml"), "start: sleep 60\n").unwrap();
        start_host(&layout, id).unwrap();
        assert_eq!(status_host(&layout, id).unwrap(), "running");
        // Simulate manager exit: pid file still there, process alive.
        assert!(alive(
            serde_json::from_str::<PidFile>(&fs::read_to_string(pid_path(&layout, id)).unwrap())
                .unwrap()
                .pid
        ));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(status_host(&layout, id).unwrap(), "running");
        stop_host(&layout, id).unwrap();
        assert_eq!(status_host(&layout, id).unwrap(), "stopped");
    }
}
