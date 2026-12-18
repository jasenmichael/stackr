//! `stackr doctor` (§7.2): read-only diagnosis plus fix plans.

use crate::error::Result;
use crate::plan::Plan;
use crate::planner::{InstallOpts, UninstallOpts};
use crate::{Stackr, coresync, probe, provenance};
use serde::Serialize;
use std::path::PathBuf;

/// What's wrong.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum IssueKind {
    /// Enabled, not installed.
    EnabledNotInstalled,
    /// Disabled, installed, installed by stackr.
    DisabledInstalledByStackr,
    /// Disabled, installed, not by stackr.
    DisabledInstalledExternal,
    /// Enabled, installed on PATH, but not recorded in state.json.
    EnabledInstalledExternal,
    /// state.json says stackr installed it, but `exposes` aren't found.
    RecordedButMissing { enabled: bool },
    /// state.json claims ownership, but live provenance cannot confirm it.
    RecordedProvenanceMismatch { provenance: provenance::Provenance },
    /// Enabled app whose dependency is disabled.
    DisabledDependency { dependency: String },
    /// Invalid app definition.
    InvalidApp { errors: Vec<String> },
    /// Enabled app not available on this platform.
    PlatformMismatch {
        platform: String,
        platforms: Vec<String>,
    },
    /// `.core-version` differs from the running binary.
    CoreVersionBehind {
        synced: Option<String>,
        running: String,
    },
    /// PATH expose resolves first to a foreign hit; a later hit is stackr-managed.
    CommandShadowed {
        command: String,
        winner: PathBuf,
        shadowed: PathBuf,
    },
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    /// App id (None for global issues).
    pub app: Option<String>,
    #[serde(flatten)]
    pub kind: IssueKind,
    pub message: String,
    /// Fix choices; the first one is the default for `--fix --yes`.
    pub choices: Vec<FixChoice>,
}

/// How to resolve an issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixChoice {
    Install,
    Reinstall,
    Uninstall,
    UninstallAnyway,
    Enable,
    EnableDependency,
    /// Claim ownership without reinstall (`stackr adopt`).
    Adopt,
    /// Drop stackr's ownership claim without touching the binary.
    Release,
    ForgetRecord,
    CoreSync,
    Leave,
}

impl FixChoice {
    pub fn label(self) -> &'static str {
        match self {
            FixChoice::Install => "install",
            FixChoice::Reinstall => "reinstall",
            FixChoice::Uninstall => "uninstall (no purge)",
            FixChoice::UninstallAnyway => "run uninstall anyway",
            FixChoice::Enable => "enable it",
            FixChoice::EnableDependency => "enable the dependency",
            FixChoice::Adopt => "adopt (claim without reinstall)",
            FixChoice::Release => "release claim (keep binary)",
            FixChoice::ForgetRecord => "forget stackr's install record",
            FixChoice::CoreSync => "run core sync",
            FixChoice::Leave => "leave it",
        }
    }
}

/// A concrete fix.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "fix", rename_all = "kebab-case")]
pub enum Fix {
    Plan { plan: Plan },
    CoreSync,
    ForgetRecord { app: String },
    ReleaseClaim { app: String },
    Adopt { app: String },
    Nothing,
}

impl Stackr {
    /// Diagnose. Refreshes PATH once first so results match a new terminal.
    /// Returns the issues and an optional PATH-refresh warning.
    pub fn doctor(&mut self) -> (Vec<Issue>, Option<String>) {
        let warn = self.refresh_path().err();
        (self.doctor_issues(), warn)
    }

    /// Diagnose with the current PATH.
    pub fn doctor_issues(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        for (id, b) in &self.registry.broken {
            out.push(Issue {
                app: Some(id.clone()),
                kind: IssueKind::InvalidApp {
                    errors: b.errors.clone(),
                },
                message: format!("{id}: invalid app definition: {}", b.errors.join("; ")),
                choices: vec![],
            });
        }
        let ids: Vec<String> = self.registry.apps.keys().cloned().collect();
        let ctx = self.probe_ctx();
        let per_app = crate::parallel_map(&ids, self.settings.jobs, |id| {
            let mut v = Vec::new();
            let Some(app) = self.registry.apps.get(id) else {
                return v;
            };
            let errors = self.validation_errors(id);
            if !errors.is_empty() {
                v.push(Issue {
                    app: Some(id.clone()),
                    message: format!("{id}: invalid app definition: {}", errors.join("; ")),
                    kind: IssueKind::InvalidApp { errors },
                    choices: vec![],
                });
                return v;
            }
            let enabled = app.def.enabled;
            if enabled && !self.platform.allowed_by(&app.def.platforms) {
                v.push(Issue {
                    app: Some(id.clone()),
                    kind: IssueKind::PlatformMismatch {
                        platform: self.platform.to_string(),
                        platforms: app.def.platforms.clone(),
                    },
                    message: format!(
                        "{id}: enabled, but not available on {} (platforms: {})",
                        self.platform,
                        app.def.platforms.join(", ")
                    ),
                    choices: vec![],
                });
                return v;
            }
            let Ok(selected_source) = self.selected_source_for(id, &app.def) else {
                return v;
            };
            let Ok(resolved) = self.resolve_app_def(id, &app.def) else {
                return v;
            };
            let installed = probe::is_installed(app, &resolved, &ctx);
            let recorded = self.state.has_ownership_claim(id);
            let live_provenance =
                installed.then(|| provenance::classify_for(app, selected_source, &ctx.path));
            let path_commands = app.def.path_commands();
            let home = std::env::var_os("HOME").map(PathBuf::from);
            // A later managed PATH hit still proves stackr's copy exists; doctor reports
            // CommandShadowed for that case instead of releasing a valid claim.
            let managed_copy_exists = home.as_deref().is_some_and(|home| {
                !path_commands.is_empty()
                    && path_commands.iter().all(|command| {
                        probe::which_all(command, &ctx.path)
                            .iter()
                            .any(|path| provenance::path_is_managed(selected_source, home, path))
                    })
            });
            let source_has_provenance = home.as_deref().is_some_and(|home| {
                !provenance::managed_prefixes(selected_source, home).is_empty()
            });
            let provenance_mismatch = if recorded && source_has_provenance && !managed_copy_exists {
                live_provenance
                    .as_ref()
                    .filter(|p| p.kind != provenance::Kind::Compatible)
                    .cloned()
            } else {
                None
            };
            if let Some(provenance) = provenance_mismatch {
                v.push(Issue {
                    app: Some(id.clone()),
                    message: format!(
                        "{id}: state claims stackr ownership, but provenance is {} ({}) — release claim?",
                        provenance.kind_label(),
                        provenance.reason
                    ),
                    kind: IssueKind::RecordedProvenanceMismatch { provenance },
                    choices: vec![FixChoice::Release, FixChoice::Leave],
                });
            } else {
                match (enabled, installed, recorded) {
                    (true, false, true) | (false, false, true) => v.push(Issue {
                        app: Some(id.clone()),
                        kind: IssueKind::RecordedButMissing { enabled },
                        message: match probe::first_missing(app, &ctx.path) {
                            Some(c) => {
                                format!(
                                    "{id}: installed by stackr, but '{c}' is missing — reinstall?"
                                )
                            }
                            None => format!("{id}: installed by stackr, but missing — reinstall?"),
                        },
                        choices: if enabled {
                            vec![FixChoice::Reinstall, FixChoice::Leave]
                        } else {
                            vec![FixChoice::ForgetRecord, FixChoice::Leave]
                        },
                    }),
                    (true, false, false) => v.push(Issue {
                        app: Some(id.clone()),
                        kind: IssueKind::EnabledNotInstalled,
                        message: format!("{id}: enabled, not installed"),
                        choices: vec![FixChoice::Install, FixChoice::Leave],
                    }),
                    (false, true, true) => v.push(Issue {
                        app: Some(id.clone()),
                        kind: IssueKind::DisabledInstalledByStackr,
                        message: format!("{id}: disabled, but still installed (by stackr)"),
                        choices: vec![FixChoice::Uninstall, FixChoice::Enable, FixChoice::Leave],
                    }),
                    (false, true, false) => v.push(Issue {
                        app: Some(id.clone()),
                        kind: IssueKind::DisabledInstalledExternal,
                        message: format!("{id}: disabled, installed outside stackr"),
                        choices: if live_provenance
                            .as_ref()
                            .is_some_and(|p| p.kind == provenance::Kind::Compatible)
                        {
                            vec![
                                FixChoice::Adopt,
                                FixChoice::Reinstall,
                                FixChoice::UninstallAnyway,
                                FixChoice::Leave,
                            ]
                        } else {
                            vec![
                                FixChoice::Leave,
                                FixChoice::Reinstall,
                                FixChoice::UninstallAnyway,
                            ]
                        },
                    }),
                    (true, true, false) => v.push(Issue {
                        app: Some(id.clone()),
                        kind: IssueKind::EnabledInstalledExternal,
                        message: format!(
                            "{id}: enabled and on PATH, but not recorded as installed by stackr"
                        ),
                        choices: if live_provenance
                            .as_ref()
                            .is_some_and(|p| p.kind == provenance::Kind::Compatible)
                        {
                            vec![FixChoice::Adopt, FixChoice::Reinstall, FixChoice::Leave]
                        } else {
                            vec![FixChoice::Leave, FixChoice::Reinstall]
                        },
                    }),
                    _ => {}
                }
            }
            if enabled {
                for dep in &self.registry.depends_of(app) {
                    if self.registry.apps.get(dep).is_some_and(|d| !d.def.enabled) {
                        v.push(Issue {
                            app: Some(id.clone()),
                            kind: IssueKind::DisabledDependency {
                                dependency: dep.clone(),
                            },
                            message: format!(
                                "{id}: enabled, but its dependency '{dep}' is disabled"
                            ),
                            choices: vec![FixChoice::EnableDependency, FixChoice::Leave],
                        });
                    }
                }
            }
            if enabled
                && installed
                && let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
            {
                for cmd in app.def.path_commands() {
                    let hits = probe::which_all(cmd, &ctx.path);
                    if hits.len() < 2 {
                        continue;
                    }
                    let winner = &hits[0];
                    if provenance::path_is_managed(selected_source, &home, winner) {
                        continue;
                    }
                    let Some(shadowed) = hits
                        .iter()
                        .skip(1)
                        .find(|p| provenance::path_is_managed(selected_source, &home, p))
                    else {
                        continue;
                    };
                    v.push(Issue {
                        app: Some(id.clone()),
                        kind: IssueKind::CommandShadowed {
                            command: cmd.to_string(),
                            winner: winner.clone(),
                            shadowed: shadowed.clone(),
                        },
                        message: format!(
                            "{id}: '{cmd}' on PATH is {} (shadows stackr's {})",
                            winner.display(),
                            shadowed.display()
                        ),
                        choices: vec![FixChoice::Leave],
                    });
                }
            }
            v
        });
        out.extend(per_app.into_iter().flatten());
        let cv = coresync::CoreVersionFile::load(&self.layout.core_version());
        if cv.version.as_deref() != Some(coresync::STACKR_VERSION) {
            out.push(Issue {
                app: None,
                kind: IssueKind::CoreVersionBehind {
                    synced: cv.version.clone(),
                    running: coresync::STACKR_VERSION.into(),
                },
                message: format!(
                    "core apps were synced by stackr {}, running {}",
                    cv.version.as_deref().unwrap_or("(never)"),
                    coresync::STACKR_VERSION
                ),
                choices: vec![FixChoice::CoreSync, FixChoice::Leave],
            });
        }
        out
    }

    /// The fix for an issue and a chosen action (`None` = the default choice).
    pub fn fix_plan(&self, issue: &Issue, choice: Option<FixChoice>) -> Result<Fix> {
        let Some(choice) = choice.or_else(|| issue.choices.first().copied()) else {
            return Ok(Fix::Nothing);
        };
        let id = issue.app.clone().unwrap_or_default();
        let one = std::slice::from_ref(&id);
        Ok(match choice {
            FixChoice::Leave => Fix::Nothing,
            FixChoice::Install => Fix::Plan {
                plan: self.plan_install(one, &InstallOpts::default())?,
            },
            FixChoice::Reinstall => {
                let mut plan = match &issue.kind {
                    IssueKind::EnabledInstalledExternal | IssueKind::DisabledInstalledExternal => {
                        self.plan_uninstall(
                            one,
                            &UninstallOpts {
                                force: true,
                                ..Default::default()
                            },
                        )?
                    }
                    _ => Plan::default(),
                };
                let install = self.plan_install(one, &InstallOpts { force: true })?;
                plan.steps.extend(install.steps);
                plan.notes.extend(install.notes);
                plan.sudo_apps.extend(install.sudo_apps);
                Fix::Plan { plan }
            }
            FixChoice::Uninstall => Fix::Plan {
                plan: self.plan_uninstall(one, &UninstallOpts::default())?,
            },
            FixChoice::UninstallAnyway => Fix::Plan {
                plan: self.plan_uninstall(
                    one,
                    &UninstallOpts {
                        force: true,
                        ..Default::default()
                    },
                )?,
            },
            FixChoice::Enable => Fix::Plan {
                plan: self.plan_enable(one)?,
            },
            FixChoice::EnableDependency => match &issue.kind {
                IssueKind::DisabledDependency { dependency } => Fix::Plan {
                    plan: self.plan_enable(std::slice::from_ref(dependency))?,
                },
                _ => Fix::Nothing,
            },
            FixChoice::Adopt => {
                // Claim runs outside a Step plan; doctor --fix applies via apply_adopt.
                Fix::Adopt { app: id }
            }
            FixChoice::Release => Fix::ReleaseClaim { app: id },
            FixChoice::ForgetRecord => Fix::ForgetRecord { app: id },
            FixChoice::CoreSync => Fix::CoreSync,
        })
    }

    /// Apply adopt claim for doctor `--fix`.
    pub fn apply_adopt(&mut self, id: &str) -> Result<()> {
        let results = self.adopt(&[id.to_string()], false, false)?;
        let r = results.into_iter().next().ok_or_else(|| {
            crate::error::Error::Other(format!("adopt produced no result for {id}"))
        })?;
        match r.action {
            crate::adopt::AdoptAction::Claimed { .. }
            | crate::adopt::AdoptAction::AlreadyManaged { .. } => Ok(()),
            crate::adopt::AdoptAction::RefusedForeign { provenance } => {
                Err(crate::error::Error::Other(format!(
                    "{id}: foreign install ({}); use adopt --reinstall",
                    provenance.reason
                )))
            }
            crate::adopt::AdoptAction::RefusedUnknown { provenance } => {
                Err(crate::error::Error::Other(format!(
                    "{id}: ownership cannot be proven ({}); use adopt --reinstall",
                    provenance.reason
                )))
            }
            crate::adopt::AdoptAction::NotInstalled => {
                Err(crate::error::Error::Other(format!("{id}: not installed")))
            }
            crate::adopt::AdoptAction::Reinstall { .. } => Err(crate::error::Error::Other(
                format!("{id}: unexpected reinstall plan from claim-only adopt"),
            )),
        }
    }

    /// Drop an app's install record from state.json.
    pub fn forget_record(&mut self, id: &str) -> Result<()> {
        self.release_claim(id)
    }

    /// Release stackr's ownership claim without touching the installed binary.
    pub fn release_claim(&mut self, id: &str) -> Result<()> {
        self.state.forget(id);
        self.state.save(&self.layout.state())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Fx;

    fn kinds(sx: &Stackr) -> Vec<(Option<String>, IssueKind)> {
        sx.doctor_issues()
            .into_iter()
            .map(|i| (i.app, i.kind))
            .collect()
    }

    #[test]
    fn command_shadowed_when_foreign_wins() {
        let _env = crate::testutil::ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let fx = Fx::new();
        let home = fx.tmp.path().join("home");
        let local = home.join(".local/bin");
        let foreign = fx.tmp.path().join("foreign");
        std::fs::create_dir_all(&local).unwrap();
        std::fs::create_dir_all(&foreign).unwrap();
        for dir in [&local, &foreign] {
            let p = dir.join("tool");
            std::fs::write(&p, "#!/bin/sh\necho 1.0.0\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        let d = fx.tmp.path().join("s/apps/tool");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("tool.md"),
            "---\nschema: 1\nlabel: tool\nenabled: true\ndescription: d\nexposes: [tool]\nsource: { type: github-release, repo: o/r, asset: \"*.tgz\", bin: tool }\nversion: tool\n---\n",
        )
        .unwrap();
        fx.record("tool");
        let path = format!("{}:{}:/usr/bin:/bin", foreign.display(), local.display());
        let hits = probe::which_all("tool", &path);
        assert!(
            hits.len() >= 2,
            "expected ≥2 PATH hits for tool, got {hits:?}"
        );
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(path);
        let old_home = std::env::var_os("HOME");
        unsafe { std::env::set_var("HOME", &home) };
        let issues = sx.doctor_issues();
        let shadowed = issues.iter().any(|i| {
            i.app.as_deref() == Some("tool")
                && matches!(&i.kind, IssueKind::CommandShadowed { command, .. } if command == "tool")
        });
        let mismatched = issues.iter().any(|i| {
            i.app.as_deref() == Some("tool")
                && matches!(&i.kind, IssueKind::RecordedProvenanceMismatch { .. })
        });
        if let Some(h) = old_home {
            unsafe { std::env::set_var("HOME", h) };
        } else {
            unsafe { std::env::remove_var("HOME") };
        }
        assert!(shadowed, "{issues:?}");
        assert!(
            !mismatched,
            "a shadowed managed copy still proves ownership: {issues:?}"
        );
    }

    #[test]
    fn every_issue_kind() {
        let fx = Fx::new();
        fx.app("enabled-missing", true, "");
        fx.app("disabled-stackr", false, "");
        fx.install("disabled-stackr");
        fx.record("disabled-stackr");
        fx.app("disabled-ext", false, "");
        fx.install("disabled-ext");
        fx.app("recorded", true, "");
        fx.record("recorded");
        fx.app("dep", false, "");
        fx.install("dep");
        fx.app("top", true, "depends: [dep]\n");
        fx.install("top");
        fx.app(
            "wrongplat",
            true,
            "platforms: [linux-aarch64, macos-x86_64]\n",
        );
        fx.app("broken", true, "version_regex: '('\n");
        std::fs::write(fx.tmp.path().join("s/.core-version"), "0.0.0\n").unwrap();
        let sx = fx.open();
        let k = kinds(&sx);
        let has = |id: &str, want: &IssueKind| {
            k.iter()
                .any(|(a, kk)| a.as_deref() == Some(id) && kk == want)
        };
        assert!(has("enabled-missing", &IssueKind::EnabledNotInstalled));
        assert!(has(
            "disabled-stackr",
            &IssueKind::DisabledInstalledByStackr
        ));
        assert!(has("disabled-ext", &IssueKind::DisabledInstalledExternal));
        assert!(has(
            "recorded",
            &IssueKind::RecordedButMissing { enabled: true }
        ));
        assert!(has(
            "top",
            &IssueKind::DisabledDependency {
                dependency: "dep".into()
            }
        ));
        if !(sx.platform.os == "linux" && sx.platform.arch == "aarch64")
            && !(sx.platform.os == "macos" && sx.platform.arch == "x86_64")
        {
            assert!(k.iter().any(|(a, kk)| a.as_deref() == Some("wrongplat")
                && matches!(kk, IssueKind::PlatformMismatch { .. })));
        }
        assert!(
            k.iter().any(|(a, kk)| a.as_deref() == Some("broken")
                && matches!(kk, IssueKind::InvalidApp { .. }))
        );
        assert!(
            k.iter()
                .any(|(a, kk)| a.is_none() && matches!(kk, IssueKind::CoreVersionBehind { .. }))
        );
    }

    #[test]
    fn default_fixes() {
        let fx = Fx::new();
        fx.app("enabled-missing", true, "");
        fx.app("disabled-stackr", false, "");
        fx.install("disabled-stackr");
        fx.record("disabled-stackr");
        fx.app("disabled-ext", false, "");
        fx.install("disabled-ext");
        fx.app("gone", false, "");
        fx.record("gone");
        fx.app("dep", false, "");
        fx.app("top", true, "depends: [dep]\n");
        let sx = fx.open();
        let issues = sx.doctor_issues();
        let find = |id: &str, pred: &dyn Fn(&IssueKind) -> bool| {
            issues
                .iter()
                .find(|i| i.app.as_deref() == Some(id) && pred(&i.kind))
                .unwrap()
                .clone()
        };
        let fix = |i: &Issue| sx.fix_plan(i, None).unwrap();
        match fix(&find("enabled-missing", &|k| {
            *k == IssueKind::EnabledNotInstalled
        })) {
            Fix::Plan { plan } => assert_eq!(plan.steps[0].action, crate::plan::Action::Install),
            f => panic!("{f:?}"),
        }
        match fix(&find("disabled-stackr", &|_| true)) {
            Fix::Plan { plan } => assert_eq!(plan.steps[0].action, crate::plan::Action::Uninstall),
            f => panic!("{f:?}"),
        }
        let ext = find("disabled-ext", &|_| true);
        assert_eq!(
            fix(&ext),
            Fix::Nothing,
            "unproven installs default to leave"
        );
        match sx.fix_plan(&ext, Some(FixChoice::UninstallAnyway)).unwrap() {
            Fix::Plan { plan } => assert_eq!(plan.steps[0].action, crate::plan::Action::Uninstall),
            f => panic!("{f:?}"),
        }
        assert_eq!(
            fix(&find("gone", &|_| true)),
            Fix::ForgetRecord { app: "gone".into() }
        );
        match fix(&find("top", &|k| {
            matches!(k, IssueKind::DisabledDependency { .. })
        })) {
            Fix::Plan { plan } => assert_eq!(plan.enable, vec!["dep"]),
            f => panic!("{f:?}"),
        }
    }

    #[test]
    fn recorded_unknown_provenance_releases_claim_and_keeps_binary() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nexposes: [jq]\nsource: { type: nix, package: jq }\n---\n",
        )
        .unwrap();
        let apt_bin = fx.tmp.path().join("usr/bin");
        std::fs::create_dir_all(&apt_bin).unwrap();
        let binary = apt_bin.join("jq");
        std::fs::write(&binary, "#!/bin/sh\necho 'jq-1.7'\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        fx.record("jq");
        fx.record("other");
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", apt_bin.display()));

        let issues = sx.doctor_issues();
        let issue = issues
            .iter()
            .find(|issue| {
                issue.app.as_deref() == Some("jq")
                    && matches!(
                        &issue.kind,
                        IssueKind::RecordedProvenanceMismatch { provenance }
                            if provenance.kind == provenance::Kind::Unknown
                    )
            })
            .unwrap_or_else(|| panic!("missing provenance mismatch: {issues:?}"));
        assert_eq!(issue.choices, vec![FixChoice::Release, FixChoice::Leave]);
        assert_eq!(
            sx.fix_plan(issue, None).unwrap(),
            Fix::ReleaseClaim { app: "jq".into() }
        );

        sx.release_claim("jq").unwrap();

        assert!(binary.exists(), "release must keep the binary");
        assert!(!sx.state.installed_by_stackr("jq"));
        assert!(
            sx.state.installed_by_stackr("other"),
            "release must preserve unrelated records"
        );
    }
}
