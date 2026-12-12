//! The setup page: SPEC §7.1 in a window. Pick the apps that should be enabled, see the
//! diff, choose purges for apps that will be uninstalled, then run
//! `stackr setup --apps … [--purge …] --yes` after its dry-run plan. Pure, no window.

use crate::present::AppRow;
use std::collections::BTreeSet;

/// Apps setup offers: valid and for this platform (`setup_candidates` in core).
pub fn is_candidate(row: &AppRow) -> bool {
    row.valid && row.platform_ok
}

/// Candidates grouped by category (`other` when unset), categories and ids sorted.
pub fn groups(rows: &[AppRow]) -> Vec<(String, Vec<&AppRow>)> {
    let mut out: Vec<(String, Vec<&AppRow>)> = Vec::new();
    let mut cands: Vec<&AppRow> = rows.iter().filter(|r| is_candidate(r)).collect();
    let cat = |r: &AppRow| {
        r.category
            .clone()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| "other".into())
    };
    cands.sort_by(|a, b| cat(a).cmp(&cat(b)).then_with(|| a.id.cmp(&b.id)));
    for row in cands {
        let c = cat(row);
        match out.last_mut() {
            Some((name, list)) if *name == c => list.push(row),
            _ => out.push((c, vec![row])),
        }
    }
    out
}

/// What the selection is now: the enabled candidates.
pub fn current_selection(rows: &[AppRow]) -> BTreeSet<String> {
    rows.iter()
        .filter(|r| is_candidate(r) && r.enabled)
        .map(|r| r.id.clone())
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupDiff {
    /// Selected and not enabled yet. Dependencies are added by the CLI's plan.
    pub enable: Vec<String>,
    /// Enabled and no longer selected.
    pub disable: Vec<String>,
    /// Of `disable`, the ones installed now: they will be uninstalled and can be purged.
    pub uninstall: Vec<String>,
}

impl SetupDiff {
    pub fn is_empty(&self) -> bool {
        self.enable.is_empty() && self.disable.is_empty()
    }
}

pub fn diff(rows: &[AppRow], selection: &BTreeSet<String>) -> SetupDiff {
    let mut d = SetupDiff::default();
    for row in rows.iter().filter(|r| is_candidate(r)) {
        let selected = selection.contains(&row.id);
        if selected && !row.enabled {
            d.enable.push(row.id.clone());
        } else if !selected && row.enabled {
            d.disable.push(row.id.clone());
            if row.installed {
                d.uninstall.push(row.id.clone());
            }
        }
    }
    d.enable.sort();
    d.disable.sort();
    d.uninstall.sort();
    d
}

/// `setup --apps a,b --purge c --yes`. Purges outside the uninstall list are dropped.
pub fn setup_args(
    selection: &BTreeSet<String>,
    purge: &BTreeSet<String>,
    d: &SetupDiff,
) -> Vec<String> {
    let apps: Vec<&str> = selection.iter().map(String::as_str).collect();
    let mut args = vec!["setup".to_string(), "--apps".to_string(), apps.join(",")];
    let purges: Vec<&str> = purge
        .iter()
        .filter(|id| d.uninstall.contains(id))
        .map(String::as_str)
        .collect();
    if !purges.is_empty() {
        args.push("--purge".into());
        args.push(purges.join(","));
    }
    args.push("--yes".into());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, cat: Option<&str>, enabled: bool, installed: bool) -> AppRow {
        AppRow {
            id: id.into(),
            label: id.into(),
            description: String::new(),
            category: cat.map(str::to_string),
            version: None,
            pin: None,
            latest: None,
            enabled,
            installed,
            installed_by_stackr: installed,
            how: None,
            owner: None,
            override_label: None,
            platform_ok: true,
            valid: true,
            errors: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn rows() -> Vec<AppRow> {
        let mut bad = row("bad", Some("cli"), true, false);
        bad.valid = false;
        let mut mac = row("mac", None, false, false);
        mac.platform_ok = false;
        vec![
            row("jq", Some("cli"), true, true),
            row("fd", Some("cli"), false, false),
            row("node", Some("runtime"), true, false),
            row("misc", None, false, false),
            bad,
            mac,
        ]
    }

    #[test]
    fn groups_skip_invalid_and_other_platform() {
        let rows = rows();
        let g = groups(&rows);
        let names: Vec<(&str, Vec<&str>)> = g
            .iter()
            .map(|(c, l)| (c.as_str(), l.iter().map(|r| r.id.as_str()).collect()))
            .collect();
        assert_eq!(
            names,
            [
                ("cli", vec!["fd", "jq"]),
                ("other", vec!["misc"]),
                ("runtime", vec!["node"])
            ]
        );
        assert_eq!(
            current_selection(&rows),
            BTreeSet::from(["jq".to_string(), "node".to_string()])
        );
    }

    #[test]
    fn diff_and_args() {
        let rows = rows();
        let mut sel = current_selection(&rows);
        assert!(diff(&rows, &sel).is_empty());
        sel.remove("jq");
        sel.remove("node");
        sel.insert("fd".into());
        let d = diff(&rows, &sel);
        assert_eq!(d.enable, ["fd"]);
        assert_eq!(d.disable, ["jq", "node"]);
        assert_eq!(d.uninstall, ["jq"]);
        let purge = BTreeSet::from(["jq".to_string(), "node".to_string()]);
        assert_eq!(
            setup_args(&sel, &purge, &d),
            ["setup", "--apps", "fd", "--purge", "jq", "--yes"]
        );
        assert_eq!(
            setup_args(&BTreeSet::new(), &BTreeSet::new(), &d),
            ["setup", "--apps", "", "--yes"]
        );
    }
}
