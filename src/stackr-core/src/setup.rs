//! `stackr setup` plan computation (§7.1). The prompts live in the CLI.

use crate::Stackr;
use crate::error::{Error, Result};
use crate::graph;
use crate::plan::{Action, Plan, Step};
use crate::planner::{InstallOpts, UninstallOpts};
use serde::Serialize;
use std::collections::BTreeSet;

/// What a selection would change (step 2 of the wizard).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SetupPreview {
    /// Final enabled set (selection + dependencies).
    pub enabled: Vec<String>,
    /// Dependencies added automatically.
    pub auto_added: Vec<String>,
    pub to_enable: Vec<String>,
    pub to_disable: Vec<String>,
    /// Enabled and not installed.
    pub to_install: Vec<String>,
    /// Newly disabled and installed by stackr.
    pub to_uninstall: Vec<String>,
    /// Newly disabled, installed outside stackr: left in place.
    pub left_installed: Vec<String>,
    /// to_uninstall apps that have a purge command (step 3 options).
    pub purge_candidates: Vec<String>,
}

impl Stackr {
    /// Apps offered by setup: valid apps for this platform.
    pub fn setup_candidates(&self) -> Vec<String> {
        self.registry
            .apps
            .values()
            .filter(|a| {
                self.platform.allowed_by(&a.def.platforms)
                    && self.validation_errors(&a.id).is_empty()
            })
            .map(|a| a.id.clone())
            .collect()
    }

    /// Compute the diff for a selection.
    pub fn setup_preview(&self, selection: &BTreeSet<String>) -> Result<SetupPreview> {
        for id in selection {
            self.app(id)?;
        }
        let g = self.registry.graph();
        let closure = graph::dep_closure(&g, selection);
        graph::topo_order(&g, &closure).map_err(Error::Cycle)?;
        let currently: BTreeSet<String> = self
            .registry
            .apps
            .values()
            .filter(|a| a.def.enabled)
            .map(|a| a.id.clone())
            .collect();
        let relevant: BTreeSet<String> = closure.union(&currently).cloned().collect();
        let installed = self.installed_map(&relevant);
        let mut p = SetupPreview {
            enabled: closure.iter().cloned().collect(),
            auto_added: closure.difference(selection).cloned().collect(),
            to_enable: closure.difference(&currently).cloned().collect(),
            to_disable: currently.difference(&closure).cloned().collect(),
            ..Default::default()
        };
        p.to_install = closure
            .iter()
            .filter(|id| !installed.get(*id).copied().unwrap_or(false))
            .cloned()
            .collect();
        for id in &p.to_disable {
            if installed.get(id).copied().unwrap_or(false) {
                if self.state.installed_by_stackr(id) {
                    p.to_uninstall.push(id.clone());
                } else {
                    p.left_installed.push(id.clone());
                }
            }
        }
        p.purge_candidates = p
            .to_uninstall
            .iter()
            .filter(|id| {
                self.registry
                    .apps
                    .get(*id)
                    .and_then(|app| self.resolve_app_def(id, &app.def).ok())
                    .is_some_and(|resolved| resolved.purge.is_some())
            })
            .cloned()
            .collect();
        Ok(p)
    }

    /// Build the full plan: write enabled lines, uninstall (with chosen purges), then install.
    pub fn plan_setup(
        &self,
        selection: &BTreeSet<String>,
        purges: &BTreeSet<String>,
    ) -> Result<Plan> {
        let pv = self.setup_preview(selection)?;
        let mut plan = Plan::default();
        for id in &pv.auto_added {
            plan.notes.push(format!("adding dependency '{id}'"));
        }
        for id in &pv.left_installed {
            plan.notes.push(format!(
                "'{id}' was installed outside stackr; disabling it but leaving it installed"
            ));
        }
        if !pv.to_uninstall.is_empty() {
            let mut un = self.plan_uninstall(
                &pv.to_uninstall,
                &UninstallOpts {
                    purge: false,
                    cascade: true,
                    force: false,
                },
            )?;
            // per-app purges, each after that app's uninstall
            let mut extra = Vec::new();
            for id in purges {
                if !pv.to_uninstall.contains(id) {
                    continue;
                }
                let Some(cmd) = self
                    .registry
                    .apps
                    .get(id)
                    .and_then(|app| self.resolve_app_def(id, &app.def).ok())
                    .and_then(|resolved| resolved.purge)
                else {
                    continue;
                };
                let after = un
                    .steps
                    .iter()
                    .position(|s| &s.app == id && s.action == Action::Uninstall)
                    .into_iter()
                    .collect();
                extra.push(Step {
                    app: id.clone(),
                    action: Action::Purge,
                    command: cmd,
                    reason: "purge selected in setup".into(),
                    after,
                    target_version: None,
                });
            }
            un.steps.extend(extra);
            plan.steps.extend(un.steps);
            plan.sudo_apps.extend(un.sudo_apps);
        }
        let ids: Vec<String> = pv.enabled.clone();
        if !ids.is_empty() {
            let ins = self.plan_install(&ids, &InstallOpts::default())?;
            let offset = plan.steps.len();
            for mut s in ins.steps {
                s.after = s.after.iter().map(|i| i + offset).collect();
                plan.steps.push(s);
            }
            plan.sudo_apps.extend(ins.sudo_apps);
            plan.notes.extend(
                ins.notes
                    .into_iter()
                    .filter(|n| !n.starts_with("also enabling")),
            );
        }
        plan.enable = pv.to_enable;
        plan.disable = pv.to_disable;
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use crate::plan::Action;
    use crate::testutil::Fx;
    use std::collections::BTreeSet;

    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn preview_adds_deps_and_computes_diff() {
        let fx = Fx::new();
        fx.app("rust", false, "");
        fx.app("ripgrep", false, "depends: [rust]\n");
        fx.app("old", true, "purge: 'true'\n");
        fx.app("ext", true, "");
        fx.app("keep", true, "");
        fx.install("old");
        fx.record("old");
        fx.install("ext"); // installed outside stackr
        fx.install("keep");
        let sx = fx.open();
        let pv = sx.setup_preview(&set(&["ripgrep", "keep"])).unwrap();
        assert_eq!(pv.enabled, vec!["keep", "ripgrep", "rust"]);
        assert_eq!(pv.auto_added, vec!["rust"]);
        assert_eq!(pv.to_enable, vec!["ripgrep", "rust"]);
        assert_eq!(pv.to_disable, vec!["ext", "old"]);
        assert_eq!(pv.to_install, vec!["ripgrep", "rust"]);
        assert_eq!(pv.to_uninstall, vec!["old"]);
        assert_eq!(pv.left_installed, vec!["ext"]);
        assert_eq!(pv.purge_candidates, vec!["old"]);
    }

    #[test]
    fn plan_orders_uninstall_purge_then_install() {
        let fx = Fx::new();
        fx.app("rust", false, "");
        fx.app("ripgrep", false, "depends: [rust]\n");
        fx.app("old", true, "purge: 'true'\n");
        fx.install("old");
        fx.record("old");
        let sx = fx.open();
        let plan = sx.plan_setup(&set(&["ripgrep"]), &set(&["old"])).unwrap();
        let steps: Vec<(String, Action)> = plan
            .steps
            .iter()
            .map(|s| (s.app.clone(), s.action))
            .collect();
        assert_eq!(
            steps,
            vec![
                ("old".into(), Action::Uninstall),
                ("old".into(), Action::Purge),
                ("rust".into(), Action::Install),
                ("ripgrep".into(), Action::Install),
            ]
        );
        assert_eq!(plan.steps[1].after, vec![0]);
        assert_eq!(
            plan.steps[3].after,
            vec![2],
            "ripgrep waits for rust (offset applied)"
        );
        assert_eq!(plan.enable, vec!["ripgrep", "rust"]);
        assert_eq!(plan.disable, vec!["old"]);
        // no purge chosen -> no purge step
        let plan = sx.plan_setup(&set(&["ripgrep"]), &set(&[])).unwrap();
        assert!(plan.steps.iter().all(|s| s.action != Action::Purge));
    }

    #[test]
    fn unchanged_selection_is_empty_plan() {
        let fx = Fx::new();
        fx.app("a", true, "");
        fx.install("a");
        let sx = fx.open();
        let plan = sx.plan_setup(&set(&["a"]), &set(&[])).unwrap();
        assert!(plan.is_empty(), "{plan:?}");
    }

    #[test]
    fn deselecting_a_dependency_keeps_it() {
        let fx = Fx::new();
        fx.app("rust", true, "");
        fx.app("ripgrep", true, "depends: [rust]\n");
        let sx = fx.open();
        let pv = sx.setup_preview(&set(&["ripgrep"])).unwrap();
        assert!(pv.to_disable.is_empty());
        assert_eq!(pv.auto_added, vec!["rust"]);
    }
}

#[cfg(test)]
mod reinstall_tests {
    use crate::plan::Action;
    use crate::source::Cmd;
    use crate::testutil::Fx;

    #[test]
    fn reinstall_uses_old_uninstall_then_new_install() {
        let fx = Fx::new();
        fx.app("a", true, "");
        let sx = fx.open();
        let old = "---\nschema: 1\nlabel: a\nenabled: true\ndescription: d\nexposes: [fx-a]\nsource: { type: script }\nversion: v\ninstall: old-install\nuninstall: old-uninstall\n---\n";
        let p = sx.plan_reinstall_after_replace("a", old).unwrap();
        assert_eq!(p.steps.len(), 2);
        assert_eq!(
            (p.steps[0].action, &p.steps[0].command),
            (Action::Uninstall, &Cmd::shell("old-uninstall"))
        );
        assert_eq!(
            (p.steps[1].action, &p.steps[1].command),
            (Action::Install, &Cmd::shell("true"))
        );
        assert_eq!(p.steps[1].after, vec![0]);
    }
}
