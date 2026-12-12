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
        let source = self.selected_source_for(id, &app.def)?;
        Ok(provenance::classify_for(app, source, self.path()))
    }

    /// Claim ownership of apps already on PATH, or build a reinstall plan.
    ///
    /// Does not execute a reinstall plan — the CLI confirms and runs it.
    pub fn adopt(
        &mut self,
        ids: &[String],
        reinstall: bool,
        allow_unmanaged: bool,
    ) -> Result<Vec<AdoptResult>> {
        self.check_ids(ids)?;
        let _ = self.refresh_path();
        let mut out = Vec::new();
        for id in ids {
            out.push(self.adopt_one(id, reinstall, allow_unmanaged)?);
        }
        Ok(out)
    }

    fn adopt_one(
        &mut self,
        id: &str,
        reinstall: bool,
        allow_unmanaged: bool,
    ) -> Result<AdoptResult> {
        let app = self.app(id)?.clone();
        let resolved = self.resolve_app_def(id, &app.def)?;
        let ctx = self.probe_ctx();
        let source = self.selected_source_for(id, &app.def)?;
        let prov = provenance::classify_for(&app, source, self.path());
        let locations = prov
            .locations
            .iter()
            .map(|(_, path)| path.clone())
            .collect::<Vec<_>>();
        let owner = crate::provider::detect_owner(&locations, &ctx);
        let installed = if owner.is_some() {
            probe::exposes_installed(&app, &ctx)
        } else {
            probe::is_installed(&app, &resolved, &ctx)
        };

        if !installed {
            return Ok(AdoptResult {
                id: id.into(),
                action: AdoptAction::NotInstalled,
                message: format!("'{id}' is not installed (PATH exposes missing)"),
            });
        }

        if prov.kind == Kind::Unknown && owner.is_none() && !reinstall && !allow_unmanaged {
            return Ok(AdoptResult {
                id: id.into(),
                message: format!(
                    "'{id}' ownership cannot be proven ({}); use --allow-unmanaged to claim a bare binary, or --reinstall to install with stackr",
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

        if prov.kind == Kind::Foreign && owner.is_none() && !allow_unmanaged {
            return Ok(AdoptResult {
                id: id.into(),
                message: format!(
                    "'{id}' looks foreign ({}); use --reinstall to remove and install with stackr",
                    prov.reason
                ),
                action: AdoptAction::RefusedForeign { provenance: prov },
            });
        }
        let owner = owner.or_else(|| {
            allow_unmanaged.then(|| crate::state::Owner {
                provider: "unmanaged".into(),
                package: id.to_string(),
                reference: None,
            })
        });
        // Claim: enable + record + env.sh
        if !app.def.enabled {
            self.set_enabled(&[id.to_string()], true)?;
        }
        self.state.record_adoption(id, owner.clone());
        self.state.save(&self.layout.state())?;
        let _ = self.sync_env(Some((id, true)));
        let detail = owner
            .as_ref()
            .map(|o| format!("{}:{}", o.provider, o.package))
            .unwrap_or_else(|| prov.reason.clone());
        Ok(AdoptResult {
            id: id.into(),
            message: format!("'{id}' claimed by stackr ({detail})"),
            action: AdoptAction::Claimed { provenance: prov },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{CheckStatus, RegistryClient, Release};
    use crate::runner::{Captured, CommandRunner, Env};
    use crate::state::{InstallHow, Owner, State};
    use crate::testutil::Fx;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[derive(Debug)]
    struct AptCommands {
        owned_path: String,
    }

    #[derive(Debug)]
    struct NoOwnerCommands;

    impl CommandRunner for NoOwnerCommands {
        fn capture(
            &self,
            _program: &Path,
            _args: &[&str],
            _cwd: Option<&Path>,
            _env: &Env,
            _timeout: Option<Duration>,
        ) -> std::io::Result<Captured> {
            Ok(Captured {
                code: Some(1),
                ..Captured::default()
            })
        }
    }

    impl CommandRunner for AptCommands {
        fn capture(
            &self,
            program: &Path,
            args: &[&str],
            _cwd: Option<&Path>,
            _env: &Env,
            _timeout: Option<Duration>,
        ) -> std::io::Result<Captured> {
            let (code, stdout) = if program == Path::new("/usr/bin/dpkg-query")
                && args == ["-S", self.owned_path.as_str()]
            {
                (0, format!("jq: {}\n", self.owned_path))
            } else if program == Path::new("/usr/bin/dpkg-query")
                && args == ["-W", "-f=${Version}\\n", "jq"]
            {
                (0, "1.7.1\n".into())
            } else if program == Path::new("/usr/bin/apt-cache") && args == ["policy", "jq"] {
                (0, "jq:\n  Installed: 1.7.1\n  Candidate: 1.7.2\n".into())
            } else {
                panic!("unexpected command: {program:?} {args:?}");
            };
            Ok(Captured {
                stdout,
                code: Some(code),
                ..Captured::default()
            })
        }
    }

    #[derive(Debug)]
    struct FakeRegistry {
        nix_checks: AtomicUsize,
    }

    impl RegistryClient for FakeRegistry {
        fn github_release(&self, _repo: &str, _tag: Option<&str>) -> Result<Release, String> {
            Err("unused".into())
        }

        fn npm_latest(&self, _package: &str) -> Result<String, String> {
            Err("unused".into())
        }

        fn crates_latest(&self, _package: &str) -> Result<String, String> {
            Err("unused".into())
        }

        fn nixhub_latest(&self, _package: &str) -> Result<String, String> {
            self.nix_checks.fetch_add(1, Ordering::SeqCst);
            Ok("99.0.0".into())
        }

        fn download(&self, _url: &str) -> Result<Vec<u8>, String> {
            Err("unused".into())
        }
    }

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
        sx.set_command_runner(Arc::new(NoOwnerCommands));

        let result = sx.adopt_one("jq", false, false).unwrap();

        assert!(
            matches!(
                &result.action,
                AdoptAction::RefusedUnknown { provenance }
                    if provenance.kind == Kind::Unknown
            ),
            "{result:?}"
        );
        assert_eq!(State::load(&state_path).unwrap(), state_before);
        assert!(!state_path.exists(), "refusal must not create state.json");
        assert_eq!(std::fs::read_to_string(&app_path).unwrap(), app_before);

        let result = sx.adopt_one("jq", true, false).unwrap();
        assert!(
            matches!(&result.action, AdoptAction::Reinstall { .. }),
            "{result:?}"
        );
        assert_eq!(State::load(&state_path).unwrap(), state_before);
        assert!(!state_path.exists(), "a plan must not create state.json");
        assert_eq!(std::fs::read_to_string(&app_path).unwrap(), app_before);

        drop(sx);
        fx.record("jq");
        let state_before = State::load(&state_path).unwrap();
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", apt_bin.display()));
        sx.set_command_runner(Arc::new(NoOwnerCommands));

        let result = sx.adopt_one("jq", false, false).unwrap();

        assert!(
            matches!(
                &result.action,
                AdoptAction::RefusedUnknown { provenance }
                    if provenance.kind == Kind::Unknown
            ),
            "a stale state claim must not bypass provenance: {result:?}"
        );
        assert_eq!(State::load(&state_path).unwrap(), state_before);
        assert_eq!(std::fs::read_to_string(&app_path).unwrap(), app_before);
    }

    #[test]
    fn adopt_records_detected_apt_owner_and_check_routes_by_owner() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: false\ndescription: d\nexposes: [jq]\nsource: { type: nix, package: jq }\nversion: \"false\"\n---\n",
        )
        .unwrap();
        let bin_dir = fx.tmp.path().join("usr/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let binary = bin_dir.join("jq");
        std::fs::write(&binary, "#!/bin/sh\necho 'jq-1.6'\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let owned_path = binary.canonicalize().unwrap().display().to_string();
        let commands = Arc::new(AptCommands { owned_path });
        let registry = Arc::new(FakeRegistry {
            nix_checks: AtomicUsize::new(0),
        });
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", bin_dir.display()));
        sx.set_command_runner(commands);
        sx.set_client(registry.clone());

        let result = sx.adopt_one("jq", false, false).unwrap();

        assert!(matches!(
            result.action,
            AdoptAction::Claimed {
                provenance: Provenance {
                    kind: Kind::Unknown,
                    ..
                }
            }
        ));
        let record = &sx.state.apps["jq"];
        assert_eq!(record.how, InstallHow::Adopted);
        assert_eq!(
            record.owner,
            Some(Owner {
                provider: "apt".into(),
                package: "jq".into(),
                reference: Some("1.7.1".into()),
            })
        );
        sx.state
            .apps
            .get_mut("jq")
            .unwrap()
            .owner
            .as_mut()
            .unwrap()
            .reference = Some("stale-state-version".into());

        let checked = sx.check(&["jq".into()], true).unwrap();

        assert_eq!(checked[0].current.as_deref(), Some("1.7.1"));
        assert_eq!(checked[0].latest.as_deref(), Some("1.7.2"));
        assert_eq!(checked[0].status, CheckStatus::UpdateAvailable);
        assert_eq!(registry.nix_checks.load(Ordering::SeqCst), 0);
        assert_eq!(sx.cached_latest("jq").as_deref(), Some("1.7.2"));
    }

    #[test]
    fn adopted_uninstall_releases_claim_only() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nexposes: [jq]\nsource: { type: nix, package: jq }\nsudo: true\nuninstall: sudo apt-get remove -y jq\n---\n",
        )
        .unwrap();
        let bin_dir = fx.tmp.path().join("usr/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let binary = bin_dir.join("jq");
        std::fs::write(&binary, "#!/bin/sh\necho jq\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", bin_dir.display()));
        sx.state.record_adoption(
            "jq",
            Some(Owner {
                provider: "apt".into(),
                package: "jq".into(),
                reference: Some("1.7.1".into()),
            }),
        );
        sx.state.save(&sx.layout.state()).unwrap();

        let plan = sx
            .plan_uninstall(
                &["jq".into()],
                &UninstallOpts {
                    purge: false,
                    cascade: false,
                    force: false,
                },
            )
            .unwrap();

        assert!(plan.disable.contains(&"jq".into()));
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].action, crate::plan::Action::Uninstall);
        assert!(
            plan.steps[0].reason.contains("release claim"),
            "{}",
            plan.steps[0].reason
        );
        assert!(
            !plan.steps[0].command.display().contains("apt-get remove"),
            "{}",
            plan.steps[0].command.display()
        );
        assert!(plan.sudo_apps.is_empty());
    }

    #[test]
    fn adopted_apt_update_requires_allow_sudo() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nexposes: [jq]\nsource: { type: nix, package: jq }\nversion: \"false\"\n---\n",
        )
        .unwrap();
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.state.record_adoption(
            "jq",
            Some(Owner {
                provider: "apt".into(),
                package: "jq".into(),
                reference: Some("1.7.1".into()),
            }),
        );
        let selected = vec![crate::check::CheckResult {
            id: "jq".into(),
            current: Some("1.7.1".into()),
            latest: Some("1.7.2".into()),
            pin: None,
            status: CheckStatus::UpdateAvailable,
            cached: false,
            message: None,
        }];

        let refused = sx.plan_update(&selected, false).unwrap();
        assert!(
            refused.steps.is_empty(),
            "apt owner update must not run without allow_sudo"
        );
        assert!(
            refused.notes.iter().any(|n| n.contains("allow_sudo")),
            "{:?}",
            refused.notes
        );

        sx.settings.providers.allow_sudo = vec!["apt".into()];
        let allowed = sx.plan_update(&selected, false).unwrap();
        assert_eq!(allowed.steps.len(), 1);
        let cmd = allowed.steps[0].command.display();
        assert!(
            cmd.contains("/usr/bin/apt-get")
                && cmd.contains("--only-upgrade")
                && cmd.contains("jq"),
            "{cmd}"
        );
        assert!(allowed.sudo_apps.contains(&"jq".into()));
    }

    #[test]
    fn adopted_nix_update_uses_owner_not_recipe() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nexposes: [jq]\nsource: { type: apt, package: jq }\nsudo: true\nupdate: sudo apt-get install -y --only-upgrade jq\n---\n",
        )
        .unwrap();
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.state.record_adoption(
            "jq",
            Some(Owner {
                provider: "nix".into(),
                package: "jq".into(),
                reference: None,
            }),
        );
        let selected = vec![crate::check::CheckResult {
            id: "jq".into(),
            current: Some("1.7.1".into()),
            latest: Some("1.7.2".into()),
            pin: None,
            status: CheckStatus::UpdateAvailable,
            cached: false,
            message: None,
        }];

        let plan = sx.plan_update(&selected, false).unwrap();
        assert_eq!(plan.steps.len(), 1);
        let cmd = plan.steps[0].command.display();
        assert!(
            cmd.contains("profile") && cmd.contains("nixpkgs#jq"),
            "{cmd}"
        );
        assert!(!cmd.contains("apt-get"), "{cmd}");
    }

    #[test]
    fn adopt_allow_unmanaged_claims_bare_binary() {
        let fx = Fx::new();
        let app_dir = fx.tmp.path().join("s/apps/jq");
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join("jq.md"),
            "---\nschema: 1\nlabel: jq\nenabled: false\ndescription: d\nexposes: [jq]\nsource: { type: script }\ninstall: true\nuninstall: true\nversion: echo 1.0\n---\n",
        )
        .unwrap();
        let bin_dir = fx.tmp.path().join("usr/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let binary = bin_dir.join("jq");
        std::fs::write(&binary, "#!/bin/sh\necho jq\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut sx = Stackr::open(fx.tmp.path().join("s")).unwrap();
        sx.set_path(format!("{}:/usr/bin:/bin", bin_dir.display()));
        sx.set_command_runner(Arc::new(NoOwnerCommands));

        let refused = sx.adopt_one("jq", false, false).unwrap();
        assert!(matches!(refused.action, AdoptAction::RefusedUnknown { .. }));

        let claimed = sx.adopt_one("jq", false, true).unwrap();
        assert!(
            matches!(claimed.action, AdoptAction::Claimed { .. }),
            "{claimed:?}"
        );
        let record = &sx.state.apps["jq"];
        assert_eq!(record.how, InstallHow::Adopted);
        assert_eq!(
            record.owner,
            Some(Owner {
                provider: "unmanaged".into(),
                package: "jq".into(),
                reference: None,
            })
        );
    }
}
