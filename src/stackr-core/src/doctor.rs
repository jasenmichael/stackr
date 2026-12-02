//! `stackr doctor` (§7.2): read-only diagnosis plus fix plans.

use crate::error::Result;
use crate::plan::Plan;
use crate::planner::{InstallOpts, UninstallOpts};
use crate::{Stackr, coresync, probe, source};
use serde::Serialize;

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
            let installed = probe::is_installed(app, &source::resolve(&app.def), &ctx);
            let recorded = self.state.installed_by_stackr(id);
            match (enabled, installed, recorded) {
                (true, false, true) | (false, false, true) => v.push(Issue {
                    app: Some(id.clone()),
                    kind: IssueKind::RecordedButMissing { enabled },
                    message: match probe::first_missing(app, &ctx.path) {
                        Some(c) => {
                            format!("{id}: installed by stackr, but '{c}' is missing — reinstall?")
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
                    choices: vec![
                        FixChoice::Adopt,
                        FixChoice::Reinstall,
                        FixChoice::UninstallAnyway,
                        FixChoice::Leave,
                    ],
                }),
                (true, true, false) => v.push(Issue {
                    app: Some(id.clone()),
                    kind: IssueKind::EnabledInstalledExternal,
                    message: format!(
                        "{id}: enabled and on PATH, but not recorded as installed by stackr"
                    ),
                    choices: vec![FixChoice::Adopt, FixChoice::Reinstall, FixChoice::Leave],
                }),
                _ => {}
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
            FixChoice::ForgetRecord => Fix::ForgetRecord { app: id },
            FixChoice::CoreSync => Fix::CoreSync,
        })
    }

    /// Apply adopt claim for doctor `--fix`.
    pub fn apply_adopt(&mut self, id: &str) -> Result<()> {
        let results = self.adopt(&[id.to_string()], false)?;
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
            Fix::Adopt {
                app: "disabled-ext".into()
            },
            "default fix is adopt"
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
}
