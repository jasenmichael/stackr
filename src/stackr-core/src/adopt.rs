//! Claim (or reinstall) tools that are already on PATH.

use crate::error::Result;
use crate::plan::Plan;
use crate::planner::{InstallOpts, UninstallOpts};
use crate::provenance::{self, Kind, Provenance};
use crate::{Stackr, probe, source};
use serde::Serialize;

/// What `adopt` did (or plans to do) for one app.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum AdoptAction {
    /// Already in state.json as stackr-owned.
    AlreadyManaged { provenance: Provenance },
    /// Enabled + recorded ownership without re-running install.
    Claimed { provenance: Provenance },
    /// Foreign layout — refused without `--reinstall`.
    RefusedForeign { provenance: Provenance },
    /// Not on PATH.
    NotInstalled,
    /// Caller should run this plan (uninstall --force then install --force).
    Reinstall { plan: Plan, provenance: Provenance },
}

/// One adopt result.
#[derive(Debug, Clone, Serialize)]
pub struct AdoptResult {
    pub id: String,
    #[serde(flatten)]
    pub action: AdoptAction,
    pub message: String,
}

impl Stackr {
    /// Classify provenance for an installed (or missing) app.
    pub fn provenance_of(&self, id: &str) -> Result<Provenance> {
        let app = self.app(id)?;
        Ok(provenance::classify(app, self.path()))
    }

    /// Claim ownership of apps already on PATH, or build a reinstall plan.
    ///
    /// Does not execute a reinstall plan — the CLI confirms and runs it.
    pub fn adopt(&mut self, ids: &[String], reinstall: bool) -> Result<Vec<AdoptResult>> {
        self.check_ids(ids)?;
        let _ = self.refresh_path();
        let mut out = Vec::new();
        for id in ids {
            out.push(self.adopt_one(id, reinstall)?);
        }
        Ok(out)
    }

    fn adopt_one(&mut self, id: &str, reinstall: bool) -> Result<AdoptResult> {
        let app = self.app(id)?.clone();
        let resolved = source::resolve(&app.def);
        let ctx = self.probe_ctx();
        let installed = probe::is_installed(&app, &resolved, &ctx);
        let prov = provenance::classify(&app, self.path());

        if !installed {
            return Ok(AdoptResult {
                id: id.into(),
                action: AdoptAction::NotInstalled,
                message: format!("'{id}' is not installed (PATH exposes missing)"),
            });
        }

        if self.state.installed_by_stackr(id) && !reinstall {
            return Ok(AdoptResult {
                id: id.into(),
                message: format!("'{id}' is already managed by stackr"),
                action: AdoptAction::AlreadyManaged { provenance: prov },
            });
        }

        if reinstall {
            let mut plan = self.plan_uninstall(
                &[id.to_string()],
                &UninstallOpts {
                    purge: false,
                    cascade: false,
                    force: true,
                },
            )?;
            let install = self.plan_install(&[id.to_string()], &InstallOpts { force: true })?;
            plan.steps.extend(install.steps);
            plan.notes.extend(install.notes);
            plan.sudo_apps.extend(install.sudo_apps);
            return Ok(AdoptResult {
                id: id.into(),
                message: format!("'{id}': reinstall with stackr ({})", prov.reason),
                action: AdoptAction::Reinstall {
                    plan,
                    provenance: prov,
                },
            });
        }

        if prov.kind == Kind::Foreign {
            return Ok(AdoptResult {
                id: id.into(),
                message: format!(
                    "'{id}' looks foreign ({}); use --reinstall to remove and install with stackr",
                    prov.reason
                ),
                action: AdoptAction::RefusedForeign { provenance: prov },
            });
        }

        // Claim: enable + record + env.sh
        if !app.def.enabled {
            self.set_enabled(&[id.to_string()], true)?;
        }
        self.state.record_install(id, vec![]);
        self.state.save(&self.layout.state())?;
        let _ = self.sync_env(Some((id, true)));
        Ok(AdoptResult {
            id: id.into(),
            message: format!("'{id}' claimed by stackr ({})", prov.reason),
            action: AdoptAction::Claimed { provenance: prov },
        })
    }
}
