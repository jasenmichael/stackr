//! Building plans for enable/disable/install/uninstall (§6.5).

use crate::error::{Error, Result};
use crate::graph;
use crate::plan::{Action, Plan, Step};
use crate::state::InstallHow;
use crate::{Stackr, parallel_map, probe, source};
use std::collections::{BTreeMap, BTreeSet};

/// Options for [`Stackr::plan_install`].
#[derive(Debug, Clone, Default)]
pub struct InstallOpts {
    /// Reinstall the requested apps even if installed.
    pub force: bool,
}

/// Options for [`Stackr::plan_uninstall`].
#[derive(Debug, Clone, Default)]
pub struct UninstallOpts {
    pub purge: bool,
    pub cascade: bool,
    /// Uninstall even if stackr didn't install it.
    pub force: bool,
}

impl Stackr {
    /// Probe installed state for many ids in parallel.
    pub fn installed_map(&self, ids: &BTreeSet<String>) -> BTreeMap<String, bool> {
        let v: Vec<String> = ids.iter().cloned().collect();
        let ctx = self.probe_ctx();
        let res = parallel_map(&v, self.settings.jobs, |id| {
            match self.registry.apps.get(id) {
                Some(app) => self
                    .resolve_app_def(id, &app.def)
                    .is_ok_and(|resolved| probe::is_installed(app, &resolved, &ctx)),
                None => false,
            }
        });
        v.into_iter().zip(res).collect()
    }

    fn ensure_usable(&self, id: &str) -> Result<()> {
        self.app(id)?;
        let errors = self.validation_errors(id);
        if !errors.is_empty() {
            return Err(Error::InvalidApp {
                id: id.to_string(),
                errors,
            });
        }
        let app = self.app(id)?;
        if !self.platform.allowed_by(&app.def.platforms) {
            return Err(Error::Other(format!(
                "'{id}' is not available on {} (platforms: {})",
                self.platform,
                app.def.platforms.join(", ")
            )));
        }
        Ok(())
    }

    fn usable(&self, id: &str) -> std::result::Result<(), String> {
        self.ensure_usable(id).map_err(|e| e.to_string())
    }

    fn enable_notes(&self, roots: &BTreeSet<String>, closure: &BTreeSet<String>, plan: &mut Plan) {
        let g = self.registry.graph();
        for id in closure {
            let Some(app) = self.registry.apps.get(id) else {
                continue;
            };
            if app.def.enabled {
                continue;
            }
            plan.enable.push(id.clone());
            if !roots.contains(id) {
                let needed_by: Vec<String> = graph::direct_dependents(&g, id)
                    .into_iter()
                    .filter(|d| closure.contains(d))
                    .collect();
                plan.notes.push(format!(
                    "also enabling dependency '{id}' (needed by {})",
                    needed_by.join(", ")
                ));
            }
        }
    }

    /// `enable <ids>`: set enabled on ids and their disabled dependencies.
    pub fn plan_enable(&self, ids: &[String]) -> Result<Plan> {
        for id in ids {
            self.app(id)?;
        }
        let roots: BTreeSet<String> = ids.iter().cloned().collect();
        let g = self.registry.graph();
        let closure = graph::dep_closure(&g, &roots);
        if let Err(c) = graph::topo_order(&g, &closure) {
            return Err(Error::Cycle(c));
        }
        let mut plan = Plan::default();
        self.enable_notes(&roots, &closure, &mut plan);
        Ok(plan)
    }

    /// `install [<ids>]`: no ids = every enabled app that isn't installed.
    pub fn plan_install(&self, ids: &[String], opts: &InstallOpts) -> Result<Plan> {
        let explicit = !ids.is_empty();
        let mut plan = Plan::default();
        let g = self.registry.graph();
        let roots: BTreeSet<String> = if explicit {
            for id in ids {
                self.app(id)?;
            }
            ids.iter().cloned().collect()
        } else {
            self.registry
                .apps
                .values()
                .filter(|a| a.def.enabled)
                .map(|a| a.id.clone())
                .collect()
        };
        let mut closure = graph::dep_closure(&g, &roots);
        // Unusable apps: error when explicit; otherwise skip them and their dependents.
        let bad: BTreeMap<String, String> = closure
            .iter()
            .filter_map(|id| self.usable(id).err().map(|e| (id.clone(), e)))
            .collect();
        if explicit && let Some(id) = bad.keys().next() {
            self.ensure_usable(id)?;
        }
        if !bad.is_empty() {
            let bad_ids: BTreeSet<String> = bad.keys().cloned().collect();
            let affected = graph::dependents_closure(&g, &bad_ids);
            for (id, e) in &bad {
                plan.notes.push(format!("skipping '{id}': {e}"));
            }
            for id in &affected {
                if closure.contains(id) {
                    plan.notes
                        .push(format!("skipping '{id}': a dependency can't be installed"));
                }
            }
            closure.retain(|id| !bad_ids.contains(id) && !affected.contains(id));
        }
        let order = graph::topo_order(&g, &closure).map_err(Error::Cycle)?;
        let effective_roots: BTreeSet<String> = roots.intersection(&closure).cloned().collect();
        self.enable_notes(&effective_roots, &closure, &mut plan);
        let installed = self.installed_map(&closure);
        let mut step_of: BTreeMap<String, usize> = BTreeMap::new();
        for id in &order {
            let app = self.app(id)?;
            let is_installed = installed.get(id).copied().unwrap_or(false);
            let forced = opts.force && (explicit && roots.contains(id) || !explicit);
            if is_installed && !forced {
                plan.notes.push(format!("'{id}' is already installed"));
                continue;
            }
            let r = self.resolve_app_def(id, &app.def)?;
            let Some(cmd) = r.install else { continue };
            let after = self
                .registry
                .depends_of(app)
                .iter()
                .filter_map(|d| step_of.get(d).copied())
                .collect();
            let reason = if is_installed {
                "reinstall (--force)".to_string()
            } else if roots.contains(id) {
                "enabled, not installed".to_string()
            } else {
                "dependency".to_string()
            };
            step_of.insert(id.clone(), plan.steps.len());
            plan.steps.push(Step {
                app: id.clone(),
                action: Action::Install,
                command: cmd,
                reason,
                after,
                target_version: None,
            });
            if app.def.sudo {
                plan.sudo_apps.push(id.clone());
            }
        }
        Ok(plan)
    }

    fn enabled_dependents(&self, set: &BTreeSet<String>) -> BTreeSet<String> {
        let g = self.registry.graph();
        graph::dependents_closure(&g, set)
            .into_iter()
            .filter(|d| self.registry.apps.get(d).is_some_and(|a| a.def.enabled))
            .collect()
    }

    fn check_dependents(
        &self,
        action: &'static str,
        ids: &[String],
        cascade: bool,
    ) -> Result<BTreeSet<String>> {
        let mut set: BTreeSet<String> = ids.iter().cloned().collect();
        let deps = self.enabled_dependents(&set);
        if !deps.is_empty() {
            if !cascade {
                let g = self.registry.graph();
                let first = ids
                    .iter()
                    .find(|id| {
                        let one: BTreeSet<String> = [(*id).clone()].into();
                        graph::dependents_closure(&g, &one)
                            .iter()
                            .any(|d| deps.contains(d))
                    })
                    .cloned()
                    .unwrap_or_default();
                return Err(Error::HasDependents {
                    action,
                    id: first,
                    dependents: deps.into_iter().collect(),
                });
            }
            set.extend(deps);
        }
        Ok(set)
    }

    /// `disable <ids>` without uninstalling.
    pub fn plan_disable(&self, ids: &[String], cascade: bool) -> Result<Plan> {
        for id in ids {
            self.app(id)?;
        }
        let set = self.check_dependents("disable", ids, cascade)?;
        let mut plan = Plan::default();
        for id in &set {
            if self.registry.apps.get(id).is_some_and(|a| a.def.enabled) {
                plan.disable.push(id.clone());
                if !ids.contains(id) {
                    plan.notes
                        .push(format!("also disabling dependent '{id}' (--cascade)"));
                }
            }
        }
        Ok(plan)
    }

    /// `uninstall <ids>` (also used by `disable --uninstall`).
    pub fn plan_uninstall(&self, ids: &[String], opts: &UninstallOpts) -> Result<Plan> {
        for id in ids {
            self.app(id)?;
        }
        let set = self.check_dependents("uninstall", ids, opts.cascade)?;
        let g = self.registry.graph();
        let mut order = graph::topo_order(&g, &set).map_err(Error::Cycle)?;
        order.reverse(); // dependents first
        let mut plan = Plan::default();
        let installed = self.installed_map(&set);
        let mut step_of: BTreeMap<String, usize> = BTreeMap::new();
        for id in &order {
            let app = self.app(id)?;
            if app.def.enabled {
                plan.disable.push(id.clone());
            }
            if !ids.contains(id) {
                plan.notes
                    .push(format!("including dependent '{id}' (--cascade)"));
            }
            let errors = self.validation_errors(id);
            if !errors.is_empty() {
                if ids.contains(id) {
                    return Err(Error::InvalidApp {
                        id: id.clone(),
                        errors,
                    });
                }
                plan.notes
                    .push(format!("skipping '{id}': invalid definition"));
                continue;
            }
            let r = self.resolve_app_def(id, &app.def)?;
            let is_installed = installed.get(id).copied().unwrap_or(false);
            let how = self.state.apps.get(id).map(|record| record.how);
            let release_only = matches!(
                how,
                Some(InstallHow::Adopted) | Some(InstallHow::LegacyUnknown)
            );
            let mut uninstall_idx = None;
            // Adopted / legacy-unknown: forget claim only (never recipe uninstall),
            // even when version probe fails — ownership is state, not probe.
            if release_only {
                let after = graph::direct_dependents(&g, id)
                    .iter()
                    .filter_map(|d| step_of.get(d).copied())
                    .collect();
                uninstall_idx = Some(plan.steps.len());
                step_of.insert(id.clone(), plan.steps.len());
                plan.notes
                    .push(format!("'{id}': adopted — release claim only"));
                plan.steps.push(Step {
                    app: id.clone(),
                    action: Action::Uninstall,
                    command: source::Cmd::shell("true"),
                    reason: "adopted: release claim only".into(),
                    after,
                    target_version: None,
                });
            } else if !is_installed {
                plan.notes.push(format!("'{id}' is not installed"));
            } else if !self.state.installed_by_stackr(id) && !opts.force {
                if ids.contains(id) {
                    return Err(Error::Other(format!(
                        "'{id}' was not installed by stackr; use --force to run its uninstall command anyway"
                    )));
                }
                plan.notes.push(format!(
                    "skipping uninstall of '{id}': not installed by stackr (use --force)"
                ));
            } else if let Some(cmd) = r.uninstall.clone() {
                let after = graph::direct_dependents(&g, id)
                    .iter()
                    .filter_map(|d| step_of.get(d).copied())
                    .collect();
                uninstall_idx = Some(plan.steps.len());
                step_of.insert(id.clone(), plan.steps.len());
                plan.steps.push(Step {
                    app: id.clone(),
                    action: Action::Uninstall,
                    command: cmd,
                    reason: if is_installed && !self.state.installed_by_stackr(id) {
                        "installed outside stackr (--force)".into()
                    } else {
                        "requested".into()
                    },
                    after,
                    target_version: None,
                });
                if app.def.sudo {
                    plan.sudo_apps.push(id.clone());
                }
            }
            if opts.purge {
                match r.purge.clone() {
                    Some(cmd) => plan.steps.push(Step {
                        app: id.clone(),
                        action: Action::Purge,
                        command: cmd,
                        reason: "--purge".into(),
                        after: uninstall_idx.into_iter().collect(),
                        target_version: None,
                    }),
                    None => plan.notes.push(format!("'{id}' has no purge command")),
                }
            }
        }
        Ok(plan)
    }
}

impl Stackr {
    /// `update`: build update steps for the selected check results.
    /// Pinned apps install their pin (via the pin-aware install command) unless `ignore_pin`.
    pub fn plan_update(
        &self,
        selected: &[crate::check::CheckResult],
        ignore_pin: bool,
    ) -> Result<Plan> {
        let mut plan = Plan::default();
        let g = self.registry.graph();
        let ids: BTreeSet<String> = selected.iter().map(|r| r.id.clone()).collect();
        let order = graph::topo_order(&g, &ids).map_err(Error::Cycle)?;
        for id in order {
            let Some(r) = selected.iter().find(|r| r.id == id) else {
                continue;
            };
            self.ensure_usable(&id)?;
            let app = self.app(&id)?;
            let res = self.resolve_app_def(&id, &app.def)?;
            let adopted_owner = self
                .state
                .apps
                .get(&id)
                .filter(|record| record.how == InstallHow::Adopted)
                .and_then(|record| record.owner.clone());

            if let Some(owner) = adopted_owner {
                let Some(provider) = crate::provider::by_id(&owner.provider) else {
                    plan.notes.push(format!(
                        "skipping '{id}': unknown owner provider '{}'",
                        owner.provider
                    ));
                    continue;
                };
                match provider.plan_owner_update(&owner, &self.settings.providers.allow_sudo) {
                    Ok(Some(cmd)) => {
                        plan.steps.push(Step {
                            app: id.clone(),
                            action: Action::Update,
                            command: cmd,
                            reason: format!(
                                "owner {}/{}: {} -> {}",
                                owner.provider,
                                owner.package,
                                r.current.as_deref().unwrap_or("?"),
                                r.latest.as_deref().unwrap_or("latest")
                            ),
                            after: vec![],
                            target_version: r.latest.clone(),
                        });
                        if provider.owner_update_needs_sudo() {
                            plan.sudo_apps.push(id.clone());
                        }
                    }
                    Ok(None) => {
                        plan.notes.push(format!(
                            "skipping '{id}': owner '{}' cannot update in place",
                            owner.provider
                        ));
                    }
                    Err(error) => {
                        plan.notes.push(format!("skipping '{id}': {error}"));
                    }
                }
                continue;
            }

            let (cmd, target, reason) = match (&app.def.pin, ignore_pin) {
                (Some(pin), false) => (
                    res.install.clone(),
                    Some(pin.clone()),
                    format!("pinned to {pin}"),
                ),
                _ => (
                    res.update.clone(),
                    r.latest.clone(),
                    format!(
                        "{} -> {}",
                        r.current.as_deref().unwrap_or("?"),
                        r.latest.as_deref().unwrap_or("latest")
                    ),
                ),
            };
            let Some(mut cmd) = cmd else { continue };
            // pin-less built-in update for --ignore-pin on github-release
            if ignore_pin && let source::Cmd::GithubInstall { version, .. } = &mut cmd {
                *version = None;
            }
            plan.steps.push(Step {
                app: id.clone(),
                action: Action::Update,
                command: cmd,
                reason,
                after: vec![],
                target_version: target,
            });
            if app.def.sudo {
                plan.sudo_apps.push(id.clone());
            }
        }
        Ok(plan)
    }
}

impl Stackr {
    /// After a core/stack replace changed an installed app's recipe (§9.2): old
    /// `uninstall` (from the backup text) → new `install`.
    pub fn plan_reinstall_after_replace(&self, id: &str, old_text: &str) -> Result<Plan> {
        let app = self.app(id)?;
        let (old_def, _) = crate::app::parse_app_text(old_text).map_err(|e| Error::InvalidApp {
            id: id.to_string(),
            errors: vec![e],
        })?;
        let old = self.resolve_app_def(id, &old_def)?;
        let new = self.resolve_app_def(id, &app.def)?;
        let mut plan = Plan::default();
        if let Some(cmd) = old.uninstall {
            plan.steps.push(Step {
                app: id.to_string(),
                action: Action::Uninstall,
                command: cmd,
                reason: "old recipe".into(),
                after: vec![],
                target_version: None,
            });
        }
        if let Some(cmd) = new.install {
            plan.steps.push(Step {
                app: id.to_string(),
                action: Action::Install,
                command: cmd,
                reason: "new recipe".into(),
                after: (0..plan.steps.len()).collect(),
                target_version: None,
            });
        }
        if app.def.sudo || old_def.sudo {
            plan.sudo_apps.push(id.to_string());
        }
        Ok(plan)
    }
}
