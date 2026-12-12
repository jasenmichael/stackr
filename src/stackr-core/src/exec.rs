//! Executing plans (§6.1, §6.3–6.6).

use crate::error::{IoContext, Result};
use crate::events::{Event, EventSink, Stream};
use crate::lock::LockGuard;
use crate::plan::{Action, Plan, RunReport, StepResult, StepStatus};
use crate::source::Cmd;
use crate::{Stackr, probe, runner};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

/// Options for [`Stackr::execute`].
#[derive(Debug, Clone, Default)]
pub struct ExecOpts {
    /// Inherit stdin (interactive terminal).
    pub interactive: bool,
    /// Used in the log file name, e.g. `install`.
    pub label: String,
}

struct Log {
    file: Option<std::fs::File>,
}

impl Log {
    fn line(&mut self, s: &str) {
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "{s}");
        }
    }
}

impl Stackr {
    fn open_log(&self, label: &str) -> (Log, Option<PathBuf>) {
        let dir = self.layout.logs();
        if std::fs::create_dir_all(&dir).is_err() {
            return (Log { file: None }, None);
        }
        let ts = chrono::Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
        let label: String = label
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let path = dir.join(format!("{ts}-{label}.log"));
        match std::fs::File::create(&path) {
            Ok(f) => (Log { file: Some(f) }, Some(path)),
            Err(_) => (Log { file: None }, None),
        }
    }

    /// Execute a plan. The caller must hold the lock (`Stackr::lock`).
    pub fn execute(
        &mut self,
        plan: &Plan,
        _lock: &LockGuard,
        sink: &mut dyn EventSink,
        opts: &ExecOpts,
    ) -> Result<RunReport> {
        let mut report = RunReport::default();
        let (mut log, log_path) = self.open_log(if opts.label.is_empty() {
            "run"
        } else {
            &opts.label
        });
        report.log_file = log_path.clone();
        log.line(&format!(
            "stackr {} — {}",
            crate::coresync::STACKR_VERSION,
            opts.label
        ));

        // 1. enabled lines first
        if !plan.enable.is_empty() {
            self.set_enabled(&plan.enable, true)?;
            log.line(&format!("enabled: {}", plan.enable.join(", ")));
            report.enabled = plan.enable.clone();
        }
        if !plan.disable.is_empty() {
            self.set_enabled(&plan.disable, false)?;
            log.line(&format!("disabled: {}", plan.disable.join(", ")));
            report.disabled = plan.disable.clone();
        }

        let mut statuses: Vec<StepStatus> = Vec::with_capacity(plan.steps.len());
        // Ticket: `sudo -k` on drop (any exit path). Shim: non-interactive steps get a
        // `sudo` that runs the system sudo with -n, so nested sudo can't prompt.
        let mut sudo = SudoRun {
            ticket: None,
            shim: if opts.interactive {
                None
            } else {
                crate::sudo::resolve().ok().and_then(|p| {
                    crate::sudo::NonInteractiveShim::create(&self.layout.cache(), &p).ok()
                })
            },
        };
        for (i, step) in plan.steps.iter().enumerate() {
            let started = Instant::now();
            if let Some(&j) = step
                .after
                .iter()
                .find(|&&j| statuses.get(j) != Some(&StepStatus::Ok))
            {
                let msg = format!(
                    "skipped: {} {} did not succeed",
                    plan.steps[j].app, plan.steps[j].action
                );
                log.line(&format!("[{}] {msg}", step.app));
                statuses.push(StepStatus::Skipped);
                self.finish(
                    sink,
                    &mut report,
                    i,
                    step,
                    StepStatus::Skipped,
                    Some(msg),
                    started,
                );
                continue;
            }
            sink.event(&Event::StepStarted {
                index: i,
                app: step.app.clone(),
                action: step.action,
                command: step.command.display(),
            });
            let def = self.app(&step.app).ok().map(|a| a.def.clone());

            // pre_install runs only on Install, before the main command.
            let (mut ok, mut msg, mut files) = (true, None, Vec::new());
            if step.action == Action::Install
                && let Some(pre) = def.as_ref().and_then(|d| d.pre_install.clone())
            {
                log.line(&format!(
                    "[{}] ==> pre_install : {}",
                    step.app,
                    pre.trim_end()
                ));
                let pre_step = crate::plan::Step {
                    command: Cmd::shell(pre),
                    ..step.clone()
                };
                let (pok, pmsg, _) = self.run_step(&pre_step, sink, &mut log, opts, &mut sudo);
                ok = pok;
                msg = pmsg.map(|m| format!("pre_install: {m}"));
            }

            if ok {
                log.line(&format!(
                    "[{}] ==> {} : {}",
                    step.app,
                    step.action,
                    step.command.display()
                ));
                let (rok, rmsg, rfiles) = self.run_step(step, sink, &mut log, opts, &mut sudo);
                ok = rok;
                msg = rmsg;
                files = rfiles;
            }

            // setup: after successful install/update command, before env.sh / PATH.
            if ok
                && matches!(step.action, Action::Install | Action::Update)
                && let Some(setup) = def.as_ref().and_then(|d| d.setup.clone())
            {
                log.line(&format!("[{}] ==> setup : {}", step.app, setup.trim_end()));
                let setup_step = crate::plan::Step {
                    command: Cmd::shell(setup),
                    ..step.clone()
                };
                let (sok, smsg, _) = self.run_step(&setup_step, sink, &mut log, opts, &mut sudo);
                ok = sok;
                msg = smsg.map(|m| format!("setup: {m}"));
            }

            // env.sh before the PATH refresh, so the refresh sees this app's lines.
            if ok {
                let change = match step.action {
                    Action::Install | Action::Update => Some((step.app.as_str(), true)),
                    Action::Uninstall => Some((step.app.as_str(), false)),
                    _ => None,
                };
                if let Some(c) = change
                    && let Err(e) = self.sync_env(Some(c))
                {
                    log.line(&format!(
                        "[{}] warning: could not update env.sh: {e}",
                        step.app
                    ));
                }
            }
            if ok
                && step.action == Action::Install
                && let Some(post) = def.as_ref().and_then(|d| d.post_install.clone())
            {
                if let Err(w) = self.refresh_path() {
                    log.line(&format!("[{}] warning: {w}", step.app));
                }
                log.line(&format!(
                    "[{}] ==> post_install : {}",
                    step.app,
                    post.trim_end()
                ));
                let post_step = crate::plan::Step {
                    command: Cmd::shell(post),
                    ..step.clone()
                };
                let (pok, pmsg, _) = self.run_step(&post_step, sink, &mut log, opts, &mut sudo);
                ok = pok;
                msg = pmsg.map(|m| format!("post_install: {m}"));
            }

            // refresh PATH after every step (§6.3)
            match self.refresh_path() {
                Ok(changed) => {
                    sink.event(&Event::PathRefreshed {
                        changed,
                        warning: None,
                    });
                    if changed {
                        log.line(&format!("[{}] PATH refreshed (changed)", step.app));
                    }
                }
                Err(w) => {
                    log.line(&format!("[{}] warning: {w}", step.app));
                    sink.event(&Event::PathRefreshed {
                        changed: false,
                        warning: Some(w),
                    });
                }
            }

            let mut status = if ok {
                StepStatus::Ok
            } else {
                StepStatus::Failed
            };
            if let Ok(app) = self.app(&step.app).cloned()
                && let Ok(resolved) = self.resolve_app_def(&step.app, &app.def)
            {
                let ctx = self.probe_ctx();
                match step.action {
                    Action::Install | Action::Update if ok => {
                        if probe::is_installed(&app, &resolved, &ctx) {
                            if step.action == Action::Install {
                                self.state.record_install(&step.app, files);
                            } else if !files.is_empty()
                                && let Some(r) = self.state.apps.get_mut(&step.app)
                            {
                                r.files = files;
                            }
                        } else {
                            status = StepStatus::Failed;
                            msg = Some(match probe::first_missing(&app, self.path()) {
                                Some(cmd) => format!(
                                    "{} command succeeded, but '{cmd}' is not on PATH in a new shell — the installer didn't add it to your shell config.",
                                    step.action
                                ),
                                None => format!(
                                    "{} command succeeded, but the version command failed afterwards",
                                    step.action
                                ),
                            });
                        }
                    }
                    Action::Uninstall if ok => {
                        let release_only = step.reason.contains("release claim only")
                            || self.state.apps.get(&step.app).is_some_and(|record| {
                                matches!(
                                    record.how,
                                    crate::state::InstallHow::Adopted
                                        | crate::state::InstallHow::LegacyUnknown
                                )
                            });
                        let rec = self.state.forget(&step.app);
                        if !release_only
                            && !app.def.path_commands().is_empty()
                            && probe::is_installed(&app, &resolved, &ctx)
                        {
                            if let Some(rec) = rec {
                                self.state.apps.insert(step.app.clone(), rec);
                            }
                            status = StepStatus::Failed;
                            let still = app
                                .def
                                .path_commands()
                                .into_iter()
                                .find(|c| probe::which_in(c, self.path()).is_some());
                            msg = Some(format!(
                                "uninstall command succeeded, but '{}' is still on PATH",
                                still.unwrap_or_default()
                            ));
                        }
                    }
                    _ => {}
                }
            }
            self.state.save(&self.layout.state())?;
            if let Some(m) = &msg {
                log.line(&format!("[{}] {m}", step.app));
            }
            log.line(&format!("[{}] <== {:?}", step.app, status));
            statuses.push(status);
            self.finish(sink, &mut report, i, step, status, msg, started);
        }
        if sudo.ticket.take().is_some() {
            // Dropping the ticket ran `sudo -k`.
            log.line("sudo -k (dropped the sudo ticket stackr created)");
        }
        drop(sudo);
        report.path_changed = self.path_changed();
        let (ok, failed, skipped) = (
            report.count(StepStatus::Ok),
            report.count(StepStatus::Failed),
            report.count(StepStatus::Skipped),
        );
        log.line(&format!(
            "done: {ok} ok, {failed} failed, {skipped} skipped"
        ));
        sink.event(&Event::PlanFinished {
            ok,
            failed,
            skipped,
        });
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        sink: &mut dyn EventSink,
        report: &mut RunReport,
        index: usize,
        step: &crate::plan::Step,
        status: StepStatus,
        message: Option<String>,
        started: Instant,
    ) {
        let duration = started.elapsed();
        sink.event(&Event::StepFinished {
            index,
            app: step.app.clone(),
            action: step.action,
            status,
            message: message.clone(),
            duration,
        });
        report.results.push(StepResult {
            app: step.app.clone(),
            action: step.action,
            status,
            message,
            duration_ms: duration.as_millis() as u64,
        });
    }

    /// Run one step's command. Returns (ok, message, placed files).
    fn run_step(
        &mut self,
        step: &crate::plan::Step,
        sink: &mut dyn EventSink,
        log: &mut Log,
        opts: &ExecOpts,
        sudo: &mut SudoRun,
    ) -> (bool, Option<String>, Vec<PathBuf>) {
        let Ok(app) = self.app(&step.app).cloned() else {
            return (false, Some("app disappeared".into()), vec![]);
        };
        let path = match &sudo.shim {
            Some(s) => format!("{}:{}", s.dir().display(), self.path()),
            None => self.path().to_string(),
        };
        let mut vars = runner::app_env(
            &self.layout.root,
            &app.id,
            &app.dir,
            app.def.pin.as_deref(),
            step.target_version.as_deref(),
        );
        // So recipes can call `stackr download` without relying on PATH.
        if let Ok(exe) = std::env::current_exe() {
            vars.push(("STACKR_BIN".into(), exe.display().to_string()));
        }
        if let Some(adapter) = step.command.cache_adapter() {
            match crate::download::install_cache_env(adapter) {
                Ok(cache_vars) => vars.extend(cache_vars),
                Err(error) => {
                    return (
                        false,
                        Some(format!("could not prepare install cache: {error}")),
                        vec![],
                    );
                }
            }
        }
        let env = runner::Env { path, vars };
        let id = app.id.clone();
        if app.def.sudo && !is_root() {
            if !opts.interactive {
                if let Err(msg) = sudo_preflight(&env) {
                    return (false, Some(msg), vec![]);
                }
            } else if sudo.ticket.is_none() {
                // One prompt up front; the ticket then covers every later step in this run.
                let bin = match crate::sudo::resolve() {
                    Ok(p) => p,
                    Err(e) => return (false, Some(e), vec![]),
                };
                match std::process::Command::new(&bin).arg("-v").status() {
                    Ok(st) if st.success() => {
                        sudo.ticket = Some(crate::sudo::Ticket::created(bin));
                    }
                    Ok(_) => return (false, Some("sudo authentication failed".into()), vec![]),
                    Err(e) => return (false, Some(format!("could not run sudo: {e}")), vec![]),
                }
            }
        }
        match &step.command {
            Cmd::Shell { script, .. } => {
                let mut on_line = |s: Stream, l: &str| {
                    log.line(&format!("[{id}] {l}"));
                    sink.event(&Event::Output {
                        app: id.clone(),
                        line: l.to_string(),
                        stream: s,
                    });
                };
                let timeout = self.step_timeout(&app);
                match runner::run_streaming(
                    &self.settings.shell,
                    script,
                    &app.dir,
                    &env,
                    opts.interactive,
                    timeout,
                    &mut on_line,
                ) {
                    Ok(runner::Outcome::Exited(0)) => (true, None, vec![]),
                    Ok(runner::Outcome::Exited(c)) => (
                        false,
                        Some(format!("{} command exited with {c}", step.action)),
                        vec![],
                    ),
                    Ok(runner::Outcome::Signaled) => (
                        false,
                        Some(format!("{} command was killed", step.action)),
                        vec![],
                    ),
                    Ok(runner::Outcome::TimedOut) => (
                        false,
                        Some(format!(
                            "{} command timed out after {} and was killed (raise `timeout:` in the app file or `step_timeout` in stackr.yml)",
                            step.action,
                            crate::settings::fmt_duration(timeout.unwrap_or_default())
                        )),
                        vec![],
                    ),
                    Ok(runner::Outcome::Stopped) => (
                        false,
                        Some(format!(
                            "{} command stopped waiting for terminal input (a prompt such as a sudo password) in a non-interactive run; it was killed. Run it from a terminal without --yes, or pre-authorize (e.g. `sudo -v`)",
                            step.action
                        )),
                        vec![],
                    ),
                    Err(e) => (
                        false,
                        Some(format!("could not run '{}': {e}", self.settings.shell)),
                        vec![],
                    ),
                }
            }
            builtin => {
                let mut out = |l: &str| {
                    log.line(&format!("[{id}] {l}"));
                    sink.event(&Event::Output {
                        app: id.clone(),
                        line: l.to_string(),
                        stream: Stream::Stdout,
                    });
                };
                match self.run_builtin(&id, builtin, &mut out) {
                    Ok(files) => (true, None, files),
                    Err(e) => (false, Some(e.to_string()), vec![]),
                }
            }
        }
    }

    /// Timeout for one recipe step: the app's `timeout:`, else `step_timeout`.
    /// `0` disables it.
    pub fn step_timeout(&self, app: &crate::app::App) -> Option<std::time::Duration> {
        let t = app
            .def
            .timeout
            .as_deref()
            .and_then(|t| crate::settings::parse_duration(t).ok())
            .unwrap_or(self.settings.step_timeout);
        (!t.is_zero()).then_some(t)
    }

    /// Rewrite `env.sh` (§6.3) from the `env` lines of the apps stackr installed, in
    /// dependency order. `change` adds (`true`) or drops (`false`) one app first.
    pub fn sync_env(&self, change: Option<(&str, bool)>) -> Result<bool> {
        let Some(home) = crate::dirs::home_dir() else {
            return Ok(false);
        };
        let mut ids: std::collections::BTreeSet<String> = self
            .state
            .apps
            .iter()
            .filter(|(_, r)| r.installed_by_stackr)
            .map(|(id, _)| id.clone())
            .collect();
        match change {
            Some((id, true)) => {
                ids.insert(id.to_string());
            }
            Some((id, false)) => {
                ids.remove(id);
            }
            None => {}
        }
        ids.retain(|id| self.registry.apps.contains_key(id));
        let order = crate::graph::topo_order(&self.registry.graph(), &ids)
            .unwrap_or_else(|_| ids.iter().cloned().collect());
        let apps: Vec<(String, Vec<String>)> = order
            .into_iter()
            .filter_map(|id| {
                let app = self.registry.apps.get(&id)?;
                let resolved = self.resolve_app_def(&id, &app.def).ok()?;
                Some((id, resolved.env))
            })
            .collect();
        crate::shellenv::write(&self.layout.root, &home, &crate::shellenv::render(&apps))
    }

    /// Take the exclusive lock on `.lock`.
    pub fn lock(&self) -> Result<LockGuard> {
        std::fs::create_dir_all(&self.layout.root).at(&self.layout.root)?;
        crate::lock::acquire(&self.layout.lock())
    }

    /// Take the lock, then make sure nothing changed since this `Stackr` was loaded.
    pub fn lock_checked(&self) -> Result<LockGuard> {
        let g = self.lock()?;
        self.ensure_unchanged()?;
        Ok(g)
    }
}

impl Stackr {
    /// Run a built-in command (github-release). Returns files placed.
    fn run_builtin(
        &mut self,
        id: &str,
        cmd: &Cmd,
        out: &mut dyn FnMut(&str),
    ) -> Result<Vec<PathBuf>> {
        let home = crate::dirs::home_dir()
            .ok_or_else(|| crate::Error::Other("cannot determine the home directory".into()))?;
        match cmd {
            Cmd::Shell { .. } => Ok(vec![]),
            Cmd::GithubInstall {
                repo,
                asset,
                bins,
                version,
            } => {
                let work = self.layout.cache().join("downloads");
                let client = self.client();
                crate::github::install(
                    client.as_ref(),
                    &crate::github::InstallSpec {
                        repo,
                        asset,
                        bins,
                        version: version.as_deref(),
                        platform: self.platform,
                        home: &home,
                        work_dir: &work,
                        path: self.path(),
                        require_checksum: self.settings.require_checksum.unwrap_or_else(|| {
                            crate::stacks::StacksFile::load(&self.layout)
                                .owners()
                                .contains_key(id)
                        }),
                        cache_dir: None,
                    },
                    out,
                )
            }
            Cmd::GithubUninstall { bins } => {
                let recorded = self
                    .state
                    .apps
                    .get(id)
                    .map(|r| r.files.clone())
                    .unwrap_or_default();
                crate::github::uninstall(bins, &recorded, &home, out)?;
                Ok(vec![])
            }
            Cmd::AppImageInstall {
                url,
                bins,
                force,
                checksum,
            } => {
                let resolved = url.for_platform(&self.platform).ok_or_else(|| {
                    crate::Error::Other(format!(
                        "no AppImage url configured for platform {}",
                        self.platform
                    ))
                })?;
                let app_dir = self
                    .registry
                    .apps
                    .get(id)
                    .map(|a| a.dir.clone())
                    .ok_or_else(|| crate::Error::Other(format!("unknown app {id}")))?;
                let require = self.settings.require_checksum.unwrap_or(false);
                crate::urlbin::install_appimage(
                    &app_dir,
                    &resolved,
                    bins,
                    &home,
                    *force,
                    crate::urlbin::VerifyOpts {
                        checksum: checksum.as_deref(),
                        require,
                    },
                    out,
                )
            }
            Cmd::AppImageUninstall { bins } => {
                let recorded = self
                    .state
                    .apps
                    .get(id)
                    .map(|r| r.files.clone())
                    .unwrap_or_default();
                crate::urlbin::uninstall(bins, &recorded, &home, None, out)?;
                Ok(vec![])
            }
            Cmd::DebInstall {
                url,
                bins,
                force,
                checksum,
            } => {
                let resolved = url.for_platform(&self.platform).ok_or_else(|| {
                    crate::Error::Other(format!(
                        "no .deb url configured for platform {}",
                        self.platform
                    ))
                })?;
                let app_dir = self
                    .registry
                    .apps
                    .get(id)
                    .map(|a| a.dir.clone())
                    .ok_or_else(|| crate::Error::Other(format!("unknown app {id}")))?;
                let require = self.settings.require_checksum.unwrap_or(false);
                crate::urlbin::install_deb(
                    &app_dir,
                    &resolved,
                    bins,
                    &home,
                    *force,
                    crate::urlbin::VerifyOpts {
                        checksum: checksum.as_deref(),
                        require,
                    },
                    out,
                )
            }
            Cmd::DebUninstall { bins } => {
                let recorded = self
                    .state
                    .apps
                    .get(id)
                    .map(|r| r.files.clone())
                    .unwrap_or_default();
                let root = self.registry.apps.get(id).map(|a| a.dir.join("root"));
                crate::urlbin::uninstall(bins, &recorded, &home, root.as_deref(), out)?;
                Ok(vec![])
            }
        }
    }
}

/// Sudo state for one `execute` run.
struct SudoRun {
    ticket: Option<crate::sudo::Ticket>,
    shim: Option<crate::sudo::NonInteractiveShim>,
}

/// Whether the process runs as root.
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: geteuid has no preconditions and cannot fail.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    false
}

/// Non-interactive runs must not hang at a sudo password prompt: require
/// cached credentials (`sudo -n true`).
fn sudo_preflight(env: &runner::Env) -> std::result::Result<(), String> {
    let hint = "this app's commands need sudo, and this run is non-interactive. Run `sudo -v` first to cache your credentials, or run stackr in a terminal without --yes";
    let sudo = crate::sudo::resolve().map_err(|e| format!("{e}: {hint}"))?;
    match runner::capture(
        &sudo.to_string_lossy(),
        &["-n", "true"],
        None,
        env,
        Some(std::time::Duration::from_secs(10)),
    ) {
        Ok(c) if c.success() => Ok(()),
        _ => Err(format!("sudo needs a password: {hint}")),
    }
}
