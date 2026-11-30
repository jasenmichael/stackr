//! Stacks as the window shows them: `stackr stack list --json`, the dry-run preview of
//! `stack add` / `stack sync`, and the argv the Add form builds. Pure, no window.

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackRow {
    pub name: String,
    /// `core`, `path` or `git`.
    pub kind: String,
    pub source: String,
    pub git_ref: Option<String>,
    pub subdir: Option<String>,
    pub commit: Option<String>,
    pub apps: Vec<String>,
    pub synced_at: Option<String>,
    /// Core only: the embedded core app version.
    pub version: Option<String>,
}

impl StackRow {
    pub fn is_core(&self) -> bool {
        self.kind == "core"
    }
}

#[derive(Deserialize)]
struct RawList {
    #[serde(default)]
    core: Option<RawCore>,
    #[serde(default)]
    stacks: std::collections::BTreeMap<String, RawStack>,
}

#[derive(Deserialize)]
struct RawCore {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    apps: Vec<String>,
}

#[derive(Deserialize)]
struct RawStack {
    #[serde(default)]
    source: String,
    #[serde(default)]
    kind: String,
    #[serde(default, rename = "ref")]
    git_ref: Option<String>,
    #[serde(default)]
    subdir: Option<String>,
    #[serde(default)]
    commit: Option<String>,
    #[serde(default)]
    synced_at: Option<String>,
    #[serde(default)]
    apps: Vec<String>,
}

/// Parse `stackr stack list --json`. Core first, then external stacks by name.
pub fn parse_stacks(json: &str) -> Result<Vec<StackRow>> {
    let raw: RawList = serde_json::from_str(json).context("stackr stack list --json")?;
    let mut rows = Vec::new();
    if let Some(core) = raw.core {
        rows.push(StackRow {
            name: "core".into(),
            kind: "core".into(),
            source: "embedded in the stackr binary".into(),
            git_ref: None,
            subdir: None,
            commit: None,
            apps: core.apps,
            synced_at: None,
            version: core.version,
        });
    }
    for (name, s) in raw.stacks {
        rows.push(StackRow {
            name,
            kind: s.kind,
            source: s.source,
            git_ref: s.git_ref.filter(|r| !r.is_empty()),
            subdir: s.subdir.filter(|d| !d.is_empty()),
            commit: s.commit.filter(|c| !c.is_empty()),
            apps: s.apps,
            synced_at: s.synced_at,
            version: None,
        });
    }
    Ok(rows)
}

/// `2026-11-29T07:00:30.918Z` -> `2026-11-29 07:00 UTC`
pub fn short_time(ts: &str) -> String {
    let ts = ts.trim();
    match ts.split_once('T') {
        Some((date, time)) if time.len() >= 5 => format!("{date} {} UTC", &time[..5]),
        _ => ts.to_string(),
    }
}

/// Key/value lines for a stack card.
pub fn stack_lines(row: &StackRow) -> Vec<(String, String)> {
    let mut out = vec![("source".to_string(), row.source.clone())];
    if let Some(v) = &row.version {
        out.push(("version".into(), v.clone()));
    }
    if let Some(r) = &row.git_ref {
        out.push(("ref".into(), r.clone()));
    }
    if let Some(d) = &row.subdir {
        out.push(("subdir".into(), d.clone()));
    }
    if let Some(c) = &row.commit {
        out.push(("commit".into(), c.chars().take(12).collect()));
    }
    if let Some(t) = &row.synced_at {
        out.push(("synced".into(), short_time(t)));
    }
    out
}

#[derive(Deserialize)]
struct Preview {
    name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    entries: Vec<Entry>,
    #[serde(default)]
    collisions: Vec<Collision>,
    #[serde(default)]
    removed_upstream: Vec<String>,
    #[serde(default)]
    default: Vec<String>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    status: String,
    #[serde(default)]
    recipe_changed: bool,
}

#[derive(Deserialize)]
struct Collision {
    id: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    name: Option<String>,
}

/// Lines for the dry-run JSON of `stack add` / `stack sync` (one object per stack,
/// printed back to back). `None` when the text is not that shape.
pub fn preview_lines(text: &str) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    let stream = serde_json::Deserializer::from_str(text.trim()).into_iter::<serde_json::Value>();
    let mut any = false;
    for value in stream {
        let value = value.ok()?;
        value.get("entries")?;
        let p: Preview = serde_json::from_value(value).ok()?;
        any = true;
        lines.extend(one_preview(&p));
    }
    any.then_some(lines)
}

fn one_preview(p: &Preview) -> Vec<String> {
    let mut lines = vec![format!("stack {} from {}", p.name, p.source)];
    let pick = |status: &str| -> Vec<String> {
        p.entries
            .iter()
            .filter(|e| e.status == status)
            .map(|e| {
                if e.recipe_changed {
                    format!("{} (install recipe changed)", e.id)
                } else {
                    e.id.clone()
                }
            })
            .collect()
    };
    let new = pick("new");
    let changed = pick("changed");
    let unchanged = pick("unchanged").len();
    if !new.is_empty() {
        lines.push(format!("new, copied in disabled: {}", new.join(", ")));
    }
    if !changed.is_empty() {
        lines.push(format!("changed upstream: {}", changed.join(", ")));
    }
    if unchanged > 0 {
        lines.push(format!("unchanged: {unchanged}"));
    }
    if !p.collisions.is_empty() {
        let list: Vec<String> = p
            .collisions
            .iter()
            .map(|c| match &c.name {
                Some(n) => format!("{} (stack {n})", c.id),
                None => format!("{} ({})", c.id, c.owner),
            })
            .collect();
        lines.push(format!(
            "already in apps/: {}. Refused unless On conflict is keep or replace.",
            list.join(", ")
        ));
    }
    if !p.removed_upstream.is_empty() {
        lines.push(format!(
            "gone upstream, left in place: {}",
            p.removed_upstream.join(", ")
        ));
    }
    if !p.default.is_empty() {
        lines.push(format!("stack default: {}", p.default.join(", ")));
    }
    if new.is_empty() && changed.is_empty() && p.collisions.is_empty() {
        lines.push("Nothing to copy.".into());
    }
    lines
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EnableChoice {
    #[default]
    None,
    Default,
    All,
}

impl EnableChoice {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Default => "Stack default",
            Self::All => "All",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::None, Self::Default, Self::All]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Conflict {
    #[default]
    Refuse,
    Keep,
    Replace,
}

impl Conflict {
    pub fn label(self) -> &'static str {
        match self {
            Self::Refuse => "Refuse",
            Self::Keep => "Keep mine",
            Self::Replace => "Replace",
        }
    }

    pub fn arg(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Keep => "keep",
            Self::Replace => "replace",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Refuse, Self::Keep, Self::Replace]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddForm {
    pub source: String,
    pub git_ref: String,
    pub subdir: String,
    pub name: String,
    pub enable: EnableChoice,
    pub install: bool,
    pub conflict: Conflict,
}

/// A value that would be read as a flag is refused rather than passed on.
fn arg_value(text: &str) -> Option<Option<String>> {
    let t = text.trim();
    if t.is_empty() {
        Some(None)
    } else if t.starts_with('-') {
        None
    } else {
        Some(Some(t.to_string()))
    }
}

/// `stack add …` argv for the form, or why it cannot run yet.
pub fn add_args(form: &AddForm) -> Result<Vec<String>, &'static str> {
    let source = match arg_value(&form.source) {
        Some(Some(s)) => s,
        Some(None) => return Err("Enter a directory or git URL."),
        None => return Err("The source cannot start with '-'."),
    };
    let mut args = vec!["stack".to_string(), "add".to_string(), source];
    for (flag, text) in [
        ("--ref", &form.git_ref),
        ("--subdir", &form.subdir),
        ("--name", &form.name),
    ] {
        match arg_value(text) {
            Some(Some(v)) => {
                args.push(flag.to_string());
                args.push(v);
            }
            Some(None) => {}
            None => return Err("Ref, subdir, and name cannot start with '-'."),
        }
    }
    match form.enable {
        EnableChoice::None => {}
        EnableChoice::Default => args.extend(["--enable".into(), "default".into()]),
        EnableChoice::All => args.extend(["--enable".into(), "all".into()]),
    }
    if form.install && form.enable != EnableChoice::None {
        args.push("--install".into());
    }
    if form.conflict != Conflict::Refuse {
        args.extend(["--on-conflict".into(), form.conflict.arg().into()]);
    }
    args.push("--yes".into());
    Ok(args)
}

/// Which stack owns an app id: core, an external stack, or none (a user app).
pub fn owner_of<'a>(stacks: &'a [StackRow], id: &str) -> Option<&'a str> {
    stacks
        .iter()
        .find(|s| s.apps.iter().any(|a| a == id))
        .map(|s| s.name.as_str())
}

/// The Apps page stack filter.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StackFilter {
    #[default]
    All,
    /// Apps owned by this stack (`core` included).
    Stack(String),
    /// Apps no stack owns: files the user wrote or copied in.
    User,
}

impl StackFilter {
    pub fn matches(&self, stacks: &[StackRow], id: &str) -> bool {
        match self {
            Self::All => true,
            Self::Stack(name) => owner_of(stacks, id) == Some(name.as_str()),
            Self::User => owner_of(stacks, id).is_none(),
        }
    }
}

/// The dry run of `stack add` only previews the copy. Say what `--enable` / `--install`
/// do after it, so the plan on screen is the whole run.
pub fn add_followup(args: &[String]) -> Option<String> {
    if args.first().map(String::as_str) != Some("stack")
        || args.get(1).map(String::as_str) != Some("add")
    {
        return None;
    }
    let enable = args
        .iter()
        .position(|a| a == "--enable")
        .and_then(|i| args.get(i + 1))?;
    let which = match enable.as_str() {
        "default" => "the stack default apps".to_string(),
        "all" => "every app in the stack".to_string(),
        ids => ids.to_string(),
    };
    Some(if args.iter().any(|a| a == "--install") {
        format!("then: enable {which} and their dependencies, and install them")
    } else {
        format!("then: enable {which} and their dependencies (no install)")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{
      "core": {"version": "0.1.0", "apps": ["age", "bun"]},
      "stacks": {
        "zeta": {"source": "https://example.test/z.git", "kind": "git", "ref": "v2",
                 "subdir": "stacks/dev", "commit": "3f2c0123456789abcdef",
                 "added_at": "2026-11-28T18:00:00Z", "synced_at": "2026-11-29T07:00:30.9Z",
                 "apps": ["zz"]},
        "alpha": {"source": "/srv/stack", "kind": "path", "apps": []}
      }
    }"#;

    #[test]
    fn list_puts_core_first_then_names() {
        let rows = parse_stacks(LIST).unwrap();
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["core", "alpha", "zeta"]);
        assert!(rows[0].is_core());
        assert_eq!(rows[0].apps.len(), 2);
        let z = &rows[2];
        assert_eq!(z.git_ref.as_deref(), Some("v2"));
        let lines = stack_lines(z);
        assert!(lines.contains(&("commit".into(), "3f2c01234567".into())));
        assert!(lines.contains(&("synced".into(), "2026-11-29 07:00 UTC".into())));
        assert!(parse_stacks("nope").is_err());
    }

    #[test]
    fn preview_names_new_changed_and_collisions() {
        let text = r#"{"name":"second","source":"/s","commit":null,
          "entries":[{"id":"a","status":"new","enabled":null},
                     {"id":"b","status":"changed","recipe_changed":true,"enabled":true},
                     {"id":"c","status":"unchanged","enabled":false}],
          "collisions":[{"id":"jq","owner":"core"},{"id":"x","owner":"stack","name":"other"}],
          "removed_upstream":["old"],"default":["a"]}
        {"name":"two","source":"/t","entries":[{"id":"d","status":"unchanged"}],
          "collisions":[],"removed_upstream":[],"default":[]}"#;
        let lines = preview_lines(text).unwrap();
        assert_eq!(lines[0], "stack second from /s");
        assert!(lines.contains(&"new, copied in disabled: a".to_string()));
        assert!(lines.contains(&"changed upstream: b (install recipe changed)".to_string()));
        assert!(lines.contains(&"unchanged: 1".to_string()));
        assert!(
            lines
                .iter()
                .any(|l| l.contains("jq (core), x (stack other)"))
        );
        assert!(lines.contains(&"gone upstream, left in place: old".to_string()));
        assert!(lines.contains(&"stack two from /t".to_string()));
        assert_eq!(lines.last().map(String::as_str), Some("Nothing to copy."));
        assert!(preview_lines(r#"{"enable":[],"steps":[]}"#).is_none());
        assert!(preview_lines("would stop tracking 'x'").is_none());
    }

    #[test]
    fn add_form_builds_argv() {
        let mut form = AddForm::default();
        assert!(add_args(&form).is_err());
        form.source = "  https://example.test/r.git ".into();
        assert_eq!(
            add_args(&form).unwrap(),
            ["stack", "add", "https://example.test/r.git", "--yes"]
        );
        form.git_ref = "v2".into();
        form.subdir = "stacks/dev".into();
        form.enable = EnableChoice::Default;
        form.install = true;
        form.conflict = Conflict::Keep;
        assert_eq!(
            add_args(&form).unwrap(),
            [
                "stack",
                "add",
                "https://example.test/r.git",
                "--ref",
                "v2",
                "--subdir",
                "stacks/dev",
                "--enable",
                "default",
                "--install",
                "--on-conflict",
                "keep",
                "--yes"
            ]
        );
        form.enable = EnableChoice::None;
        assert!(!add_args(&form).unwrap().contains(&"--install".to_string()));
        form.name = "--evil".into();
        assert!(add_args(&form).is_err());
        form.name.clear();
        form.source = "-x".into();
        assert!(add_args(&form).is_err());
    }

    #[test]
    fn followup_describes_enable_and_install() {
        let a = |s: &str| -> Vec<String> { s.split(' ').map(str::to_string).collect() };
        assert_eq!(add_followup(&a("stack add /s --yes")), None);
        assert_eq!(
            add_followup(&a("stack add /s --enable default --install --yes")).as_deref(),
            Some("then: enable the stack default apps and their dependencies, and install them")
        );
        assert_eq!(
            add_followup(&a("stack add /s --enable all --yes")).as_deref(),
            Some("then: enable every app in the stack and their dependencies (no install)")
        );
        assert_eq!(add_followup(&a("stack sync --enable all")), None);
    }

    #[test]
    fn stack_filter_uses_ownership() {
        let rows = parse_stacks(LIST).unwrap();
        assert_eq!(owner_of(&rows, "bun"), Some("core"));
        assert_eq!(owner_of(&rows, "zz"), Some("zeta"));
        assert_eq!(owner_of(&rows, "mine"), None);
        assert!(StackFilter::All.matches(&rows, "mine"));
        assert!(StackFilter::Stack("core".into()).matches(&rows, "age"));
        assert!(!StackFilter::Stack("core".into()).matches(&rows, "zz"));
        assert!(StackFilter::User.matches(&rows, "mine"));
        assert!(!StackFilter::User.matches(&rows, "age"));
    }

    #[test]
    fn short_time_keeps_minutes() {
        assert_eq!(short_time("2026-11-29T07:00:30Z"), "2026-11-29 07:00 UTC");
        assert_eq!(short_time("yesterday"), "yesterday");
    }
}
