//! Installed check (§6.4) and current-version probing (§8.1).

use crate::app::App;
use crate::runner::{self, Env};
use crate::source::{Resolved, VersionProbe};
use crate::version;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Timeout for version probes.
pub const VERSION_TIMEOUT: Duration = Duration::from_secs(30);

/// Everything a probe needs.
#[derive(Debug, Clone)]
pub struct ProbeCtx {
    pub path: String,
    pub shell: String,
    pub stackr_dir: PathBuf,
    pub command_runner: Arc<dyn runner::CommandRunner>,
}

/// Resolve a command on a PATH string.
pub fn which_in(cmd: &str, path: &str) -> Option<PathBuf> {
    which_all(cmd, path).into_iter().next()
}

/// Every PATH hit for `cmd`, in PATH order (first wins for shells).
pub fn which_all(cmd: &str, path: &str) -> Vec<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let Ok(iter) = which::which_in_all(cmd, Some(path), cwd) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for p in iter {
        if seen.insert(p.clone()) {
            out.push(p);
        }
    }
    out
}

/// (command, resolved path) for every PATH `exposes` entry (`cli`/`gui` / bare name).
pub fn locate_exposes(app: &App, path: &str) -> Vec<(String, Option<PathBuf>)> {
    app.def
        .path_commands()
        .into_iter()
        .map(|c| (c.to_string(), which_in(c, path)))
        .collect()
}

/// Raw result of running the version probe.
#[derive(Debug, Clone, Default)]
pub struct VersionOutput {
    pub ok: bool,
    pub version: Option<String>,
}

fn env_for(app: &App, ctx: &ProbeCtx) -> Env {
    Env {
        path: ctx.path.clone(),
        vars: runner::app_env(
            &ctx.stackr_dir,
            &app.id,
            &app.dir,
            app.def.pin.as_deref(),
            None,
        ),
    }
}

/// Run the version probe and extract a version.
pub fn probe_version(app: &App, resolved: &Resolved, ctx: &ProbeCtx) -> VersionOutput {
    let Some(probe) = &resolved.version else {
        return VersionOutput::default();
    };
    let env = env_for(app, ctx);
    let custom = app.def.version_regex.as_deref();
    match probe {
        VersionProbe::Shell { script } => {
            let (prog, args) = runner::shell_args(&ctx.shell, script);
            let argv: Vec<&str> = args.iter().map(String::as_str).collect();
            match runner::capture(&prog, &argv, Some(&app.dir), &env, Some(VERSION_TIMEOUT)) {
                Ok(c) if c.success() => VersionOutput {
                    ok: true,
                    version: version::extract(&c.stdout, &c.stderr, custom),
                },
                _ => VersionOutput::default(),
            }
        }
        VersionProbe::NpmGlobal { package } => {
            if which_in("npm", &ctx.path).is_none() {
                return VersionOutput::default();
            }
            match runner::capture(
                "npm",
                &["ls", "-g", package, "--depth=0", "--json"],
                Some(&app.dir),
                &env,
                Some(VERSION_TIMEOUT),
            ) {
                Ok(c) => {
                    let v = parse_npm_ls(&c.stdout, package);
                    VersionOutput {
                        ok: v.is_some(),
                        version: v,
                    }
                }
                Err(_) => VersionOutput::default(),
            }
        }
        VersionProbe::CargoList { package } => {
            if which_in("cargo", &ctx.path).is_none() {
                return VersionOutput::default();
            }
            match runner::capture(
                "cargo",
                &["install", "--list"],
                Some(&app.dir),
                &env,
                Some(VERSION_TIMEOUT),
            ) {
                Ok(c) if c.success() => {
                    let v = parse_cargo_list(&c.stdout, package);
                    VersionOutput {
                        ok: v.is_some(),
                        version: v,
                    }
                }
                _ => VersionOutput::default(),
            }
        }
    }
}

/// Parse `npm ls -g <pkg> --depth=0 --json`.
pub fn parse_npm_ls(json: &str, package: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("dependencies")?
        .get(package)?
        .get("version")?
        .as_str()
        .map(version::normalize)
}

/// Parse `cargo install --list` output (`name v1.2.3:` lines).
pub fn parse_cargo_list(out: &str, package: &str) -> Option<String> {
    out.lines()
        .filter(|l| !l.starts_with(char::is_whitespace))
        .find_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?;
            let ver = it.next()?;
            (name == package).then(|| version::normalize(ver.trim_end_matches(':')))
        })
}

/// Whether every declared PATH expose resolves. False when there are no PATH exposes.
pub fn exposes_installed(app: &App, ctx: &ProbeCtx) -> bool {
    let locations = locate_exposes(app, &ctx.path);
    !locations.is_empty() && locations.iter().all(|(_, path)| path.is_some())
}

/// Installed check (§6.4):
/// - No PATH `exposes`: `version` must exit 0 and print a version.
/// - With PATH `exposes`: every name must resolve on PATH. When a version probe
///   exists, it must also succeed — so a shim on PATH (e.g. rustup's `cargo`
///   proxy before a toolchain) does not count as installed.
pub fn is_installed(app: &App, resolved: &Resolved, ctx: &ProbeCtx) -> bool {
    if app.def.path_commands().is_empty() {
        let v = probe_version(app, resolved, ctx);
        return v.ok && v.version.is_some();
    }
    if !exposes_installed(app, ctx) {
        return false;
    }
    if resolved.version.is_none() {
        return true;
    }
    let v = probe_version(app, resolved, ctx);
    v.ok && v.version.is_some()
}

/// First missing `exposes` command, if any.
pub fn first_missing(app: &App, path: &str) -> Option<String> {
    locate_exposes(app, path)
        .into_iter()
        .find(|(_, p)| p.is_none())
        .map(|(c, _)| c)
}

/// Read a command's dir from PATH (for messages).
pub fn path_dirs(path: &str) -> Vec<&Path> {
    path.split(':')
        .filter(|s| !s.is_empty())
        .map(Path::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npm_ls_parse() {
        let j = r#"{"name":"lib","dependencies":{"@anthropic-ai/claude-code":{"version":"2.0.14","overridden":false}}}"#;
        assert_eq!(
            parse_npm_ls(j, "@anthropic-ai/claude-code").as_deref(),
            Some("2.0.14")
        );
        assert_eq!(parse_npm_ls("{}", "x"), None);
        assert_eq!(parse_npm_ls("garbage", "x"), None);
    }

    #[test]
    fn cargo_list_parse() {
        let out = "cargo-dist v0.34.0:\n    dist\nripgrep v14.1.1:\n    rg\n";
        assert_eq!(parse_cargo_list(out, "ripgrep").as_deref(), Some("14.1.1"));
        assert_eq!(parse_cargo_list(out, "rg"), None);
    }
}
