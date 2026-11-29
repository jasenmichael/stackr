//! Command implementations.

use crate::cli::{AppCmd, Cli, Command, CoreCmd, SkillsCmd};
use crate::render;
use crate::ui::{Ui, UsageError};
use anyhow::{Context, Result, bail};
use stackr_core::coresync::{CoreStatus, CoreSyncChoices};
use stackr_core::dirs::{DirInputs, resolve_stackr_dir};
use stackr_core::{Stackr, source};

pub fn run(cli: Cli, ui: Ui) -> Result<i32> {
    let g = cli.global.clone();
    // Commands that don't need a stackr dir.
    match &cli.command {
        Command::Schema => {
            println!(
                "{}",
                serde_json::to_string_pretty(&stackr_core::app::json_schema())?
            );
            return Ok(0);
        }
        Command::Skills {
            cmd: SkillsCmd::Install,
        } => return skills_install(&ui, g.dir.as_deref()),
        _ => {}
    }
    warn_if_root(&ui);
    let dir = resolve_stackr_dir(&DirInputs::from_env(g.dir.clone()));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut sx = Stackr::open(&dir)?;
    startup_sync(&mut sx, &ui, &cli.command)?;

    match cli.command {
        Command::List {
            enabled,
            disabled,
            installed,
        } => list(&sx, &ui, enabled, disabled, installed),
        Command::Info { id } => info(&sx, &ui, &id),
        Command::App { cmd } => app_cmd(&mut sx, &ui, cmd),
        Command::Core {
            cmd:
                CoreCmd::Sync {
                    replace_all,
                    keep_all,
                },
        } => core_sync(&mut sx, &ui, replace_all, keep_all),
        _ => bail!("not implemented yet"),
    }
}

fn warn_if_root(ui: &Ui) {
    #[cfg(unix)]
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc_geteuid() } == 0 {
        ui.warn("running as root: stackr is a user-level tool and app commands will run as root");
    }
}

#[cfg(unix)]
unsafe extern "C" {
    #[link_name = "geteuid"]
    fn libc_geteuid() -> u32;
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

fn info(sx: &Stackr, ui: &Ui, id: &str) -> Result<i32> {
    let mut sx = sx.clone();
    let _ = sx.refresh_path();
    let st = sx.status_of(id)?;
    let app = sx.app(id)?;
    let r = source::resolve(&app.def);
    if ui.json {
        let v = serde_json::json!({
            "id": id,
            "file": app.file,
            "frontmatter": app.def,
            "resolved": r,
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
        ("source", d.source.kind().to_string()),
        ("enabled", crate::ui::yes_no(d.enabled).into()),
        ("installed", crate::ui::yes_no(st.installed).into()),
    ];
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
        ("exposes", &d.exposes),
        ("platforms", &d.platforms),
        ("docs", &d.docs),
        ("tags", &d.tags),
    ] {
        if !v.is_empty() {
            kv.push((k, v.join(", ")));
        }
    }
    if d.sudo {
        kv.push(("sudo", "yes (commands call sudo)".into()));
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
    show("install", r.install.as_ref().map(|c| c.display()));
    show("update", r.update.as_ref().map(|c| c.display()));
    show("uninstall", r.uninstall.as_ref().map(|c| c.display()));
    show("purge", r.purge.as_ref().map(|c| c.display()));
    show("version", r.version.as_ref().map(|c| c.display()));
    show("check", r.check.as_ref().map(|c| c.key()));
    if !app.body.trim().is_empty() {
        println!();
        println!("{}", render::markdown(ui, &app.body));
    }
    Ok(0)
}

fn app_cmd(sx: &mut Stackr, ui: &Ui, cmd: AppCmd) -> Result<i32> {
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
            sx.set_pin(&id, if clear { None } else { version.clone() })?;
            ui.info(&match version {
                Some(v) if !clear => format!("{id}: pinned to {v}"),
                _ => format!("{id}: pin cleared"),
            });
            Ok(0)
        }
        AppCmd::Diff { .. } | AppCmd::Reset { .. } => bail!("not implemented yet"),
    }
}

fn core_sync(sx: &mut Stackr, ui: &Ui, replace_all: bool, keep_all: bool) -> Result<i32> {
    let report = sx.core_sync_preview();
    let changed: Vec<String> = report.changed().iter().map(|e| e.id.clone()).collect();
    let replace: std::collections::BTreeSet<String> = if replace_all {
        changed.iter().cloned().collect()
    } else if keep_all || !ui.interactive || changed.is_empty() {
        Default::default()
    } else {
        let opts: Vec<String> = report
            .changed()
            .iter()
            .map(|e| {
                let en = match e.enabled {
                    Some(true) => "enabled",
                    _ => "disabled",
                };
                let rc = matches!(
                    e.status,
                    CoreStatus::Changed {
                        recipe_changed: true
                    }
                );
                format!(
                    "{} ({en}{})",
                    e.id,
                    if rc { ", install recipe changed" } else { "" }
                )
            })
            .collect();
        ui.info("Core apps changed upstream. Selected apps are replaced (a .bak is written; enabled/pin kept). View changes with `stackr app diff <id>`.");
        ui.multi_select("Replace which core apps?", &opts, &[])?
            .into_iter()
            .map(|i| changed[i].clone())
            .collect()
    };
    let out = sx.apply_core_sync(&CoreSyncChoices { replace })?;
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
    if out.added.is_empty() && out.replaced.is_empty() && out.kept.is_empty() {
        ui.info("core apps are up to date");
    }
    Ok(0)
}

fn skills_install(_ui: &Ui, _dir: Option<&str>) -> Result<i32> {
    bail!("not implemented yet")
}
