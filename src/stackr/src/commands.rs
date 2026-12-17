//! Command implementations.

use crate::cli::{
    AppCmd, CacheCmd, Cli, Command, ConflictArg, CoreCmd, Global, HostCmd, OverrideModeArg,
    PackagesCmd, ProvidersCmd, SkillsCmd, StackCmd,
};
use crate::render;
use crate::ui::{Ui, UsageError};
use anyhow::{Context, Result, bail};
use stackr_core::Stackr;
use stackr_core::check::{CheckResult, CheckStatus, SELF_ID};
use stackr_core::coresync::{CoreStatus, CoreSyncChoices};
use stackr_core::dirs::{DirInputs, resolve_stackr_dir};
use stackr_core::doctor::{Fix, FixChoice, IssueKind};
use stackr_core::events::Event;
use stackr_core::exec::ExecOpts;
use stackr_core::plan::{Plan, RunReport, StepStatus};
use stackr_core::planner::{InstallOpts, UninstallOpts};
use stackr_core::selfupdate::InstallMethod;
use stackr_core::stacks::{OnConflict, StackOutcome, parse_source};
use std::collections::BTreeSet;
use std::io::{IsTerminal, Write};
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// True when stdin is a pipe (the GUI), not a terminal and not `/dev/null`.
fn stdin_is_pipe() -> bool {
    if std::io::stdin().is_terminal() {
        return false;
    }
    // Linux: /proc/self/fd/0. macOS (and others): /dev/fd/0. /proc is Linux-only,
    // so a /proc-only check made STACKR_SUDO_PASSWORD_STDIN a no-op on macOS CI.
    for path in ["/dev/fd/0", "/proc/self/fd/0"] {
        if let Ok(m) = std::fs::metadata(path) {
            return m.file_type().is_fifo();
        }
    }
    false
}

/// Env var a front end (stackr-gui) sets to say "I'll answer the sudo password on
/// stdin". Without it a piped stdin is never read as a password.
pub const SUDO_STDIN_ENV: &str = "STACKR_SUDO_PASSWORD_STDIN";

/// Tell the UI which app needs sudo (on stderr, so `--json` stdout stays clean), read
/// one line, pass it to the resolved system `sudo -S -v`. The password is not logged.
fn feed_sudo_password(id: &str) -> Result<()> {
    let sudo = stackr_core::sudo::resolve().map_err(|e| anyhow::anyhow!(e))?;
    eprintln!("sudo needed: {id}");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    let n = std::io::stdin()
        .read_line(&mut line)
        .context("read sudo password")?;
    // Closed pipe (no UI on the other end). The normal non-interactive
    // preflight still fails the step with the sudo hint.
    if n == 0 {
        return Ok(());
    }
    let mut child = std::process::Command::new(sudo)
        .args(["-S", "-v"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("could not run sudo")?;
    if let Some(mut input) = child.stdin.take() {
        let password = line.trim_end_matches(['\r', '\n']);
        writeln!(input, "{password}").context("write sudo password")?;
    }
    line.clear();
    let out = child.wait_with_output().context("wait for sudo")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("sudo authentication failed: {}", err.trim());
    }
    Ok(())
}

/// Cache a URL by digest, then materialize it beside the app markdown. No lock.
fn cmd_download(url: &str, app_dir: Option<&Path>, force: bool, dry_run: bool) -> Result<i32> {
    let dir = match app_dir
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("STACKR_APP_DIR").map(PathBuf::from))
    {
        Some(d) => d,
        None => bail!("stackr download needs --app-dir or STACKR_APP_DIR"),
    };
    if dry_run {
        println!(
            "would cache {url} by SHA-256 and materialize it into {}",
            dir.display()
        );
        return Ok(0);
    }
    let path = stackr_core::download::ensure_cached(&dir, url, force)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("{}", path.display());
    Ok(0)
}

fn cache_cmd(ui: &Ui, cmd: &CacheCmd, dry_run: bool) -> Result<i32> {
    let cache = stackr_core::download::Cache::from_env().map_err(|e| anyhow::anyhow!("{e}"))?;
    match cmd {
        CacheCmd::Status => {
            let status = cache.status().map_err(|e| anyhow::anyhow!("{e}"))?;
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!("cache: {}", status.root.display());
                println!(
                    "{} blobs, {} bytes; {} indexes; mirrors {} bytes",
                    status.blobs, status.blob_bytes, status.indexes, status.mirror_bytes
                );
            }
            Ok(0)
        }
        CacheCmd::Verify => {
            let report = cache.verify().map_err(|e| anyhow::anyhow!("{e}"))?;
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else if report.errors.is_empty() {
                println!(
                    "verified {} blobs and {} indexes",
                    report.blobs, report.indexes
                );
            } else {
                for error in &report.errors {
                    eprintln!("cache: {error}");
                }
            }
            Ok(if report.errors.is_empty() { 0 } else { 1 })
        }
        CacheCmd::Prune => {
            let report = cache.prune(dry_run).map_err(|e| anyhow::anyhow!("{e}"))?;
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                let verb = if dry_run { "would remove" } else { "removed" };
                println!(
                    "{verb} {} unreferenced blobs ({} bytes)",
                    report.removed_blobs, report.removed_bytes
                );
            }
            Ok(0)
        }
    }
}

pub fn run(cli: Cli, ui: Ui) -> Result<i32> {
    let g = cli.global.clone();
    // Commands that don't need a stackr dir.
    match &cli.command {
        Command::Dir => {
            let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
            println!("{}", dir.display());
            return Ok(0);
        }
        Command::Schema => {
            println!(
                "{}",
                serde_json::to_string_pretty(&stackr_core::app::json_schema())?
            );
            return Ok(0);
        }
        Command::Skills { cmd } => return skills_cmd(&ui, &g, cmd),
        Command::Packages { cmd } => return packages_cmd(&ui, &g, cmd),
        Command::Providers { cmd } => return providers_cmd(&ui, &g, cmd),
        Command::Gui => return launch_gui(g.dir.as_deref(), g.dry_run),
        Command::Webui => return launch_webui(g.dir.as_deref(), g.dry_run),
        Command::Mcp { args } => {
            return launch_package_bin("stackr-mcp", g.dir.as_deref(), args, g.dry_run);
        }
        Command::McpServer { args } => {
            return launch_package_bin("stackr-mcp-server", g.dir.as_deref(), args, g.dry_run);
        }
        Command::Services { args } => {
            return launch_package_bin("stackr-services", g.dir.as_deref(), args, g.dry_run);
        }
        Command::Download {
            url,
            app_dir,
            force,
        } => return cmd_download(url, app_dir.as_deref(), *force, g.dry_run),
        Command::Cache { cmd } => return cache_cmd(&ui, cmd, g.dry_run),
        Command::Host { cmd: HostCmd::Scan } => {
            let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
            let profile = if g.dry_run {
                stackr_core::host::scan()
            } else {
                stackr_core::host::rescan(&dir.join("cache/host.json"))?
            };
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&profile)?);
            } else {
                println!("host: {}", profile.compact());
            }
            return Ok(0);
        }
        _ => {}
    }
    warn_if_root(&ui);
    let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut sx = Stackr::open(&dir)?;
    startup_sync(&mut sx, &ui, &cli.command)?;

    match cli.command {
        Command::Init { bootstrap } => init(&mut sx, &ui, &g, &bootstrap),
        Command::Search { query } => search_cmd(&sx, &ui, &query),
        Command::InstallPackage { name, provider } => {
            install_package_cmd(&mut sx, &ui, &g, &name, provider.as_deref())
        }
        Command::Apply => apply_cmd(&mut sx, &ui, &g),
        Command::List {
            enabled,
            disabled,
            installed,
        } => list(&sx, &ui, enabled, disabled, installed),
        Command::Info { id } => info(&sx, &ui, &id),
        Command::Override {
            id,
            mode,
            provider,
            path,
            reason,
        } => override_cmd(&sx, &ui, &g, &id, mode, provider, path, reason),
        Command::App { cmd } => app_cmd(&mut sx, &ui, &g, cmd),
        Command::Core {
            cmd:
                CoreCmd::Sync {
                    replace_all,
                    keep_all,
                },
        } => core_sync(&mut sx, &ui, replace_all, keep_all),
        Command::Enable { ids, install } => {
            if install {
                refresh_path(&mut sx, &ui);
                let plan = sx.plan_install(&ids, &InstallOpts::default())?;
                run_plan(&mut sx, &ui, &g, plan, "install")
            } else {
                let plan = sx.plan_enable(&ids)?;
                let code = run_plan(&mut sx, &ui, &g, plan, "enable")?;
                if !g.dry_run {
                    ui.info("run: stackr install");
                }
                Ok(code)
            }
        }
        Command::Disable {
            ids,
            uninstall,
            purge,
            cascade,
            force,
        } => {
            let plan = if uninstall || purge {
                refresh_path(&mut sx, &ui);
                sx.plan_uninstall(
                    &ids,
                    &UninstallOpts {
                        purge,
                        cascade,
                        force,
                    },
                )?
            } else {
                sx.plan_disable(&ids, cascade)?
            };
            run_plan(&mut sx, &ui, &g, plan, "disable")
        }
        Command::Install { ids, force } => {
            refresh_path(&mut sx, &ui);
            let plan = sx.plan_install(&ids, &InstallOpts { force })?;
            run_plan(&mut sx, &ui, &g, plan, "install")
        }
        Command::Adopt {
            ids,
            reinstall,
            allow_unmanaged,
        } => {
            refresh_path(&mut sx, &ui);
            adopt_cmd(&mut sx, &ui, &g, &ids, reinstall, allow_unmanaged)
        }
        Command::Uninstall {
            ids,
            purge,
            cascade,
            force,
        } => {
            refresh_path(&mut sx, &ui);
            let plan = sx.plan_uninstall(
                &ids,
                &UninstallOpts {
                    purge,
                    cascade,
                    force,
                },
            )?;
            run_plan(&mut sx, &ui, &g, plan, "uninstall")
        }
        Command::Check {
            ids,
            refresh,
            exit_code,
        } => {
            refresh_path(&mut sx, &ui);
            check(&sx, &ui, &ids, refresh, exit_code)
        }
        Command::Update {
            ids,
            ignore_pin,
            refresh,
        } => {
            refresh_path(&mut sx, &ui);
            update(&mut sx, &ui, &g, &ids, ignore_pin, refresh)
        }
        Command::Doctor { fix } => doctor(&mut sx, &ui, &g, fix),
        Command::Stack { cmd } => stack_cmd(&mut sx, &ui, &g, cmd),
        Command::Setup { apps, purge } => setup(&mut sx, &ui, &g, apps, purge),
        Command::Dir
        | Command::Schema
        | Command::Skills { .. }
        | Command::Packages { .. }
        | Command::Providers { .. }
        | Command::Gui
        | Command::Webui
        | Command::Mcp { .. }
        | Command::McpServer { .. }
        | Command::Services { .. }
        | Command::Download { .. }
        | Command::Cache { .. }
        | Command::Host { .. } => Ok(0),
    }
}

fn init(sx: &mut Stackr, ui: &Ui, g: &Global, bootstrap: &[String]) -> Result<i32> {
    let mut bootstrap_ids = Vec::new();
    for id in bootstrap {
        if id != "nix" {
            bail!(UsageError(format!(
                "unsupported bootstrap manager '{id}'; supported: nix"
            )));
        }
        if !bootstrap_ids.contains(id) {
            bootstrap_ids.push(id.clone());
        }
    }

    sx.host = if g.dry_run {
        stackr_core::host::scan()
    } else {
        stackr_core::host::rescan(&sx.layout.host_cache())?
    };
    let mut enabled = stackr_core::provider::detected_user_level_managers(&sx.host);
    for id in &bootstrap_ids {
        if !enabled.contains(id) {
            enabled.push(id.clone());
        }
    }
    let providers = stackr_core::settings::ProviderSettings {
        prefer: enabled.clone(),
        enabled,
        allow_sudo: Vec::new(),
        min_trust: stackr_core::provider::TrustTier::Community,
    };
    let path = sx.layout.settings();

    if g.dry_run {
        let original = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
        };
        stackr_core::settings::set_providers_yaml(&original, &providers)
            .map_err(|message| anyhow::anyhow!("{}: {message}", path.display()))?;
        if bootstrap_ids.is_empty() && ui.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "path": path,
                    "providers": providers,
                }))?
            );
        } else if !ui.json {
            ui.info(&format!("would write providers to {}", path.display()));
        }
    } else {
        let _lock = sx.lock_checked()?;
        let original = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
        };
        stackr_core::settings::write_providers(&path, &original, &providers)?;
        sx.settings.providers = providers;
        ui.info(&format!("wrote providers to {}", path.display()));
    }

    if bootstrap_ids.is_empty() {
        return Ok(0);
    }
    let plan = sx.plan_install(&bootstrap_ids, &InstallOpts::default())?;
    run_plan(sx, ui, g, plan, "init-bootstrap")
}

const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");

fn package_install_dir() -> PathBuf {
    gui_install_dir()
}

fn find_installed_package(bin: &str) -> Option<PathBuf> {
    let env_key = match bin {
        "stackr-mcp" => "STACKR_MCP",
        "stackr-mcp-server" => "STACKR_MCP_SERVER",
        "stackr-services" => "STACKR_SERVICES",
        "stackr-webui" => "STACKR_WEBUI",
        _ => "",
    };
    if !env_key.is_empty()
        && let Some(p) = std::env::var_os(env_key).map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(bin)));
    if let Some(p) = &sibling
        && p.is_file()
    {
        return Some(p.clone());
    }
    if let Some(p) = find_workspace_package_bin(bin) {
        return Some(p);
    }
    // Checkout CLI: use workspace / source only. Never pick a prod ~/.local/bin or PATH copy.
    if workspace_root_from_exe().is_some() {
        return None;
    }
    let installed = package_install_dir().join(bin);
    if installed.is_file() {
        return Some(installed);
    }
    for dir in path_dirs() {
        let c = dir.join(bin);
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

/// Repo root when this `stackr` was built from a checkout (`src/Cargo.toml` + packages).
fn workspace_root_from_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    for _ in 0..8 {
        if dir.join("src/Cargo.toml").is_file()
            && (dir.join("src/stackr-services").is_dir() || dir.join("src/stackr").is_dir())
        {
            return Some(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

/// `build/stackr/{debug,release}/<bin>` next to a workspace checkout.
fn find_workspace_package_bin(bin: &str) -> Option<PathBuf> {
    let root = workspace_root_from_exe()?;
    for profile in ["debug", "release"] {
        let p = root.join("build/stackr").join(profile).join(bin);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Build a workspace package into `build/stackr` when missing (dev checkout, no release yet).
fn ensure_workspace_package(bin: &str) -> Result<PathBuf> {
    if let Some(p) = find_workspace_package_bin(bin) {
        return Ok(p);
    }
    let root = workspace_root_from_exe()
        .with_context(|| format!("no workspace checkout found for {bin}"))?;
    let crate_dir = root.join("src").join(bin);
    if !crate_dir.join("Cargo.toml").is_file() {
        bail!("{bin} is not a cargo package under {}", root.display());
    }
    eprintln!("building {bin} from workspace ({})", root.display());
    let status = std::process::Command::new("cargo")
        .args([
            "build",
            "--manifest-path",
            "src/Cargo.toml",
            "-p",
            bin,
            "--locked",
        ])
        .current_dir(&root)
        .status()
        .with_context(|| format!("cargo build -p {bin}"))?;
    if !status.success() {
        bail!("cargo build -p {bin} failed");
    }
    find_workspace_package_bin(bin)
        .with_context(|| format!("built {bin} but binary missing under build/stackr"))
}

fn install_package_now(bin: &str) -> Result<PathBuf> {
    // Dev: never need a GitHub Release when the package sits next to this checkout.
    if workspace_root_from_exe().is_some() && bin != "stackr-webui" {
        return ensure_workspace_package(bin);
    }
    let install_dir = package_install_dir();
    std::fs::create_dir_all(&install_dir)
        .with_context(|| format!("creating {}", install_dir.display()))?;
    let client = stackr_core::check::HttpRegistry::from_env("GITHUB_TOKEN");
    stackr_core::selfupdate::install_package_release(
        &client,
        bin,
        &install_dir,
        PACKAGE_VERSION,
        &mut |l| eprintln!("{l}"),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// Install from the matching release if needed, then exec. Same idea as `stackr gui`.
fn launch_package_bin(bin: &str, dir: Option<&str>, args: &[String], dry_run: bool) -> Result<i32> {
    if dry_run {
        if let Some(p) = find_installed_package(bin) {
            println!("{}", p.display());
        } else if workspace_root_from_exe().is_some() && bin != "stackr-webui" {
            println!("would cargo build -p {bin} from workspace, then run it");
        } else {
            let target = stackr_core::selfupdate::package_target_for_host()
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            let name =
                stackr_core::selfupdate::package_archive_name(bin, std::env::consts::ARCH, target)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!(
                "would download https://github.com/jasenmichael/stackr/releases/download/v{PACKAGE_VERSION}/{name}"
            );
        }
        return Ok(0);
    }
    let path = if let Some(p) = find_installed_package(bin) {
        p
    } else if workspace_root_from_exe().is_some() && bin != "stackr-webui" {
        ensure_workspace_package(bin)?
    } else {
        eprintln!("{bin} is not installed; downloading the matching release");
        install_package_now(bin)?
    };
    // Package bins (esp. stackr-services) require --dir; never omit the resolved root.
    let resolved = resolve_stackr_dir(&DirInputs::from_env(dir.map(str::to_string)));
    let mut cmd = std::process::Command::new(&path);
    cmd.arg("--dir").arg(&resolved);
    cmd.args(args);
    let status = cmd
        .status()
        .with_context(|| format!("running {}", path.display()))?;
    Ok(status.code().unwrap_or(1))
}

/// Prod: release binary on PATH. Dev checkout: Nuxt from `src/stackr-webui` (bun/pnpm).
fn launch_webui(dir: Option<&str>, dry_run: bool) -> Result<i32> {
    let in_checkout = workspace_root_from_exe().is_some() && webui_source_dir().is_ok();
    if dry_run {
        if in_checkout {
            println!("would run webui from src/stackr-webui (bun or pnpm)");
        } else if find_installed_package("stackr-webui").is_some() {
            println!("would run installed stackr-webui");
        } else if which_bin("bun").is_some() {
            println!("would run via bun (stackr-webui not installed yet)");
        } else if which_bin("pnpm").is_some() {
            println!("would run via pnpm (stackr-webui not installed yet)");
        } else {
            println!("would install stackr-webui from the release, or prompt for pnpm");
        }
        return Ok(0);
    }
    // Dev: always source tree; never a prod ~/.local/bin release binary.
    if in_checkout {
        eprintln!("checkout: running webui from source (no PATH / release binary)");
        if let Some(bun) = which_bin("bun") {
            return run_webui_with_runtime(&bun, "bun", dir);
        }
        if which_bin("pnpm").is_some() {
            return run_webui_with_pnpm(dir);
        }
        eprintln!(
            "checkout webui needs bun or pnpm in PATH for Node tooling only.\n\
             Install pnpm with: stackr install pnpm --yes\n\
             Then re-run from the project: cargo run -p stackr-cli -- webui"
        );
        return Ok(1);
    }
    if let Some(bin) = find_installed_package("stackr-webui") {
        return exec_webui_bin(&bin, dir);
    }
    match install_package_now("stackr-webui") {
        Ok(bin) => return exec_webui_bin(&bin, dir),
        Err(e) => {
            eprintln!("release stackr-webui unavailable ({e}); trying bun/pnpm");
        }
    }
    if let Some(bun) = which_bin("bun") {
        return run_webui_with_runtime(&bun, "bun", dir);
    }
    if which_bin("pnpm").is_some() {
        return run_webui_with_pnpm(dir);
    }
    eprintln!(
        "stackr-webui needs a release binary, bun, or pnpm.\n\
         Install pnpm with: stackr install pnpm --yes\n\
         Then re-run: stackr webui"
    );
    Ok(1)
}

fn which_bin(name: &str) -> Option<PathBuf> {
    for dir in path_dirs() {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Default listen host/port for stackr-webui (dev + release). Loopback only.
/// Override with HOST / NITRO_HOST and PORT / NITRO_PORT.
const WEBUI_DEFAULT_HOST: &str = "127.0.0.1";
const WEBUI_DEFAULT_PORT: &str = "7437";

fn apply_webui_listen_env(cmd: &mut std::process::Command) {
    // Only fill defaults when the caller did not set them — keep overrideable.
    if std::env::var_os("HOST").is_none() && std::env::var_os("NITRO_HOST").is_none() {
        cmd.env("HOST", WEBUI_DEFAULT_HOST);
        cmd.env("NITRO_HOST", WEBUI_DEFAULT_HOST);
    } else if std::env::var_os("HOST").is_some()
        && std::env::var_os("NITRO_HOST").is_none()
        && let Ok(h) = std::env::var("HOST")
    {
        cmd.env("NITRO_HOST", h);
    } else if std::env::var_os("HOST").is_none()
        && let Ok(h) = std::env::var("NITRO_HOST")
    {
        cmd.env("HOST", h);
    }

    let port = std::env::var("PORT").ok();
    let nitro = std::env::var("NITRO_PORT").ok();
    match (port.as_deref(), nitro.as_deref()) {
        (None, None) => {
            cmd.env("PORT", WEBUI_DEFAULT_PORT);
            cmd.env("NITRO_PORT", WEBUI_DEFAULT_PORT);
        }
        (Some(p), None) => {
            cmd.env("NITRO_PORT", p);
        }
        (None, Some(p)) => {
            cmd.env("PORT", p);
        }
        (Some(_), Some(_)) => {}
    }
}

fn webui_listen_url() -> String {
    let host = std::env::var("HOST")
        .or_else(|_| std::env::var("NITRO_HOST"))
        .unwrap_or_else(|_| WEBUI_DEFAULT_HOST.to_string());
    let port = std::env::var("PORT")
        .or_else(|_| std::env::var("NITRO_PORT"))
        .unwrap_or_else(|_| WEBUI_DEFAULT_PORT.to_string());
    format!("http://{host}:{port}")
}

fn exec_webui_bin(bin: &Path, dir: Option<&str>) -> Result<i32> {
    eprintln!("stackr webui at {}", webui_listen_url());
    let mut cmd = std::process::Command::new(bin);
    if let Some(d) = dir {
        cmd.arg("--dir").arg(d);
    }
    apply_webui_listen_env(&mut cmd);
    Ok(cmd
        .status()
        .with_context(|| format!("running {}", bin.display()))?
        .code()
        .unwrap_or(1))
}

fn run_webui_with_runtime(runtime: &Path, kind: &str, dir: Option<&str>) -> Result<i32> {
    let root = webui_source_dir()?;
    eprintln!(
        "running webui with {kind} from {} ({})",
        root.display(),
        webui_listen_url()
    );
    let mut cmd = std::process::Command::new(runtime);
    if kind == "bun" {
        cmd.args(["run", "dev"]);
    }
    cmd.current_dir(&root);
    if let Some(d) = dir {
        cmd.env("STACKR_DIR", d);
    }
    // So Nuxt API routes can find this CLI without relying on PATH.
    if let Ok(exe) = std::env::current_exe() {
        cmd.env("STACKR_BIN", exe);
    }
    apply_webui_listen_env(&mut cmd);
    Ok(cmd.status()?.code().unwrap_or(1))
}

fn run_webui_with_pnpm(dir: Option<&str>) -> Result<i32> {
    let root = webui_source_dir()?;
    eprintln!(
        "running webui with pnpm from {} ({})",
        root.display(),
        webui_listen_url()
    );
    let frozen = std::process::Command::new("pnpm")
        .args(["install", "--frozen-lockfile"])
        .current_dir(&root)
        .status();
    // frozen may fail without lock; fall back
    if frozen.map(|s| !s.success()).unwrap_or(true) {
        let _ = std::process::Command::new("pnpm")
            .arg("install")
            .current_dir(&root)
            .status()?;
    }
    let mut cmd = std::process::Command::new("pnpm");
    cmd.args(["run", "dev"]).current_dir(&root);
    if let Some(d) = dir {
        cmd.env("STACKR_DIR", d);
    }
    if let Ok(exe) = std::env::current_exe() {
        cmd.env("STACKR_BIN", exe);
    }
    apply_webui_listen_env(&mut cmd);
    Ok(cmd.status()?.code().unwrap_or(1))
}

/// Dev checkout `src/stackr-webui`, or `STACKR_WEBUI_DIR`.
fn webui_source_dir() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("STACKR_WEBUI_DIR") {
        let p = PathBuf::from(p);
        if p.is_dir() {
            return Ok(p);
        }
        bail!("STACKR_WEBUI_DIR is not a directory: {}", p.display());
    }
    if let Ok(exe) = std::env::current_exe() {
        // cargo run: .../build/stackr/debug/stackr → repo/src/stackr-webui
        for up in [3usize, 4, 5, 6] {
            let mut c = exe.clone();
            for _ in 0..up {
                c.pop();
            }
            let webui = c.join("src/stackr-webui");
            if webui.join("package.json").is_file() {
                return Ok(webui);
            }
        }
    }
    bail!(
        "no stackr-webui binary and no src/stackr-webui checkout found; \
         set STACKR_WEBUI_DIR or install the release binary"
    )
}

const GUI_BIN: &str = "stackr-gui";
const GUI_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where `scripts/install-gui.sh` copies the binaries.
fn gui_install_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("STACKR_INSTALL_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".local/bin"))
        .unwrap_or_else(|| PathBuf::from(".local/bin"))
}

struct GuiLookup<'a> {
    explicit: Option<&'a Path>,
    sibling: Option<&'a Path>,
    install_dir: &'a Path,
    path_dirs: &'a [PathBuf],
}

/// First existing `stackr-gui`: `STACKR_GUI`, next to this `stackr`, the install dir, then `PATH`.
fn lookup_gui(q: &GuiLookup<'_>) -> Option<PathBuf> {
    if let Some(path) = q.explicit
        && path.is_file()
    {
        return Some(path.to_path_buf());
    }
    if let Some(path) = q.sibling
        && path.is_file()
    {
        return Some(path.to_path_buf());
    }
    let installed = q.install_dir.join(GUI_BIN);
    if installed.is_file() {
        return Some(installed);
    }
    for dir in q.path_dirs {
        let candidate = dir.join(GUI_BIN);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default()
}

fn run_install_script(script: &Path) -> Result<()> {
    let status = std::process::Command::new("sh")
        .arg(script)
        .status()
        .with_context(|| format!("running {}", script.display()))?;
    if status.success() {
        Ok(())
    } else {
        bail!("{} failed", script.display())
    }
}

fn find_installed_gui() -> Option<PathBuf> {
    let explicit = std::env::var_os("STACKR_GUI").map(PathBuf::from);
    if explicit.is_some() {
        return explicit.filter(|path| path.is_file());
    }
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(GUI_BIN)));
    if let Some(p) = &sibling
        && p.is_file()
    {
        return Some(p.clone());
    }
    if let Some(p) = find_workspace_package_bin(GUI_BIN) {
        return Some(p);
    }
    // Checkout CLI: cargo-build gui; do not use a prod PATH install.
    if workspace_root_from_exe().is_some() {
        return None;
    }
    let path = path_dirs();
    let install_dir = gui_install_dir();
    lookup_gui(&GuiLookup {
        explicit: None,
        sibling: None,
        install_dir: &install_dir,
        path_dirs: &path,
    })
}

fn gui_release_url() -> Result<String> {
    let name = stackr_core::selfupdate::gui_archive_name(std::env::consts::ARCH)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(format!(
        "https://github.com/jasenmichael/stackr/releases/download/v{GUI_VERSION}/{name}"
    ))
}

/// A cargo-installed CLI gets the window from crates.io, at this CLI's version.
fn cargo_gui_command() -> Result<Option<String>> {
    let cargo = stackr_core::selfupdate::plan()
        .map(|p| p.method == InstallMethod::Cargo)
        .unwrap_or(false);
    if !cargo {
        return Ok(None);
    }
    if std::env::consts::OS != "linux" {
        bail!("stackr-gui is Linux only");
    }
    let c = stackr_core::selfupdate::cargo_command(stackr_core::selfupdate::GUI_CRATE, GUI_VERSION)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Some(c))
}

/// Install `stackr-gui` for this CLI version: `cargo install` for a cargo-installed
/// CLI, otherwise the release download into the install dir.
/// `STACKR_GUI_INSTALL` runs that script instead (tests).
fn install_gui_now() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("STACKR_GUI_INSTALL") {
        let path = PathBuf::from(path);
        if !path.is_file() {
            bail!(
                "STACKR_GUI_INSTALL is set but {} is not a file",
                path.display()
            );
        }
        eprintln!("stackr-gui is not installed; running {}", path.display());
        run_install_script(&path)?;
        let install_dir = gui_install_dir();
        let path_dirs = path_dirs();
        return lookup_gui(&GuiLookup {
            explicit: None,
            sibling: None,
            install_dir: &install_dir,
            path_dirs: &path_dirs,
        })
        .with_context(|| {
            format!(
                "install finished but {GUI_BIN} is not in {}",
                install_dir.display()
            )
        });
    }
    if let Some(c) = cargo_gui_command()? {
        eprintln!("stackr-gui is not installed; running {c}");
        run_sh(&c)?;
        return find_installed_gui()
            .with_context(|| format!("`{c}` finished but {GUI_BIN} was not found"));
    }
    let install_dir = gui_install_dir();
    std::fs::create_dir_all(&install_dir)
        .with_context(|| format!("creating {}", install_dir.display()))?;
    let client = stackr_core::check::HttpRegistry::from_env("GITHUB_TOKEN");
    stackr_core::selfupdate::install_gui_release(&client, &install_dir, GUI_VERSION, &mut |l| {
        eprintln!("{l}")
    })
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn launch_gui(dir: Option<&str>, dry_run: bool) -> Result<i32> {
    let explicit = std::env::var_os("STACKR_GUI").map(PathBuf::from);
    if let Some(path) = &explicit
        && !path.is_file()
    {
        bail!("STACKR_GUI is set but {} is not a file", path.display());
    }
    if dry_run {
        if let Some(bin) = find_installed_gui() {
            println!("{}", bin.display());
            return Ok(0);
        }
        if workspace_root_from_exe().is_some() {
            println!("would cargo build -p {GUI_BIN} from workspace, then run it");
            return Ok(0);
        }
        match cargo_gui_command()? {
            Some(c) => println!("would run {c}"),
            None => println!("would download {}", gui_release_url()?),
        }
        return Ok(0);
    }
    let bin = if let Some(bin) = find_installed_gui() {
        bin
    } else if workspace_root_from_exe().is_some() {
        ensure_workspace_package(GUI_BIN)?
    } else {
        install_gui_now()?
    };
    // Icons + .desktop so Wayland/X11 can show the app icon (app_id = stackr-gui).
    let desktop = crate::desktop::ensure_gui_desktop(&bin).ok();
    let from_workspace = workspace_root_from_exe().is_some();
    let use_desktop_launch =
        !from_workspace && explicit.is_none() && dir.is_none() && desktop.is_some();
    if use_desktop_launch
        && let Some(desk) = &desktop
        && crate::desktop::try_launch_desktop(desk)
    {
        // Prod: hand off to the desktop entry (non-blocking). Dev / --dir / STACKR_GUI
        // keep a direct, blocking exec below.
        return Ok(0);
    }
    let mut cmd = std::process::Command::new(&bin);
    if let Some(dir) = dir {
        cmd.arg("--dir").arg(dir);
    }
    let status = cmd
        .status()
        .with_context(|| format!("launching {}", bin.display()))?;
    Ok(status.code().unwrap_or(1))
}

fn conflict(c: ConflictArg) -> OnConflict {
    match c {
        ConflictArg::Refuse => OnConflict::Refuse,
        ConflictArg::Keep => OnConflict::Keep,
        ConflictArg::Replace => OnConflict::Replace,
    }
}

/// §9.2: replaced apps whose install recipe changed and that are installed get a
/// reinstall offer (default: no). Non-interactive runs only mention it.
fn offer_reinstalls(
    sx: &mut Stackr,
    ui: &Ui,
    ids: &[String],
    backups: &[std::path::PathBuf],
) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    refresh_path(sx, ui);
    let installed = sx.installed_map(&ids.iter().cloned().collect());
    for id in ids {
        if !installed.get(id).copied().unwrap_or(false) {
            continue;
        }
        ui.info(&format!("{id}: its install recipe changed; the installed tool keeps working and the new recipe applies at the next update"));
        if !ui.interactive || ui.yes {
            continue;
        }
        let Some(bak) = backups.iter().find(|b| {
            b.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&format!("{id}.md")))
        }) else {
            continue;
        };
        if !inquire::Confirm::new(&format!(
            "Reinstall {id} now (old uninstall, then new install)?"
        ))
        .with_default(false)
        .prompt()?
        {
            continue;
        }
        let old = std::fs::read_to_string(bak)?;
        let plan = sx.plan_reinstall_after_replace(id, &old)?;
        let lock = sx.lock_checked()?;
        let json = ui.json;
        let quiet = ui.quiet;
        let mut sink = |e: &Event| print_event(e, json, quiet);
        let report = sx.execute(
            &plan,
            &lock,
            &mut sink,
            &ExecOpts {
                interactive: true,
                label: "reinstall".into(),
            },
        )?;
        print_summary(ui, &report);
    }
    Ok(())
}

fn print_stack_outcome(ui: &Ui, o: &StackOutcome) {
    for id in &o.sync.added {
        ui.info(&format!("new app from '{}': {id}", o.name));
    }
    for id in &o.sync.replaced {
        ui.info(&format!("replaced: {id}"));
    }
    if !o.sync.kept.is_empty() {
        ui.info(&format!("kept your version of: {}", o.sync.kept.join(", ")));
    }
    for id in &o.took_over {
        ui.info(&format!("took over: {id} (backup written)"));
    }
    for id in &o.skipped {
        ui.info(&format!("skipped existing: {id}"));
    }
    for id in &o.sync.removed_upstream {
        ui.info(&format!(
            "no longer in stack '{}' (left in place): {id}",
            o.name
        ));
    }
    for b in &o.sync.backups {
        ui.info(&format!("backup: {}", b.display()));
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_fetched(
    sx: &mut Stackr,
    ui: &Ui,
    g: &Global,
    f: &stackr_core::stacks::Fetched,
    lock: stackr_core::lock::LockGuard,
    on_conflict: OnConflict,
    replace_all: bool,
    keep_all: bool,
) -> Result<Option<StackOutcome>> {
    for w in &f.warnings {
        ui.warn(w);
    }
    let pv = sx.stack_preview(f);
    if g.dry_run {
        if ui.json {
            println!("{}", serde_json::to_string_pretty(&pv)?);
        } else {
            ui.info(&format!("stack '{}' from {}", pv.name, pv.source));
            for e in &pv.entries {
                ui.info(&format!("  {} {:?}", e.id, e.status));
            }
            for c in &pv.collisions {
                ui.info(&format!("  {} collides ({:?})", c.id, c.owner));
            }
            ui.info("(dry run: nothing changed)");
        }
        return Ok(None);
    }
    let changed: Vec<(String, String)> = pv
        .entries
        .iter()
        .filter(|e| matches!(e.status, CoreStatus::Changed { .. }))
        .map(changed_label)
        .collect();
    show_env_changes(ui, pv.entries.iter());
    let replace = choose_replace(ui, &changed, replace_all, keep_all)?;
    let out = sx.stack_apply(f, &CoreSyncChoices { replace }, on_conflict)?;
    drop(lock);
    print_stack_outcome(ui, &out);
    offer_reinstalls(sx, ui, &out.sync.recipe_changed, &out.sync.backups)?;
    Ok(Some(out))
}

fn stack_cmd(sx: &mut Stackr, ui: &Ui, g: &Global, cmd: StackCmd) -> Result<i32> {
    match cmd {
        StackCmd::List => {
            let st = sx.stacks();
            let cv = stackr_core::coresync::CoreVersionFile::load(&sx.layout.core_version());
            if ui.json {
                let v = serde_json::json!({
                    "core": {"version": cv.version, "apps": cv.ids},
                    "stacks": st.stacks,
                });
                println!("{}", serde_json::to_string_pretty(&v)?);
                return Ok(0);
            }
            let mut t = ui.table();
            t.set_header(vec![
                "NAME", "KIND", "SOURCE", "REF", "SUBDIR", "COMMIT", "APPS", "SYNCED",
            ]);
            t.add_row(vec![
                "core".to_string(),
                "built-in".into(),
                format!("stackr {}", stackr_core::coresync::STACKR_VERSION),
                "-".into(),
                "-".into(),
                "-".into(),
                cv.ids.len().to_string(),
                cv.version.unwrap_or_else(|| "-".into()),
            ]);
            for (name, r) in &st.stacks {
                t.add_row(vec![
                    name.clone(),
                    format!("{:?}", r.kind).to_lowercase(),
                    r.source.clone(),
                    r.git_ref.clone().unwrap_or_else(|| "-".into()),
                    r.subdir.clone().unwrap_or_else(|| "-".into()),
                    r.commit
                        .as_deref()
                        .map(|c| c.chars().take(10).collect())
                        .unwrap_or_else(|| "-".into()),
                    r.apps.len().to_string(),
                    r.synced_at.format("%Y-%m-%d %H:%M").to_string(),
                ]);
            }
            println!("{t}");
            Ok(0)
        }
        StackCmd::Add {
            source,
            git_ref,
            subdir,
            name,
            enable,
            install,
            on_conflict,
            replace_all,
            keep_all,
        } => {
            let cwd = std::env::current_dir()?;
            let src = parse_source(&source, git_ref.as_deref(), subdir.as_deref(), &cwd);
            // Fetch under the lock: the cache/stacks/<key> checkout is shared state.
            let lock = sx.lock_checked()?;
            let f = sx.stack_fetch(&lock, &src, name.as_deref())?;
            if sx.stacks().stacks.contains_key(&f.name) {
                bail!(
                    "stack '{}' is already added; use `stackr stack sync {}`",
                    f.name,
                    f.name
                );
            }
            let Some(out) = sync_fetched(
                sx,
                ui,
                g,
                &f,
                lock,
                conflict(on_conflict),
                replace_all,
                keep_all,
            )?
            else {
                return Ok(0);
            };
            ui.info(&format!(
                "added stack '{}' ({} apps)",
                out.name,
                out.apps.len()
            ));
            let Some(sel) = enable else {
                if ui.json {
                    println!("{}", serde_json::to_string_pretty(&out)?);
                }
                return Ok(0);
            };
            let ids: Vec<String> = match sel.as_str() {
                "all" => out.apps.clone(),
                "default" => {
                    if f.manifest.default.is_empty() {
                        bail!("stack '{}' has no `default` list in stack.yml", f.name);
                    }
                    f.manifest.default.clone()
                }
                list => list
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect(),
            };
            if install {
                refresh_path(sx, ui);
                let plan = sx.plan_install(&ids, &InstallOpts::default())?;
                run_plan(sx, ui, g, plan, "stack-install")
            } else {
                let plan = sx.plan_enable(&ids)?;
                run_plan(sx, ui, g, plan, "stack-enable")
            }
        }
        StackCmd::Sync {
            names,
            on_conflict,
            replace_all,
            keep_all,
        } => {
            let names: Vec<String> = if names.is_empty() {
                sx.stacks().stacks.keys().cloned().collect()
            } else {
                names
            };
            if names.is_empty() {
                ui.info("no external stacks (see `stackr stack add`)");
            }
            let mut outs = Vec::new();
            for n in names {
                if n == stackr_core::stacks::CORE_STACK {
                    core_sync(sx, ui, replace_all, keep_all)?;
                    continue;
                }
                let src = sx.stack_source(&n)?;
                let lock = sx.lock_checked()?;
                let f = sx.stack_fetch(&lock, &src, Some(&n))?;
                if f.name != n {
                    bail!(
                        "stack '{n}' now names itself '{}' in stack.yml; remove and re-add it",
                        f.name
                    );
                }
                if let Some(o) = sync_fetched(
                    sx,
                    ui,
                    g,
                    &f,
                    lock,
                    conflict(on_conflict),
                    replace_all,
                    keep_all,
                )? {
                    if o.sync.added.is_empty()
                        && o.sync.replaced.is_empty()
                        && o.sync.kept.is_empty()
                        && o.took_over.is_empty()
                    {
                        ui.info(&format!("stack '{n}' is up to date"));
                    }
                    outs.push(o);
                }
            }
            if ui.json && !g.dry_run {
                println!("{}", serde_json::to_string_pretty(&outs)?);
            }
            Ok(0)
        }
        StackCmd::Remove { name, purge_files } => {
            if g.dry_run {
                ui.info(&format!("would stop tracking '{name}'"));
                return Ok(0);
            }
            refresh_path(sx, ui);
            let _lock = sx.lock_checked()?;
            let out = sx.stack_remove(&name, purge_files)?;
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&out)?);
            } else {
                ui.info(&format!("stopped tracking stack '{name}'"));
                if !out.deleted.is_empty() {
                    ui.info(&format!("deleted app files: {}", out.deleted.join(", ")));
                }
                if !out.kept.is_empty() {
                    ui.info(&format!(
                        "kept (enabled or installed): {}",
                        out.kept.join(", ")
                    ));
                }
            }
            Ok(0)
        }
    }
}

fn adopt_cmd(
    sx: &mut Stackr,
    ui: &Ui,
    g: &Global,
    ids: &[String],
    reinstall: bool,
    allow_unmanaged: bool,
) -> Result<i32> {
    let _lock = sx.lock_checked()?;
    let results = sx.adopt(ids, reinstall, allow_unmanaged)?;
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    }
    let mut code = 0;
    for r in &results {
        use stackr_core::adopt::AdoptAction;
        match &r.action {
            AdoptAction::Claimed { .. } | AdoptAction::AlreadyManaged { .. } => {
                if !ui.json {
                    ui.info(&r.message);
                }
            }
            AdoptAction::NotInstalled
            | AdoptAction::RefusedForeign { .. }
            | AdoptAction::RefusedUnknown { .. } => {
                if !ui.json {
                    ui.warn(&r.message);
                }
                code = 1;
            }
            AdoptAction::Reinstall { plan, .. } => {
                if !ui.json {
                    ui.info(&r.message);
                }
                let rc = run_plan(sx, ui, g, plan.clone(), "adopt-reinstall")?;
                if rc != 0 {
                    code = rc;
                }
            }
        }
    }
    Ok(code)
}

fn doctor(sx: &mut Stackr, ui: &Ui, g: &Global, fix: bool) -> Result<i32> {
    if !ui.json {
        println!("host: {}", sx.host.compact());
    }
    let (issues, warn) = sx.doctor();
    if let Some(w) = warn {
        ui.warn(&w);
    }
    if ui.json && !fix {
        println!("{}", serde_json::to_string_pretty(&issues)?);
        return Ok(0);
    }
    if issues.is_empty() {
        ui.info("no issues found");
        return Ok(0);
    }
    for i in &issues {
        println!("- {}", i.message);
        if let IssueKind::InvalidApp { errors } = &i.kind {
            for e in errors {
                println!("    {e}");
            }
        }
    }
    if !fix {
        if issues
            .iter()
            .any(|i| i.choices.iter().any(|c| *c != FixChoice::Leave))
        {
            ui.info("run `stackr doctor --fix` to fix these");
        }
        return Ok(0);
    }
    if !ui.interactive && !ui.yes && !g.dry_run {
        bail!(UsageError(
            "doctor --fix needs a terminal to prompt, or --yes to apply the default fixes".into()
        ));
    }
    let fix_ui = Ui { yes: true, ..*ui };
    let mut failed = false;
    for issue in &issues {
        let actionable = issue.choices.iter().any(|c| *c != FixChoice::Leave);
        if !actionable {
            continue;
        }
        let choice = if ui.interactive && !ui.yes {
            let labels: Vec<String> = issue
                .choices
                .iter()
                .map(|c| c.label().to_string())
                .collect();
            let ans = inquire::Select::new(&issue.message, labels.clone()).raw_prompt()?;
            issue.choices[ans.index]
        } else {
            issue.choices[0]
        };
        sx.reload()?;
        match sx.fix_plan(issue, Some(choice))? {
            Fix::Nothing => {}
            Fix::ForgetRecord { app } => {
                if g.dry_run {
                    ui.info(&format!("would forget the install record of '{app}'"));
                } else {
                    sx.forget_record(&app)?;
                    ui.info(&format!("{app}: forgot stackr's install record"));
                }
            }
            Fix::ReleaseClaim { app } => {
                if g.dry_run {
                    ui.info(&format!("would release stackr's claim on '{app}'"));
                } else {
                    sx.release_claim(&app)?;
                    ui.info(&format!("{app}: released claim; kept installed binary"));
                }
            }
            Fix::Adopt { app } => {
                if g.dry_run {
                    ui.info(&format!("would adopt '{app}'"));
                } else if let Err(e) = sx.apply_adopt(&app) {
                    ui.warn(&format!("{app}: adopt failed: {e}"));
                    failed = true;
                } else {
                    ui.info(&format!("{app}: adopted"));
                }
            }
            Fix::CoreSync => {
                if g.dry_run {
                    ui.info("would run core sync");
                } else {
                    core_sync(sx, &fix_ui, false, !ui.interactive)?;
                }
            }
            Fix::Plan { plan } => {
                ui.info(&format!("fix: {} ({})", issue.message, choice.label()));
                if run_plan(sx, &fix_ui, g, plan, "doctor-fix")? != 0 {
                    failed = true;
                }
            }
        }
    }
    Ok(if failed { 3 } else { 0 })
}

fn setup(
    sx: &mut Stackr,
    ui: &Ui,
    g: &Global,
    apps: Option<Vec<String>>,
    purge: Vec<String>,
) -> Result<i32> {
    refresh_path(sx, ui);
    let candidates = sx.setup_candidates();
    // 1. select
    let selection: BTreeSet<String> = match apps {
        Some(list) => list.into_iter().filter(|s| !s.is_empty()).collect(),
        None => {
            if !ui.interactive {
                bail!(UsageError(
                    "setup needs a terminal; for scripts use `stackr setup --apps a,b,c --yes`"
                        .into()
                ));
            }
            let mut rows: Vec<(String, String)> = candidates
                .iter()
                .filter_map(|id| sx.app(id).ok())
                .map(|a| {
                    (
                        a.def.category.clone().unwrap_or_else(|| "other".into()),
                        a.id.clone(),
                    )
                })
                .collect();
            rows.sort();
            let labels: Vec<String> = rows
                .iter()
                .map(|(cat, id)| {
                    let d = sx
                        .app(id)
                        .map(|a| a.def.description.clone())
                        .unwrap_or_default();
                    format!("[{cat}] {id} — {d}")
                })
                .collect();
            let defaults: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, (_, id))| sx.app(id).is_ok_and(|a| a.def.enabled))
                .map(|(i, _)| i)
                .collect();
            ui.multi_select(
                "Select apps (space toggles, enter confirms)",
                &labels,
                &defaults,
            )?
            .into_iter()
            .map(|i| rows[i].1.clone())
            .collect()
        }
    };
    // 2. diff
    let pv = sx.setup_preview(&selection)?;
    if !pv.auto_added.is_empty() {
        ui.info(&format!("dependencies added: {}", pv.auto_added.join(", ")));
    }
    // 3. purges
    let purges: BTreeSet<String> = if !purge.is_empty() || !ui.interactive {
        purge.into_iter().collect()
    } else if !pv.purge_candidates.is_empty() {
        ui.multi_select("Also purge data for…", &pv.purge_candidates, &[])?
            .into_iter()
            .map(|i| pv.purge_candidates[i].clone())
            .collect()
    } else {
        BTreeSet::new()
    };
    // 4–5. confirm and run
    let plan = sx.plan_setup(&selection, &purges)?;
    run_plan(sx, ui, g, plan, "setup")
}

fn status_label(r: &CheckResult) -> String {
    match r.status {
        CheckStatus::UpToDate => "up to date".into(),
        CheckStatus::UpdateAvailable => "update available".into(),
        CheckStatus::Differs => "differs".into(),
        CheckStatus::Ahead => "ahead of latest".into(),
        CheckStatus::Pinned => "pinned (skipped)".into(),
        CheckStatus::NotInstalled => "not installed".into(),
        CheckStatus::UnknownVersion => "installed version unknown".into(),
        CheckStatus::NoCheck => "no check configured".into(),
        CheckStatus::Failed => r.message.clone().unwrap_or_else(|| "check failed".into()),
    }
}

fn run_checks(
    sx: &Stackr,
    ids: &[String],
    refresh: bool,
    ignore_pin: bool,
) -> Result<Vec<CheckResult>> {
    let want_self = ids.iter().any(|i| i == SELF_ID);
    let others: Vec<String> = ids.iter().filter(|i| *i != SELF_ID).cloned().collect();
    let mut results = Vec::new();
    if want_self {
        results.push(sx.check_self());
    }
    if !want_self || !others.is_empty() {
        results.extend(sx.check_with(&others, refresh, ignore_pin)?);
    }
    Ok(results)
}

fn check(sx: &Stackr, ui: &Ui, ids: &[String], refresh: bool, exit_code: bool) -> Result<i32> {
    let results = run_checks(sx, ids, refresh, false)?;
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else if results.is_empty() {
        ui.info("nothing to check (no enabled, installed apps)");
    } else {
        let mut t = ui.table();
        t.set_header(vec!["ID", "CURRENT", "LATEST", "PIN", "STATUS"]);
        for r in &results {
            t.add_row(vec![
                r.id.clone(),
                r.current.clone().unwrap_or_else(|| "-".into()),
                format!(
                    "{}{}",
                    r.latest.clone().unwrap_or_else(|| "-".into()),
                    if r.cached { " (cached)" } else { "" }
                ),
                r.pin.clone().unwrap_or_else(|| "-".into()),
                status_label(r),
            ]);
        }
        println!("{t}");
    }
    if exit_code && results.iter().any(|r| r.has_update()) {
        return Ok(10);
    }
    Ok(0)
}

fn update(
    sx: &mut Stackr,
    ui: &Ui,
    g: &Global,
    ids: &[String],
    ignore_pin: bool,
    refresh: bool,
) -> Result<i32> {
    if ids.iter().any(|i| i == SELF_ID) {
        if ids.len() > 1 {
            bail!(UsageError("run `stackr update stackr` on its own".into()));
        }
        return self_update(sx, ui, g);
    }
    let results = run_checks(sx, ids, refresh, ignore_pin)?;
    for r in results.iter().filter(|r| r.status == CheckStatus::Failed) {
        ui.warn(&format!("{}: {}", r.id, status_label(r)));
    }
    let candidates: Vec<CheckResult> = results.into_iter().filter(|r| r.has_update()).collect();
    if candidates.is_empty() {
        ui.info("everything is up to date");
        return Ok(0);
    }
    let labels: Vec<String> = candidates
        .iter()
        .map(|r| {
            format!(
                "{}  {} -> {}",
                r.id,
                r.current.as_deref().unwrap_or("?"),
                r.latest.as_deref().unwrap_or("?")
            )
        })
        .collect();
    let all: Vec<usize> = (0..candidates.len()).collect();
    let picked = if ui.yes {
        all.clone()
    } else {
        ui.multi_select("Update which apps?", &labels, &all)?
    };
    let selected: Vec<CheckResult> = picked.into_iter().map(|i| candidates[i].clone()).collect();
    let plan = sx.plan_update(&selected, ignore_pin)?;
    run_plan(sx, ui, g, plan, "update")
}

fn self_update(sx: &mut Stackr, ui: &Ui, g: &Global) -> Result<i32> {
    let plan = stackr_core::selfupdate::plan()?;
    let check = sx.check_self();
    if check.status == CheckStatus::Failed {
        bail!(
            "{}",
            check
                .message
                .unwrap_or_else(|| "could not check for a new stackr".into())
        );
    }
    if !check.has_update() {
        ui.info(&format!(
            "stackr {} is up to date",
            check.current.unwrap_or_default()
        ));
        return Ok(0);
    }
    let latest = check.latest.clone().unwrap_or_default();
    let how = match &plan.command {
        Some(c) => format!("run: {c}"),
        None => format!(
            "download the {} release and replace {}",
            latest,
            plan.exe.display()
        ),
    };
    ui.info(&format!(
        "stackr {} -> {latest} (installed via {:?}); will {how}, then run the new binary's `stackr core sync`",
        check.current.as_deref().unwrap_or("?"),
        plan.method
    ));
    if g.dry_run {
        if ui.json {
            println!("{}", serde_json::to_string_pretty(&plan)?);
        }
        ui.info("(dry run: nothing changed)");
        return Ok(0);
    }
    if !ui.confirm("Update stackr?", true)? {
        return Ok(1);
    }
    let lock = sx.lock()?;
    match plan.method {
        // crates.io: the CLI and the window at exactly the version of the latest
        // release whose signed SHA256SUMS verifies.
        InstallMethod::Cargo => {
            let client = sx.client();
            let tag = stackr_core::selfupdate::verified_latest_tag(client.as_ref())?;
            ui.info(&format!(
                "signature ok: release {tag} is signed by the stackr release key"
            ));
            run_sh(&stackr_core::selfupdate::cargo_command(
                stackr_core::selfupdate::CLI_CRATE,
                &tag,
            )?)?;
            if std::env::consts::OS == "linux" {
                run_sh(&stackr_core::selfupdate::cargo_command(
                    stackr_core::selfupdate::GUI_CRATE,
                    &tag,
                )?)?;
            }
        }
        // npm relies on npm's own trust model. Its postinstall also installs the window.
        InstallMethod::Npm => {
            if let Some(c) = &plan.command {
                run_sh(c)?;
            }
        }
        InstallMethod::Release => {
            let work = sx.layout.cache().join("downloads");
            std::fs::create_dir_all(&work)?;
            let client = sx.client();
            stackr_core::selfupdate::update_release_binary(
                client.as_ref(),
                sx.platform,
                &plan.exe,
                &work,
                &mut |l| ui.info(l),
            )?;
            install_matching_gui(sx, ui, &plan.exe, &latest)?;
        }
    }
    drop(lock);
    // Run the *new* binary's core sync so its core apps are used.
    let mut cmd = std::process::Command::new(&plan.exe);
    if let Some(d) = &g.dir {
        cmd.arg("--dir").arg(d);
    }
    cmd.args(["core", "sync"]);
    if !ui.interactive {
        cmd.arg("--keep-all");
    }
    let st = cmd.status()?;
    Ok(if st.success() { 0 } else { 1 })
}

fn run_sh(c: &str) -> Result<()> {
    let st = std::process::Command::new("sh").arg("-c").arg(c).status()?;
    if !st.success() {
        bail!("`{c}` failed ({st})");
    }
    Ok(())
}

/// Linux: install the window from the same release the CLI just updated to.
/// The binary lands next to the CLI. macOS has no window build.
fn install_matching_gui(sx: &Stackr, ui: &Ui, cli: &Path, version: &str) -> Result<()> {
    if std::env::consts::OS != "linux" {
        return Ok(());
    }
    let Some(dest) = cli.parent() else {
        bail!("stackr has no directory to install the window next to");
    };
    ui.info(&format!("installing stackr-gui {version}"));
    let client = sx.client();
    stackr_core::selfupdate::install_gui_release(client.as_ref(), dest, version, &mut |l| {
        ui.info(l)
    })
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(())
}

/// Refresh PATH once so probes match a new terminal.
fn refresh_path(sx: &mut Stackr, ui: &Ui) {
    if let Err(w) = sx.refresh_path()
        && ui.verbose
    {
        ui.warn(&w);
    }
}

/// What the user needs to know before a run that uses sudo.
pub fn sudo_notice(ui: &Ui, apps: &[String]) -> String {
    let list = apps.join(", ");
    if ui.interactive {
        format!(
            "these apps' commands call sudo: {list}. stackr runs `sudo -v` before the first of them; \
             that one cached sudo ticket then covers EVERY later step in this run (any app's commands \
             can use it, not just these). stackr runs `sudo -k` at the end."
        )
    } else {
        format!(
            "these apps' commands call sudo: {list}. This run is non-interactive, so a cached sudo ticket \
             is required (run `sudo -v` first), and it covers EVERY step in this run, not just these apps."
        )
    }
}

pub fn print_plan(ui: &Ui, plan: &Plan) {
    if !plan.enable.is_empty() {
        ui.info(&format!("enable:  {}", plan.enable.join(", ")));
    }
    if !plan.disable.is_empty() {
        ui.info(&format!("disable: {}", plan.disable.join(", ")));
    }
    for (i, st) in plan.steps.iter().enumerate() {
        let cmd = st.command.display();
        let first = cmd.lines().next().unwrap_or("");
        let more = if cmd.lines().count() > 1 { " …" } else { "" };
        ui.info(&format!(
            "  {}. {} {} {}",
            i + 1,
            ui.bold(&st.action.to_string()),
            ui.bold(&st.app),
            ui.dim_text(&format!("({}) — {first}{more}", st.reason))
        ));
    }
    for n in &plan.notes {
        ui.info(&format!("note: {n}"));
    }
    if !plan.sudo_apps.is_empty() {
        ui.warn(&sudo_notice(ui, &plan.sudo_apps));
    }
}

/// Print, confirm and execute a plan; prints the summary. Returns the exit code.
pub fn run_plan(sx: &mut Stackr, ui: &Ui, g: &Global, plan: Plan, label: &str) -> Result<i32> {
    if g.dry_run {
        if ui.json {
            println!("{}", serde_json::to_string_pretty(&plan)?);
        } else {
            print_plan(ui, &plan);
            if plan.is_empty() {
                ui.info("nothing to do");
            }
            ui.info("(dry run: nothing changed)");
        }
        return Ok(0);
    }
    if plan.is_empty() {
        for n in &plan.notes {
            ui.info(&format!("note: {n}"));
        }
        ui.info("nothing to do");
        return Ok(0);
    }
    print_plan(ui, &plan);
    if !plan.steps.is_empty() && !ui.confirm("Proceed?", true)? {
        ui.info("aborted");
        return Ok(1);
    }
    // A window has no terminal. When it opts in (SUDO_STDIN_ENV=1) it reads
    // `sudo needed: <id>` from stderr and writes the password back on stdin. A plain
    // pipe is never read as a password. A real terminal still lets `sudo -v` ask.
    if std::env::var(SUDO_STDIN_ENV).as_deref() == Ok("1")
        && stdin_is_pipe()
        && !plan.sudo_apps.is_empty()
    {
        let id = plan.sudo_apps.join(",");
        feed_sudo_password(&id)?;
    }
    let lock = sx.lock_checked()?;
    let json = ui.json;
    let quiet = ui.quiet;
    let mut sink = |e: &Event| print_event(e, json, quiet);
    let report = sx.execute(
        &plan,
        &lock,
        &mut sink,
        &ExecOpts {
            interactive: ui.interactive,
            label: label.to_string(),
        },
    )?;
    drop(lock);
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_summary(ui, &report);
    }
    if report.path_changed && !plan.steps.is_empty() {
        ui.info("PATH changed — open a new terminal or run: exec $SHELL");
    }
    Ok(if report.any_failed() { 3 } else { 0 })
}

fn print_event(e: &Event, json: bool, quiet: bool) {
    match e {
        Event::StepStarted { app, action, .. } if !quiet => eprintln!("==> {action} {app}"),
        Event::Output { app, line, .. } if !quiet => {
            if json {
                eprintln!("[{app}] {line}");
            } else {
                println!("[{app}] {line}");
            }
        }
        Event::PathRefreshed {
            warning: Some(w), ..
        } => eprintln!("warning: {w}"),
        Event::StepFinished {
            app,
            action,
            status: StepStatus::Failed,
            message,
            ..
        } => {
            eprintln!(
                "{app}: {action} failed{}",
                message
                    .as_ref()
                    .map(|m| format!(": {m}"))
                    .unwrap_or_default()
            )
        }
        _ => {}
    }
}

fn print_summary(ui: &Ui, r: &RunReport) {
    if r.results.is_empty() {
        if !r.enabled.is_empty() {
            ui.info(&format!("enabled: {}", r.enabled.join(", ")));
        }
        if !r.disabled.is_empty() {
            ui.info(&format!("disabled: {}", r.disabled.join(", ")));
        }
        return;
    }
    let mut t = ui.table();
    t.set_header(vec!["APP", "ACTION", "RESULT", "TIME", "MESSAGE"]);
    for x in &r.results {
        t.add_row(vec![
            x.app.clone(),
            x.action.to_string(),
            match x.status {
                StepStatus::Ok => "ok".to_string(),
                StepStatus::Failed => "FAILED".to_string(),
                StepStatus::Skipped => "skipped".to_string(),
            },
            format!("{:.1}s", x.duration_ms as f64 / 1000.0),
            x.message.clone().unwrap_or_default(),
        ]);
    }
    eprintln!("{t}");
    eprintln!(
        "{} ok, {} failed, {} skipped",
        r.count(StepStatus::Ok),
        r.count(StepStatus::Failed),
        r.count(StepStatus::Skipped)
    );
    if let Some(l) = &r.log_file {
        eprintln!("log: {}", l.display());
    }
}

fn warn_if_root(ui: &Ui) {
    if stackr_core::exec::is_root() {
        ui.warn("running as root: stackr is a user-level tool and app commands will run as root");
    }
}

/// First run: copy core apps in. Version mismatch: sync when interactive, else notice.
fn startup_sync(sx: &mut Stackr, ui: &Ui, cmd: &Command) -> Result<()> {
    if matches!(cmd, Command::Core { .. }) {
        return Ok(());
    }
    if sx.is_first_run() {
        let out = sx.apply_core_sync(&CoreSyncChoices::default())?;
        ui.info(&format!(
            "first run: copied {} core apps (all disabled) into {}",
            out.added.len(),
            sx.layout.apps().display()
        ));
        return Ok(());
    }
    if sx.core_version_mismatch() {
        if ui.interactive && !ui.json {
            ui.info("core apps from a different stackr version found; running core sync");
            core_sync(sx, ui, false, false)?;
        } else {
            ui.info(&format!(
                "notice: core apps were synced by a different stackr version; run `stackr core sync` (stackr {})",
                stackr_core::coresync::STACKR_VERSION
            ));
        }
    }
    Ok(())
}

fn list(sx: &Stackr, ui: &Ui, enabled: bool, disabled: bool, installed: bool) -> Result<i32> {
    let mut sx = sx.clone();
    if let Err(w) = sx.refresh_path()
        && ui.verbose
    {
        ui.warn(&w);
    }
    let rows: Vec<_> = sx
        .status(&[])?
        .into_iter()
        .filter(|r| {
            (!enabled || r.enabled) && (!disabled || !r.enabled) && (!installed || r.installed)
        })
        .collect();
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else if rows.is_empty() {
        ui.info("no apps");
    } else {
        println!("{}", render::list_table(ui, &rows));
    }
    Ok(0)
}

#[allow(clippy::too_many_arguments)]
fn override_cmd(
    sx: &Stackr,
    ui: &Ui,
    g: &Global,
    id: &str,
    mode: OverrideModeArg,
    provider: Option<String>,
    path: Option<String>,
    reason: Option<String>,
) -> Result<i32> {
    sx.app(id)?;
    let mode = match mode {
        OverrideModeArg::Provider => stackr_core::userconfig::OverrideMode::Provider,
        OverrideModeArg::Local => stackr_core::userconfig::OverrideMode::Local,
        OverrideModeArg::External => stackr_core::userconfig::OverrideMode::External,
    };
    let app_override = stackr_core::userconfig::AppOverride {
        mode,
        provider,
        path,
        reason,
    };
    app_override.validate()?;
    if mode == stackr_core::userconfig::OverrideMode::Provider {
        let app = sx.app(id)?;
        stackr_core::provider::select_source_with_override(
            &app.def,
            &sx.settings.providers,
            &sx.host,
            app_override.provider.as_deref(),
        )
        .map_err(anyhow::Error::msg)?;
    }
    let config_path = sx.layout.app_user_config(id);
    if !g.dry_run {
        let _lock = sx.lock_checked()?;
        let mut config = stackr_core::userconfig::load_for(&sx.layout, id)?;
        config.override_config = Some(app_override.clone());
        stackr_core::userconfig::save_for(&sx.layout, id, &config)?;
    }
    if ui.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "id": id,
                "file": config_path,
                "override": app_override,
                "dry_run": g.dry_run,
            }))?
        );
    } else {
        println!("{id}: override {}", app_override.label());
        if g.dry_run {
            ui.info("dry run: user config was not changed");
        }
    }
    Ok(0)
}

fn info(sx: &Stackr, ui: &Ui, id: &str) -> Result<i32> {
    let mut sx = sx.clone();
    let _ = sx.refresh_path();
    let st = sx.status_of(id)?;
    let app = sx.app(id)?;
    let r = sx.resolved(id)?;
    let source_kind = sx.selected_source_for(id, &app.def)?.kind();
    if ui.json {
        let v = serde_json::json!({
            "id": id,
            "file": app.file,
            "frontmatter": app.def,
            "resolved": r,
            "override": st.override_config.clone(),
            "status": st,
            "body": app.body,
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(0);
    }
    let d = &app.def;
    println!("{} ({})", ui.bold(&d.label), id);
    println!("{}", d.description);
    println!();
    let mut kv: Vec<(&str, String)> = vec![
        ("file", app.file.display().to_string()),
        ("source", source_kind.to_string()),
        ("enabled", crate::ui::yes_no(d.enabled).into()),
        ("installed", crate::ui::yes_no(st.installed).into()),
    ];
    if let Some(app_override) = &st.override_config {
        kv.push(("override", app_override.label()));
    }
    let opt = |o: &Option<String>| o.clone();
    for (k, v) in [
        ("version", st.version.clone()),
        ("pin", opt(&d.pin)),
        ("category", opt(&d.category)),
        ("repo", opt(&d.repo)),
        ("website", opt(&d.website)),
    ] {
        if let Some(v) = v {
            kv.push((k, v));
        }
    }
    for (k, v) in [
        ("depends", &d.depends),
        ("platforms", &d.platforms),
        ("docs", &d.docs),
        ("tags", &d.tags),
    ] {
        if !v.is_empty() {
            kv.push((k, v.join(", ")));
        }
    }
    if !d.exposes.is_empty() {
        kv.push(("exposes", d.format_exposes()));
    }
    if d.sudo {
        kv.push(("sudo", "yes (commands call sudo)".into()));
    }
    if !d.services.is_empty() {
        let services = d
            .services
            .iter()
            .map(|s| {
                let label = s.label.as_deref().unwrap_or(s.id.as_str());
                let kind = match s.kind {
                    stackr_core::app::ServiceType::Webui => "webui",
                    stackr_core::app::ServiceType::Api => "api",
                    stackr_core::app::ServiceType::Openapi => "openapi",
                    stackr_core::app::ServiceType::Mcp => "mcp",
                };
                match s.port {
                    Some(p) => format!("{label} ({kind}, :{p})"),
                    None => format!("{label} ({kind})"),
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        kv.push(("services", services));
    }
    for (k, v) in kv {
        println!("  {:<10} {v}", format!("{k}:"));
    }
    if !st.errors.is_empty() {
        println!("\n{}", ui.red("invalid:"));
        for e in &st.errors {
            println!("  - {e}");
        }
    }
    println!("\n{}", ui.bold("commands (after source defaults)"));
    let show = |name: &str, c: Option<String>| {
        if let Some(c) = c {
            let mut lines = c.lines();
            println!(
                "  {:<10} {}",
                format!("{name}:"),
                lines.next().unwrap_or("")
            );
            for l in lines {
                println!("  {:<10} {l}", "");
            }
        }
    };
    show("pre", app.def.pre_install.clone());
    show("install", r.install.as_ref().map(|c| c.display()));
    show("setup", app.def.setup.clone());
    show("post", app.def.post_install.clone());
    show("update", r.update.as_ref().map(|c| c.display()));
    show("uninstall", r.uninstall.as_ref().map(|c| c.display()));
    show("purge", r.purge.as_ref().map(|c| c.display()));
    show("version", r.version.as_ref().map(|c| c.display()));
    show("check", r.check.as_ref().map(|c| c.key()));
    show("env", (!r.env.is_empty()).then(|| r.env.join("\n")));
    if !app.body.trim().is_empty() {
        println!();
        println!("{}", render::markdown(ui, &app.body));
    }
    Ok(0)
}

fn app_cmd(sx: &mut Stackr, ui: &Ui, g: &Global, cmd: AppCmd) -> Result<i32> {
    match cmd {
        AppCmd::New { id } => {
            let p = sx.app_new(&id)?;
            println!("{}", p.display());
            ui.info(&format!("edit it, then run: stackr app validate {id}"));
            Ok(0)
        }
        AppCmd::Validate { ids } => {
            let v = sx.validate(&ids)?;
            let bad = v.iter().filter(|x| !x.valid).count();
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&v)?);
            } else {
                for x in &v {
                    if x.valid {
                        println!("{} {}", ui.green("ok"), x.id);
                    } else {
                        println!("{} {} ({})", ui.red("invalid"), x.id, x.file.display());
                        for e in &x.errors {
                            println!("  - {e}");
                        }
                    }
                    for warn in &x.warnings {
                        println!("  {} {warn}", ui.yellow("warning:"));
                    }
                }
            }
            Ok(if bad > 0 { 1 } else { 0 })
        }
        AppCmd::Path { id } => {
            println!("{}", sx.app_path(&id)?.display());
            Ok(0)
        }
        AppCmd::Edit { id } => {
            let p = sx.app_path(&id)?;
            let editor = std::env::var("VISUAL")
                .or_else(|_| std::env::var("EDITOR"))
                .unwrap_or_else(|_| "vi".into());
            let st = std::process::Command::new("sh")
                .arg("-c")
                .arg(format!("{editor} \"$1\""))
                .arg("sh")
                .arg(&p)
                .status()
                .with_context(|| format!("starting editor '{editor}'"))?;
            Ok(if st.success() { 0 } else { 1 })
        }
        AppCmd::Pin { id, version, clear } => {
            if version.is_none() && !clear {
                bail!(UsageError("give a version or --clear".into()));
            }
            let _lock = sx.lock_checked()?;
            sx.set_pin(&id, if clear { None } else { version.clone() })?;
            ui.info(&match version {
                Some(v) if !clear => format!("{id}: pinned to {v}"),
                _ => format!("{id}: pin cleared"),
            });
            Ok(0)
        }
        AppCmd::Diff { id } => match sx.app_diff(&id)? {
            None => {
                ui.info(&format!(
                    "{id}: identical to the core version (ignoring enabled/pin)"
                ));
                Ok(0)
            }
            Some(d) => {
                print!("{d}");
                Ok(0)
            }
        },
        AppCmd::Reset { id } => {
            if sx.app_diff(&id)?.is_none() {
                ui.info(&format!("{id}: already identical to the core version"));
                return Ok(0);
            }
            if g.dry_run {
                ui.info(&format!("would reset {id} to the core version"));
                return Ok(0);
            }
            if !ui.confirm(
                &format!("Replace {id} with the core version (enabled/pin kept, backup written)?"),
                false,
            )? {
                return Ok(1);
            }
            let _lock = sx.lock_checked()?;
            let bak = sx.app_reset(&id)?;
            ui.info(&format!(
                "{id}: reset to core version (backup: {})",
                bak.display()
            ));
            Ok(0)
        }
    }
}

/// Choose which changed apps to replace (prompt, or flags / non-interactive keep).
fn choose_replace(
    ui: &Ui,
    changed: &[(String, String)],
    replace_all: bool,
    keep_all: bool,
) -> Result<std::collections::BTreeSet<String>> {
    if replace_all {
        return Ok(changed.iter().map(|(id, _)| id.clone()).collect());
    }
    if keep_all || !ui.interactive || changed.is_empty() {
        return Ok(Default::default());
    }
    ui.info("Some apps changed upstream. Selected apps are replaced (a backup is written; enabled/pin kept). View changes with `stackr app diff <id>`.");
    let opts: Vec<String> = changed.iter().map(|(_, l)| l.clone()).collect();
    Ok(ui
        .multi_select("Replace which apps?", &opts, &[])?
        .into_iter()
        .map(|i| changed[i].0.clone())
        .collect())
}

fn changed_label(e: &stackr_core::coresync::CoreSyncEntry) -> (String, String) {
    let en = if e.enabled == Some(true) {
        "enabled"
    } else {
        "disabled"
    };
    let rc = matches!(
        e.status,
        CoreStatus::Changed {
            recipe_changed: true,
            ..
        }
    );
    let env = matches!(&e.status, CoreStatus::Changed { env_diff, .. } if !env_diff.is_empty());
    (
        e.id.clone(),
        format!(
            "{} ({en}{}{})",
            e.id,
            if rc { ", install recipe changed" } else { "" },
            if env { ", env.sh lines change" } else { "" }
        ),
    )
}

/// Print how replacing would change each app's `env.sh` lines (they run in every new
/// shell, so they're shown even though `app diff` has the full picture).
fn show_env_changes<'a>(
    ui: &Ui,
    entries: impl IntoIterator<Item = &'a stackr_core::coresync::CoreSyncEntry>,
) {
    for e in entries {
        if let CoreStatus::Changed { env_diff, .. } = &e.status
            && !env_diff.is_empty()
        {
            ui.info(&format!(
                "{}: replacing changes its env.sh lines (run in every new shell):",
                e.id
            ));
            for l in env_diff {
                ui.info(&format!("    {l}"));
            }
        }
    }
}

fn core_sync(sx: &mut Stackr, ui: &Ui, replace_all: bool, keep_all: bool) -> Result<i32> {
    let report = sx.core_sync_preview();
    let changed: Vec<(String, String)> = report.changed().into_iter().map(changed_label).collect();
    show_env_changes(ui, report.changed());
    for (id, st) in &report.owned_by_stack {
        ui.info(&format!(
            "core app '{id}' is owned by stack '{st}'; skipped"
        ));
    }
    let replace = choose_replace(ui, &changed, replace_all, keep_all)?;
    let lock = sx.lock_checked()?;
    let out = sx.apply_core_sync(&CoreSyncChoices { replace })?;
    drop(lock);
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(0);
    }
    for id in &out.added {
        ui.info(&format!("new core app: {id}"));
    }
    for id in &out.replaced {
        ui.info(&format!("replaced: {id} (backup: apps/{id}/{id}.md.bak)"));
    }
    if !out.kept.is_empty() {
        ui.info(&format!("kept your version of: {}", out.kept.join(", ")));
    }
    for id in &out.removed_upstream {
        ui.info(&format!("no longer a core app (left in place): {id}"));
    }
    offer_reinstalls(sx, ui, &out.recipe_changed, &out.backups)?;
    if out.added.is_empty() && out.replaced.is_empty() && out.kept.is_empty() {
        ui.info("core apps are up to date");
    }
    Ok(0)
}

fn search_backends<'a>(
    client: &'a dyn stackr_core::check::RegistryClient,
) -> (
    stackr_core::pkgsearch::probes::NpmExact<'a>,
    stackr_core::pkgsearch::probes::CargoExact<'a>,
    stackr_core::pkgsearch::probes::NixExact<'a>,
    stackr_core::pkgsearch::probes::BrewExact,
    stackr_core::pkgsearch::probes::FlatpakExact,
    stackr_core::pkgsearch::probes::AptCache,
    stackr_core::pkgsearch::probes::DnfSearch,
    stackr_core::pkgsearch::probes::PacmanSearch,
    stackr_core::pkgsearch::probes::ApkSearch,
) {
    use stackr_core::pkgsearch::probes;
    (
        probes::NpmExact { client },
        probes::CargoExact { client },
        probes::NixExact { client },
        probes::BrewExact,
        probes::FlatpakExact,
        probes::AptCache,
        probes::DnfSearch,
        probes::PacmanSearch,
        probes::ApkSearch,
    )
}

fn search_cmd(sx: &Stackr, ui: &Ui, query: &str) -> Result<i32> {
    use stackr_core::pkgsearch;
    let client = sx.client();
    let (npm, cargo, nix, brew, flatpak, apt, dnf, pacman, apk) = search_backends(client.as_ref());
    let backends: Vec<&dyn pkgsearch::SearchBackend> = vec![
        &npm, &cargo, &nix, &brew, &flatpak, &apt, &dnf, &pacman, &apk,
    ];
    let hits = pkgsearch::search(query, &sx.host, &backends, Some(&sx.registry))?;
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&hits)?);
    } else if hits.is_empty() {
        ui.info("no matches");
    } else {
        for hit in &hits {
            let ver = hit.version.as_deref().unwrap_or("-");
            let installed = if hit.manager_installed {
                "installed"
            } else {
                "not-installed"
            };
            let desc = hit.description.as_deref().unwrap_or("");
            println!(
                "{:<12} {:<24} {:<10} {:<14} {desc}",
                hit.provider, hit.name, ver, installed
            );
        }
    }
    Ok(0)
}

fn install_package_cmd(
    sx: &mut Stackr,
    ui: &Ui,
    g: &Global,
    name: &str,
    provider: Option<&str>,
) -> Result<i32> {
    use stackr_core::pkginstall;
    let client = sx.client();
    let (npm, cargo, nix, brew, flatpak, apt, dnf, pacman, apk) = search_backends(client.as_ref());
    let backends: Vec<&dyn stackr_core::pkgsearch::SearchBackend> = vec![
        &npm, &cargo, &nix, &brew, &flatpak, &apt, &dnf, &pacman, &apk,
    ];
    let Some((resolution, plan)) = pkginstall::plan_install_package_via(
        name,
        provider,
        &sx.settings.providers,
        &sx.host,
        &backends,
    )?
    else {
        match provider {
            Some(p) => ui.warn(&format!(
                "provider '{p}' is not active on this host or cannot supply '{name}'"
            )),
            None => ui.warn(&format!(
                "no provider in prefer/active list can supply '{name}'"
            )),
        }
        return Ok(2);
    };
    if ui.json && g.dry_run {
        println!(
            "{}",
            serde_json::json!({
                "resolution": resolution,
                "plan": plan,
            })
        );
        return Ok(0);
    }
    let code = run_plan(sx, ui, g, plan, "install-package")?;
    if code == 0 && !g.dry_run {
        sx.state
            .record_adoption(&resolution.name, Some(resolution.owner.clone()));
        sx.state.save(&sx.layout.state())?;
        if !ui.json {
            ui.info(&format!(
                "recorded ownership of '{}' via {}",
                resolution.name, resolution.provider
            ));
        }
    }
    Ok(code)
}

fn apply_cmd(sx: &mut Stackr, ui: &Ui, g: &Global) -> Result<i32> {
    use stackr_core::pkginstall;
    let packages = sx.settings.packages.clone();
    if packages.is_empty() {
        if ui.json {
            println!("{}", serde_json::json!({ "ok": true, "packages": [] }));
        } else {
            ui.info("packages: (empty) — nothing to apply");
        }
        return Ok(0);
    }
    let client = sx.client();
    let (npm, cargo, nix, brew, flatpak, apt, dnf, pacman, apk) = search_backends(client.as_ref());
    let backends: Vec<&dyn stackr_core::pkgsearch::SearchBackend> = vec![
        &npm, &cargo, &nix, &brew, &flatpak, &apt, &dnf, &pacman, &apk,
    ];
    let mut combined = stackr_core::plan::Plan::default();
    let mut resolutions = Vec::new();
    let mut missing = Vec::new();
    let bootstrap_nix = pkginstall::needs_nix_bootstrap(&sx.settings.providers, &sx.host);
    if bootstrap_nix {
        combined
            .notes
            .push("nix preferred/enabled but missing — will install core nix app first".into());
        let nix_plan = sx.plan_install(&["nix".into()], &InstallOpts::default())?;
        combined.enable.extend(nix_plan.enable);
        combined.notes.extend(nix_plan.notes);
        combined.sudo_apps.extend(nix_plan.sudo_apps);
        let base = combined.steps.len();
        for mut step in nix_plan.steps {
            step.after = step.after.into_iter().map(|i| i + base).collect();
            combined.steps.push(step);
        }
    }
    for name in &packages {
        match pkginstall::plan_install_package(name, &sx.settings.providers, &sx.host, &backends)? {
            Some((resolution, plan)) => {
                combined.notes.extend(plan.notes);
                combined.sudo_apps.extend(plan.sudo_apps);
                let base = combined.steps.len();
                for mut step in plan.steps {
                    step.after = step.after.into_iter().map(|i| i + base).collect();
                    combined.steps.push(step);
                }
                resolutions.push(resolution);
            }
            None => missing.push(name.clone()),
        }
    }
    if !missing.is_empty() {
        for name in &missing {
            ui.warn(&format!("unresolved package: {name}"));
        }
        if resolutions.is_empty() {
            return Ok(2);
        }
    }
    if ui.json && g.dry_run {
        println!(
            "{}",
            serde_json::json!({
                "resolutions": resolutions,
                "missing": missing,
                "plan": combined,
            })
        );
        return Ok(0);
    }
    let code = run_plan(sx, ui, g, combined, "apply")?;
    if code == 0 && !g.dry_run {
        for resolution in &resolutions {
            sx.state
                .record_adoption(&resolution.name, Some(resolution.owner.clone()));
        }
        sx.state.save(&sx.layout.state())?;
        if !ui.json {
            ui.info(&format!("applied {} package(s)", resolutions.len()));
        }
    }
    Ok(if missing.is_empty() { code } else { 2 })
}

fn providers_cmd(ui: &Ui, g: &Global, cmd: &ProvidersCmd) -> Result<i32> {
    let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let yml_path = dir.join("stackr.yml");
    let yml_text = std::fs::read_to_string(&yml_path).unwrap_or_default();
    let mut settings = stackr_core::settings::Settings::load(&yml_path)?;
    match cmd {
        ProvidersCmd::Prefer { order } => {
            if order.is_empty() {
                if ui.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&settings.providers.prefer)?
                    );
                } else if settings.providers.prefer.is_empty() {
                    println!("providers.prefer: (empty — recipe/source order)");
                } else {
                    for (i, id) in settings.providers.prefer.iter().enumerate() {
                        println!("{}. {id}", i + 1);
                    }
                }
                return Ok(0);
            }
            let cleaned: Vec<String> = order
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if cleaned.is_empty() {
                anyhow::bail!("prefer order required");
            }
            settings.providers.prefer = cleaned.clone();
            if g.dry_run {
                if ui.json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "ok": true,
                            "dry_run": true,
                            "prefer": cleaned,
                        })
                    );
                } else {
                    ui.info(&format!(
                        "would set providers.prefer to {}",
                        cleaned.join(", ")
                    ));
                }
                return Ok(0);
            }
            stackr_core::settings::write_providers(&yml_path, &yml_text, &settings.providers)?;
            if ui.json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": true,
                        "prefer": cleaned,
                    })
                );
            } else {
                ui.info(&format!("wrote providers.prefer → {}", cleaned.join(", ")));
            }
            Ok(0)
        }
    }
}

fn packages_cmd(ui: &Ui, g: &Global, cmd: &PackagesCmd) -> Result<i32> {
    let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let yml_path = dir.join("stackr.yml");
    let yml_text = std::fs::read_to_string(&yml_path).unwrap_or_default();
    let settings = stackr_core::settings::Settings::load(&yml_path)?;
    match cmd {
        PackagesCmd::List => {
            if ui.json {
                println!("{}", serde_json::to_string_pretty(&settings.packages)?);
            } else if settings.packages.is_empty() {
                println!("packages: (empty)");
            } else {
                for name in &settings.packages {
                    println!("{name}");
                }
            }
            Ok(0)
        }
        PackagesCmd::Add { name } | PackagesCmd::Remove { name } => {
            let name = name.trim();
            if name.is_empty() {
                anyhow::bail!("package name required");
            }
            let updated = match cmd {
                PackagesCmd::Add { .. } => stackr_core::settings::add_package_yaml(&yml_text, name),
                PackagesCmd::Remove { .. } => {
                    stackr_core::settings::remove_package_yaml(&yml_text, name)
                }
                PackagesCmd::List => unreachable!(),
            };
            if updated == yml_text {
                if ui.json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "ok": true,
                            "changed": false,
                            "packages": settings.packages,
                        })
                    );
                } else {
                    ui.info("no change");
                }
                return Ok(0);
            }
            if g.dry_run {
                if ui.json {
                    let next = stackr_core::settings::Settings::parse(&updated)
                        .unwrap_or_default()
                        .packages;
                    println!(
                        "{}",
                        serde_json::json!({
                            "ok": true,
                            "dry_run": true,
                            "packages": next,
                        })
                    );
                } else {
                    ui.info(&format!("would write {}", yml_path.display()));
                }
                return Ok(0);
            }
            let next = stackr_core::settings::Settings::parse(&updated)
                .map_err(|m| anyhow::anyhow!("{m}"))?
                .packages;
            stackr_core::settings::write_packages(&yml_path, &yml_text, &next)?;
            if ui.json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": true,
                        "changed": true,
                        "packages": next,
                    })
                );
            } else {
                ui.info(&format!("wrote {}", yml_path.display()));
            }
            Ok(0)
        }
    }
}

fn skills_cmd(ui: &Ui, g: &Global, cmd: &SkillsCmd) -> Result<i32> {
    use stackr_core::skills::{self, SkillsOp};
    let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let yml_path = dir.join("stackr.yml");
    let yml_text = std::fs::read_to_string(&yml_path).unwrap_or_default();
    let settings = stackr_core::settings::Settings::load(&yml_path)?;
    let path_env = std::env::var("PATH").unwrap_or_default();
    let op = match cmd {
        SkillsCmd::Install | SkillsCmd::Sync => SkillsOp::Sync,
        SkillsCmd::List => SkillsOp::List,
        SkillsCmd::Add { package } => SkillsOp::Add(package.clone()),
        SkillsCmd::Remove { package } => SkillsOp::Remove(package.clone()),
        SkillsCmd::Update { names } => SkillsOp::Update(names.clone()),
    };
    let plan = skills::plan(op, &settings, &yml_path, &yml_text, &path_env);
    if ui.json {
        println!("{}", serde_json::to_string_pretty(&plan)?);
        if matches!(cmd, SkillsCmd::List) {
            return Ok(0);
        }
    } else {
        for n in &plan.notes {
            ui.info(n);
        }
        if matches!(cmd, SkillsCmd::List) {
            if settings.skills.is_empty() {
                ui.info("skills: (empty)");
            } else {
                for s in &settings.skills {
                    ui.info(&format!("skills: {s}"));
                }
            }
            for name in skills::names() {
                ui.info(&format!("stackr skill: {name}"));
            }
            return Ok(0);
        }
        if let Some(w) = &plan.stackr_yml {
            ui.info(&format!("{} ({})", w.reason, w.path.display()));
        }
        for c in &plan.commands {
            ui.info(&format!("{}: {}", c.reason, c.argv.join(" ")));
        }
    }
    if g.dry_run {
        return Ok(0);
    }
    if plan.need_node && !plan.commands.is_empty() {
        ui.warn("node/npx not on PATH. Install Node (`stackr install node --yes`) then re-run.");
        return Ok(2);
    }
    if let Some(w) = &plan.stackr_yml {
        if let Some(parent) = w.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&w.path, w.text.as_bytes())
            .with_context(|| format!("writing {}", w.path.display()))?;
        ui.info(&format!("wrote {}", w.path.display()));
    }
    for c in &plan.commands {
        let status = std::process::Command::new(&c.argv[0])
            .args(&c.argv[1..])
            .status()?;
        if !status.success() {
            ui.warn(&format!(
                "command failed ({}): {}",
                status.code().unwrap_or(-1),
                c.argv.join(" ")
            ));
            return Ok(status.code().unwrap_or(1));
        }
    }
    Ok(0)
}

#[cfg(test)]
mod gui_lookup_tests {
    use super::*;

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, b"bin").unwrap();
    }

    #[test]
    fn lookup_prefers_explicit_then_sibling_then_install_dir_then_path() {
        let tmp = tempfile::tempdir().unwrap();
        let explicit = tmp.path().join("explicit");
        let sibling = tmp.path().join("sibling");
        let install = tmp.path().join("install");
        let path_dir = tmp.path().join("path");
        touch(&explicit);
        touch(&sibling.join(GUI_BIN));
        touch(&install.join(GUI_BIN));
        touch(&path_dir.join(GUI_BIN));
        let path_dirs = vec![path_dir.clone()];
        let found = lookup_gui(&GuiLookup {
            explicit: Some(&explicit),
            sibling: Some(&sibling.join(GUI_BIN)),
            install_dir: &install,
            path_dirs: &path_dirs,
        })
        .unwrap();
        assert_eq!(found, explicit);

        let found = lookup_gui(&GuiLookup {
            explicit: None,
            sibling: Some(&sibling.join(GUI_BIN)),
            install_dir: &install,
            path_dirs: &path_dirs,
        })
        .unwrap();
        assert_eq!(found, sibling.join(GUI_BIN));

        let found = lookup_gui(&GuiLookup {
            explicit: None,
            sibling: None,
            install_dir: &install,
            path_dirs: &path_dirs,
        })
        .unwrap();
        assert_eq!(found, install.join(GUI_BIN));

        let found = lookup_gui(&GuiLookup {
            explicit: None,
            sibling: None,
            install_dir: &tmp.path().join("missing"),
            path_dirs: &path_dirs,
        })
        .unwrap();
        assert_eq!(found, path_dir.join(GUI_BIN));
    }

    #[test]
    fn install_script_then_the_binary_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        let install = tmp.path().join("bin");
        let script = tmp.path().join("install-gui.sh");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nmkdir -p '{}'\nprintf 'bin' > '{}/stackr-gui'\n",
                install.display(),
                install.display()
            ),
        )
        .unwrap();
        run_install_script(&script).unwrap();
        let found = lookup_gui(&GuiLookup {
            explicit: None,
            sibling: None,
            install_dir: &install,
            path_dirs: &[],
        })
        .unwrap();
        assert_eq!(found, install.join(GUI_BIN));
    }
}
