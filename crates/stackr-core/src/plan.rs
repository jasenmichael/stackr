//! Plans (§6.5): ordered steps built by core, confirmed and executed by frontends.

use crate::source::Cmd;
use serde::Serialize;

/// What a step does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Install,
    Update,
    Uninstall,
    Purge,
}

impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Action::Install => "install",
            Action::Update => "update",
            Action::Uninstall => "uninstall",
            Action::Purge => "purge",
        })
    }
}

/// One step.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub app: String,
    pub action: Action,
    pub command: Cmd,
    pub reason: String,
    /// Indices of earlier steps this one needs to have succeeded.
    pub after: Vec<usize>,
    /// Version an update is expected to reach, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_version: Option<String>,
}

/// A full plan.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Plan {
    /// Apps whose `enabled` line will be set to true before running steps.
    pub enable: Vec<String>,
    /// Apps whose `enabled` line will be set to false before running steps.
    pub disable: Vec<String>,
    pub steps: Vec<Step>,
    /// Human notes (auto-enabled deps, skipped apps…).
    pub notes: Vec<String>,
    /// Apps whose commands declare `sudo: true`.
    pub sudo_apps: Vec<String>,
}

impl Plan {
    /// Nothing to do at all.
    pub fn is_empty(&self) -> bool {
        self.enable.is_empty() && self.disable.is_empty() && self.steps.is_empty()
    }
}

/// Outcome of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StepStatus {
    Ok,
    Failed,
    Skipped,
}

/// Result of one executed step.
#[derive(Debug, Clone, Serialize)]
pub struct StepResult {
    pub app: String,
    pub action: Action,
    pub status: StepStatus,
    pub message: Option<String>,
    pub duration_ms: u64,
}

/// Result of executing a plan.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RunReport {
    pub results: Vec<StepResult>,
    pub log_file: Option<std::path::PathBuf>,
    /// PATH differs from the PATH stackr started with.
    pub path_changed: bool,
    pub enabled: Vec<String>,
    pub disabled: Vec<String>,
}

impl RunReport {
    pub fn count(&self, s: StepStatus) -> usize {
        self.results.iter().filter(|r| r.status == s).count()
    }
    pub fn any_failed(&self) -> bool {
        self.results.iter().any(|r| r.status != StepStatus::Ok)
    }
}
