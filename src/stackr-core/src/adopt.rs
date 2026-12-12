//! Claim (or reinstall) tools that are already on PATH.

use crate::error::Result;
use crate::plan::Plan;
use crate::planner::{InstallOpts, UninstallOpts};
use crate::provenance::{self, Kind, Provenance};
use crate::{Stackr, probe};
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
    /// Ownership cannot be proven — refused without `--reinstall`.
    RefusedUnknown { provenance: Provenance },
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
        let source = self.selected_source(&app.def)?;
        Ok(provenance::classify_for(app, source, self.path()))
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
        let resolved = self.resolve_def(&app.def)?;
        let ctx = self.probe_ctx();
        let installed = probe::is_installed(&app, &resolved, &ctx);
        let source = self.selected_source(&app.def)?;
        let prov = provenance::classify_for(&app, source, self.path());

        if !installed {
            return Ok(AdoptResult {
                id: id.into(),
                action: AdoptAction::NotInstalled,
                message: format!("'{id}' is not installed (PATH exposes missing)"),
            });
        }

        if prov.kind == Kind::Unknown && !reinstall {
            return Ok(AdoptResult {
                id: id.into(),
                message: format!(
                    "'{id}' ownership cannot be proven ({}); use --reinstall to install with stackr",
                    prov.reason
                ),
                action: AdoptAction::RefusedUnknown { provenance: prov },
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::State;
    use crate::testutil::Fx;

    #[test]
    fn adopt_refuses_unknown_nix_provenance_without_recording_state() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: false\ndescription: d\nexposes: [jq]\nsource: { type: nix, package: jq }\n---\n",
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

        let app_path = app_dir.join("jq.md");
        let state_path = fx.tmp.path().join("s/state.json");
        let app_before = std::fs::read_to_string(&app_path).unwrap();
        let state_before = State::load(&state_path).unwrap();
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", apt_bin.display()));

        let results = sx.adopt(&["jq".into()], false).unwrap();

        assert!(
            matches!(
                &results[0].action,
                AdoptAction::RefusedUnknown { provenance }
                    if provenance.kind == Kind::Unknown
            ),
            "{results:?}"
        );
        assert_eq!(State::load(&state_path).unwrap(), state_before);
        assert!(!state_path.exists(), "refusal must not create state.json");
        assert_eq!(std::fs::read_to_string(&app_path).unwrap(), app_before);

        let results = sx.adopt(&["jq".into()], true).unwrap();
        assert!(
            matches!(&results[0].action, AdoptAction::Reinstall { .. }),
            "{results:?}"
        );
        assert_eq!(State::load(&state_path).unwrap(), state_before);
        assert!(!state_path.exists(), "a plan must not create state.json");
        assert_eq!(std::fs::read_to_string(&app_path).unwrap(), app_before);

        drop(sx);
        fx.record("jq");
        let state_before = State::load(&state_path).unwrap();
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", apt_bin.display()));

        let results = sx.adopt(&["jq".into()], false).unwrap();

        assert!(
            matches!(
                &results[0].action,
                AdoptAction::RefusedUnknown { provenance }
                    if provenance.kind == Kind::Unknown
            ),
            "a stale state claim must not bypass provenance: {results:?}"
        );
        assert_eq!(State::load(&state_path).unwrap(), state_before);
        assert_eq!(std::fs::read_to_string(&app_path).unwrap(), app_before);
    }
}
