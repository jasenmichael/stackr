//! Agent skills (§11.2). Content lives in the repo `skills/` tree and is managed
//! via `npx skills` + `stackr.yml` `skills:` (change 0024). Not embedded in the binary.

use crate::error::{Error, Result};
use crate::probe;
use crate::settings::{self, Settings};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Bundled stackr skill package names (repo `skills/<name>/`).
pub const BUNDLED_NAMES: &[&str] = &[
    "stackr-app-improve",
    "stackr-create-issue",
    "stackr-migrate-apps",
    "stackr-new-app",
    "stackr-troubleshoot",
];

/// Default `npx skills add` package for stackr's own skills (GitHub owner/repo).
pub const DEFAULT_STACKR_PACKAGE: &str = "jasenmichael/stackr";

/// Names of stackr's own skills (stable list for docs/CLI).
pub fn names() -> Vec<String> {
    BUNDLED_NAMES.iter().map(|s| (*s).to_string()).collect()
}

/// Default Claude Code destination: `~/.claude/skills`.
pub fn default_target(home: &Path) -> PathBuf {
    home.join(".claude").join("skills")
}

/// Agents / Cursor shared skills dir: `~/.agents/skills` (same place `npx skills` uses).
pub fn agents_target(home: &Path) -> PathBuf {
    home.join(".agents").join("skills")
}

/// True when both `node` and `npx` resolve on `path`.
pub fn node_available(path: &str) -> bool {
    probe::which_in("node", path).is_some() && probe::which_in("npx", path).is_some()
}

/// A skills management operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillsOp {
    /// Reconcile config packages → installed + agent dirs.
    Sync,
    /// Add one package to config and install it.
    Add(String),
    /// Remove one package from config and uninstall it.
    Remove(String),
    /// Update all (or named) skills via npx.
    Update(Vec<String>),
    /// List only (no writes); plan is empty.
    List,
}

/// One shell command the frontend should run (core does not spawn).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillsCmd {
    pub argv: Vec<String>,
    pub reason: String,
}

/// Plan returned to CLI/UI/MCP. Core does not execute or prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillsPlan {
    /// Node/npx missing — frontend should offer `stackr install node` (or exit 2).
    pub need_node: bool,
    pub commands: Vec<SkillsCmd>,
    /// When set, write this full file to `stackr.yml` before/after commands as noted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stackr_yml: Option<SkillsConfigWrite>,
    pub notes: Vec<String>,
}

/// Surgical config write for `skills:`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillsConfigWrite {
    pub path: PathBuf,
    pub text: String,
    pub reason: String,
}

/// Build a skills plan from current settings and PATH.
pub fn plan(
    op: SkillsOp,
    settings: &Settings,
    stackr_yml_path: &Path,
    stackr_yml_text: &str,
    path_env: &str,
) -> SkillsPlan {
    let need_node = !node_available(path_env);
    let mut notes = Vec::new();
    let mut commands = Vec::new();
    let mut yml = None;

    match &op {
        SkillsOp::List => {
            notes.push("list is read-only; run `npx skills list` when Node is available".into());
        }
        SkillsOp::Sync => {
            let packages = if settings.skills.is_empty() {
                notes.push(format!(
                    "skills: empty — offering default package {DEFAULT_STACKR_PACKAGE}"
                ));
                vec![DEFAULT_STACKR_PACKAGE.to_string()]
            } else {
                settings.skills.clone()
            };
            if settings.skills.is_empty() {
                yml = Some(SkillsConfigWrite {
                    path: stackr_yml_path.to_path_buf(),
                    text: settings::set_skills_yaml(stackr_yml_text, &packages),
                    reason: "record default stackr skills package in stackr.yml".into(),
                });
            }
            for pkg in &packages {
                commands.push(npx_add(pkg));
            }
            commands.push(npx_sync());
        }
        SkillsOp::Add(pkg) => {
            let pkg = pkg.trim();
            if pkg.is_empty() {
                notes.push("empty package name".into());
            } else {
                let text = settings::add_skill_yaml(stackr_yml_text, pkg);
                if text != stackr_yml_text {
                    yml = Some(SkillsConfigWrite {
                        path: stackr_yml_path.to_path_buf(),
                        text,
                        reason: format!("add {pkg} to skills:"),
                    });
                } else {
                    notes.push(format!("{pkg} already in skills:"));
                }
                commands.push(npx_add(pkg));
                commands.push(npx_sync());
            }
        }
        SkillsOp::Remove(pkg) => {
            let pkg = pkg.trim();
            let text = settings::remove_skill_yaml(stackr_yml_text, pkg);
            if text != stackr_yml_text {
                yml = Some(SkillsConfigWrite {
                    path: stackr_yml_path.to_path_buf(),
                    text,
                    reason: format!("remove {pkg} from skills:"),
                });
            } else {
                notes.push(format!("{pkg} not in skills:"));
            }
            commands.push(SkillsCmd {
                argv: vec![
                    "npx".into(),
                    "--yes".into(),
                    "skills".into(),
                    "remove".into(),
                    pkg.into(),
                    "-y".into(),
                ],
                reason: format!("remove skill package {pkg}"),
            });
            commands.push(npx_sync());
        }
        SkillsOp::Update(names) => {
            let mut argv = vec![
                "npx".into(),
                "--yes".into(),
                "skills".into(),
                "update".into(),
                "-g".into(),
                "-y".into(),
            ];
            argv.extend(names.iter().cloned());
            commands.push(SkillsCmd {
                argv,
                reason: "update installed skills".into(),
            });
            commands.push(npx_sync());
        }
    }

    if need_node && !commands.is_empty() {
        notes.insert(
            0,
            "node/npx not on PATH — install Node (stackr install node) before these commands"
                .into(),
        );
    }

    SkillsPlan {
        need_node,
        commands,
        stackr_yml: yml,
        notes,
    }
}

fn npx_add(pkg: &str) -> SkillsCmd {
    SkillsCmd {
        argv: vec![
            "npx".into(),
            "--yes".into(),
            "skills".into(),
            "add".into(),
            pkg.into(),
            "-g".into(),
            "-y".into(),
        ],
        reason: format!("add skill package {pkg}"),
    }
}

fn npx_sync() -> SkillsCmd {
    SkillsCmd {
        argv: vec![
            "npx".into(),
            "--yes".into(),
            "skills".into(),
            "sync".into(),
            "-y".into(),
        ],
        reason: "sync skills into agent directories".into(),
    }
}

/// Former embed copy API. Prefer [`plan`] + frontend execution.
pub fn install(_target: &Path) -> Result<Vec<PathBuf>> {
    Err(Error::Other(
        "skills are no longer embedded in the stackr binary; use `stackr skills sync` \
         (writes stackr.yml skills: and runs npx skills)"
            .into(),
    ))
}

/// Former dual-home embed install. See [`install`].
pub fn install_defaults(_home: &Path) -> Result<Vec<PathBuf>> {
    install(Path::new(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_list_the_five_stackr_skills() {
        assert_eq!(
            names(),
            vec![
                "stackr-app-improve",
                "stackr-create-issue",
                "stackr-migrate-apps",
                "stackr-new-app",
                "stackr-troubleshoot"
            ]
        );
    }

    #[test]
    fn install_no_longer_embeds_files() {
        let t = tempfile::tempdir().unwrap();
        let err = install(t.path()).unwrap_err().to_string();
        assert!(err.contains("no longer embedded"), "unexpected error: {err}");
        assert!(!t.path().join("stackr-new-app/SKILL.md").exists());
    }

    #[test]
    fn sync_with_empty_config_offers_default_package() {
        let yml = tempfile::NamedTempFile::new().unwrap();
        let plan = plan(
            SkillsOp::Sync,
            &Settings::default(),
            yml.path(),
            "",
            "", // no PATH → need_node
        );
        assert!(plan.need_node);
        assert!(plan.stackr_yml.is_some());
        assert!(
            plan.commands
                .iter()
                .any(|c| c.argv.windows(2).any(|w| w == ["add", DEFAULT_STACKR_PACKAGE]))
        );
        assert!(plan.commands.iter().any(|c| c.argv.contains(&"sync".into())));
    }

    #[test]
    fn add_updates_config_and_queues_npx() {
        let yml = tempfile::NamedTempFile::new().unwrap();
        let plan = plan(
            SkillsOp::Add("vercel-labs/agent-skills".into()),
            &Settings::default(),
            yml.path(),
            "shell: bash\n",
            "/usr/bin", // may or may not have node; commands still planned
        );
        let write = plan.stackr_yml.expect("config write");
        assert!(write.text.contains("vercel-labs/agent-skills"));
        assert!(write.text.contains("shell: bash"));
        assert!(
            plan.commands
                .iter()
                .any(|c| c.argv.windows(2).any(|w| w == ["add", "vercel-labs/agent-skills"]))
        );
    }

    #[test]
    fn remove_drops_from_config() {
        let yml = tempfile::NamedTempFile::new().unwrap();
        let text = "skills:\n  - jasenmichael/stackr\n";
        let plan = plan(
            SkillsOp::Remove("jasenmichael/stackr".into()),
            &Settings {
                skills: vec!["jasenmichael/stackr".into()],
                ..Settings::default()
            },
            yml.path(),
            text,
            "/usr/bin",
        );
        let write = plan.stackr_yml.expect("config write");
        let s = Settings::parse(&write.text).unwrap();
        assert!(s.skills.is_empty());
    }
}
