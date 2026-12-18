//! Pure view of `stackr` CLI output. No window, no process.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRow {
    pub id: String,
    pub label: String,
    pub description: String,
    pub category: Option<String>,
    pub version: Option<String>,
    pub pin: Option<String>,
    pub latest: Option<String>,
    pub enabled: bool,
    pub installed: bool,
    pub installed_by_stackr: bool,
    pub how: Option<String>,
    pub owner: Option<String>,
    /// Human label for `override` from list/info JSON, when set.
    pub override_label: Option<String>,
    pub platform_ok: bool,
    pub valid: bool,
    pub errors: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Deserialize)]
struct RawOwner {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    package: Option<String>,
    #[serde(rename = "ref", default)]
    reference: Option<String>,
}

#[derive(Deserialize)]
struct RawOverride {
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Deserialize)]
struct RawStatus {
    id: String,
    label: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: Option<String>,
    version: Option<String>,
    #[serde(default)]
    pin: Option<String>,
    #[serde(default)]
    latest: Option<String>,
    enabled: bool,
    installed: bool,
    #[serde(default)]
    installed_by_stackr: bool,
    #[serde(default)]
    how: Option<String>,
    #[serde(default)]
    owner: Option<RawOwner>,
    #[serde(rename = "override", default)]
    override_config: Option<RawOverride>,
    #[serde(default = "default_true")]
    platform_ok: bool,
    #[serde(default = "default_true")]
    valid: bool,
    #[serde(default)]
    errors: Vec<String>,
    #[serde(default)]
    notes: Vec<String>,
}

fn owner_label(owner: Option<RawOwner>) -> Option<String> {
    let owner = owner?;
    let provider = owner.provider.unwrap_or_default();
    let package = owner.package.unwrap_or_default();
    if provider.is_empty() && package.is_empty() {
        return None;
    }
    let base = [provider.as_str(), package.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    match owner.reference.filter(|r| !r.is_empty()) {
        Some(r) => Some(format!("{base}@{r}")),
        None => Some(base),
    }
}

fn override_label(ov: Option<RawOverride>) -> Option<String> {
    let ov = ov?;
    let mode = ov.mode?.to_ascii_lowercase();
    if mode.is_empty() {
        return None;
    }
    let detail = if mode == "provider" {
        ov.provider.filter(|s| !s.is_empty())
    } else {
        ov.path.filter(|s| !s.is_empty())
    };
    Some(match detail {
        Some(d) => format!("{mode} ({d})"),
        None => mode,
    })
}

fn default_true() -> bool {
    true
}

/// Parse `stackr list --json`.
pub fn parse_list(json: &str) -> Result<Vec<AppRow>> {
    let raw: Vec<RawStatus> = serde_json::from_str(json).context("stackr list --json")?;
    Ok(raw
        .into_iter()
        .map(|r| AppRow {
            id: r.id,
            label: r.label,
            description: r.description,
            category: r.category,
            version: r.version,
            pin: r.pin,
            latest: r.latest,
            enabled: r.enabled,
            installed: r.installed,
            installed_by_stackr: r.installed_by_stackr,
            how: r.how.filter(|s| !s.is_empty()),
            owner: owner_label(r.owner),
            override_label: override_label(r.override_config),
            platform_ok: r.platform_ok,
            valid: r.valid,
            errors: r.errors,
            notes: r.notes,
        })
        .collect())
}

/// `sudo needed: <id>` on its own line. Anything else is ordinary output.
pub fn sudo_needed(line: &str) -> Option<&str> {
    let id = line.trim().strip_prefix("sudo needed: ")?.trim();
    if id.is_empty() { None } else { Some(id) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Installed,
    Enabled,
    Off,
    Updates,
    Pinned,
}

impl StatusFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Installed => "Installed",
            Self::Enabled => "Enabled",
            Self::Off => "Off",
            Self::Updates => "Updates",
            Self::Pinned => "Pinned",
        }
    }

    pub fn all() -> [Self; 6] {
        [
            Self::All,
            Self::Installed,
            Self::Enabled,
            Self::Off,
            Self::Updates,
            Self::Pinned,
        ]
    }

    fn matches(self, row: &AppRow) -> bool {
        match self {
            Self::All => true,
            Self::Installed => row.installed,
            Self::Enabled => row.enabled,
            Self::Off => !row.enabled,
            Self::Updates => update_available(row),
            Self::Pinned => has_pin(row),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Status,
    Version,
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Status => "Status",
            Self::Version => "Version",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Name, Self::Status, Self::Version]
    }
}

pub fn filter_rows<'a>(rows: &'a [AppRow], query: &str) -> Vec<&'a AppRow> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return rows.iter().collect();
    }
    rows.iter()
        .filter(|r| {
            r.id.to_ascii_lowercase().contains(&q)
                || r.label.to_ascii_lowercase().contains(&q)
                || r.description.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// Search, status filter, optional category, then sort.
/// Installed rows come first for status. Version sort puts a missing version last.
/// `category` of `None` keeps every category.
pub fn view_rows<'a>(
    rows: &'a [AppRow],
    query: &str,
    filter: StatusFilter,
    sort: SortKey,
    category: Option<&str>,
) -> Vec<&'a AppRow> {
    let mut out: Vec<_> = filter_rows(rows, query)
        .into_iter()
        .filter(|r| filter.matches(r))
        .filter(|r| match category {
            Some(c) => r.category.as_deref() == Some(c),
            None => true,
        })
        .collect();
    out.sort_by(|a, b| cmp_rows(a, b, sort));
    out
}

/// Distinct categories, sorted.
pub fn categories(rows: &[AppRow]) -> Vec<String> {
    let mut cats: Vec<String> = rows.iter().filter_map(|r| r.category.clone()).collect();
    cats.sort();
    cats.dedup();
    cats
}

fn cmp_rows(a: &AppRow, b: &AppRow, sort: SortKey) -> Ordering {
    let name = |r: &AppRow| r.label.to_ascii_lowercase();
    let by_name = || name(a).cmp(&name(b)).then(a.id.cmp(&b.id));
    match sort {
        SortKey::Name => by_name(),
        SortKey::Status => status_rank(a).cmp(&status_rank(b)).then_with(by_name),
        SortKey::Version => match (a.version.as_deref(), b.version.as_deref()) {
            (None, None) => by_name(),
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(av), Some(bv)) => av.cmp(bv).then_with(by_name),
        },
    }
}

/// Installed, then enabled-but-not-installed, then off.
fn status_rank(row: &AppRow) -> u8 {
    if row.installed {
        0
    } else if row.enabled {
        1
    } else {
        2
    }
}

/// First validation error, or a plain label when the file is invalid and the list is empty.
pub fn card_error(row: &AppRow) -> Option<String> {
    if row.valid {
        return None;
    }
    let first = row.errors.iter().map(|e| e.trim()).find(|e| !e.is_empty());
    Some(match first {
        Some(e) => one_line(e, 120),
        None => "invalid app file".into(),
    })
}

/// Shown when the app file does not apply to this OS.
pub fn platform_note(row: &AppRow) -> Option<&'static str> {
    if row.platform_ok {
        None
    } else {
        Some("not this platform")
    }
}

/// One app `stackr install <id>` can take: enabled, valid, and not installed.
pub fn can_install(row: &AppRow) -> bool {
    row.enabled && row.valid && !row.installed
}

/// Enabled, valid apps that are not installed. `stackr install` with no ids targets these.
pub fn missing_count(rows: &[AppRow]) -> usize {
    rows.iter().filter(|r| can_install(r)).count()
}

/// Enabled apps that are not installed, and any invalid app file.
pub fn attention(rows: &[AppRow]) -> Vec<&AppRow> {
    rows.iter()
        .filter(|r| !r.valid || (r.enabled && !r.installed))
        .collect()
}

pub fn detail_lines(row: &AppRow) -> Vec<(String, String)> {
    let dash = |o: &Option<String>| o.clone().unwrap_or_else(|| "—".into());
    let mut lines = vec![
        ("id".into(), row.id.clone()),
        (
            "description".into(),
            if row.description.is_empty() {
                "—".into()
            } else {
                row.description.clone()
            },
        ),
        ("enabled".into(), yes_no(row.enabled)),
        ("installed".into(), yes_no(row.installed)),
        ("by stackr".into(), yes_no(row.installed_by_stackr)),
        ("how".into(), dash(&row.how)),
        ("owner".into(), dash(&row.owner)),
        ("override".into(), dash(&row.override_label)),
        ("version".into(), dash(&row.version)),
        ("pin".into(), dash(&row.pin)),
        ("latest".into(), dash(&row.latest)),
        (
            "category".into(),
            row.category.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            "platform".into(),
            if row.platform_ok {
                "ok".into()
            } else {
                "not this platform".into()
            },
        ),
        ("valid".into(), yes_no(row.valid)),
    ];
    if !row.errors.is_empty() {
        lines.push(("errors".into(), row.errors.join("; ")));
    }
    if !row.notes.is_empty() {
        lines.push(("notes".into(), row.notes.join("; ")));
    }
    lines
}

fn yes_no(b: bool) -> String {
    if b { "yes".into() } else { "no".into() }
}

/// One recipe service from `stackr info` (for user-config override rows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoService {
    pub id: String,
    pub label: String,
    pub port: Option<u16>,
    pub url: Option<String>,
}

/// Config from `stackr info <id> --json`. Commands are the resolved ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    pub file: String,
    pub source: String,
    pub depends: String,
    pub exposes: String,
    pub services: String,
    pub service_list: Vec<InfoService>,
    pub sudo: bool,
    pub install: Option<String>,
    pub update: Option<String>,
    pub uninstall: Option<String>,
    pub purge: Option<String>,
    pub pre_install: Option<String>,
    pub setup: Option<String>,
    pub post_install: Option<String>,
    pub env: Option<String>,
}

pub fn parse_info(json: &str) -> Result<AppInfo> {
    let v: serde_json::Value = serde_json::from_str(json).context("stackr info --json")?;
    let fm = &v["frontmatter"];
    let resolved = &v["resolved"];
    let env = fm["env"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .filter(|s| !s.is_empty());
    let service_list = parse_info_services(&fm["services"]);
    Ok(AppInfo {
        file: v["file"].as_str().unwrap_or("").to_string(),
        source: source_label(&fm["source"]),
        depends: join_strings(&fm["depends"]),
        exposes: format_exposes_json(&fm["exposes"]),
        services: format_services(&service_list),
        service_list,
        sudo: fm["sudo"].as_bool().unwrap_or(false),
        install: cmd_text(&resolved["install"]),
        update: cmd_text(&resolved["update"]),
        uninstall: cmd_text(&resolved["uninstall"]),
        purge: cmd_text(&resolved["purge"]),
        pre_install: fm["pre_install"].as_str().map(|s| s.to_string()),
        setup: fm["setup"].as_str().map(|s| s.to_string()),
        post_install: fm["post_install"].as_str().map(|s| s.to_string()),
        env,
    })
}

fn parse_info_services(v: &serde_json::Value) -> Vec<InfoService> {
    let Some(arr) = v.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|s| {
            let id = s["id"].as_str()?.to_string();
            let label = s["label"].as_str().unwrap_or(&id).to_string();
            Some(InfoService {
                id,
                label,
                port: s["port"].as_u64().map(|p| p as u16),
                url: s["url"].as_str().map(str::to_string),
            })
        })
        .collect()
}

fn format_services(list: &[InfoService]) -> String {
    list.iter()
        .map(|s| match s.port {
            Some(p) => format!("{} (:{p})", s.label),
            None => s.label.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// In-window draft of `config/apps/<id>.yml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserConfigDraft {
    pub cwd: String,
    pub env_rows: Vec<(String, String)>,
    pub services: Vec<UserSvcDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserSvcDraft {
    pub id: String,
    pub label: String,
    pub port: String,
    pub url: String,
    pub cwd: String,
    pub recipe_port: Option<u16>,
    pub recipe_url: Option<String>,
}

/// Which user-config cell receives keystrokes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserFocus {
    Cwd,
    EnvKey(usize),
    EnvVal(usize),
    SvcPort(usize),
    SvcUrl(usize),
    SvcCwd(usize),
}

pub fn empty_user_config_draft(services: &[InfoService]) -> UserConfigDraft {
    UserConfigDraft {
        cwd: String::new(),
        env_rows: vec![(String::new(), String::new())],
        services: services
            .iter()
            .map(|s| UserSvcDraft {
                id: s.id.clone(),
                label: s.label.clone(),
                port: String::new(),
                url: String::new(),
                cwd: String::new(),
                recipe_port: s.port,
                recipe_url: s.url.clone(),
            })
            .collect(),
    }
}

/// Load allowlisted user config into a draft, seeded by recipe services.
pub fn load_user_config_draft(root: &Path, id: &str, services: &[InfoService]) -> UserConfigDraft {
    let mut draft = empty_user_config_draft(services);
    let path = root.join("config").join("apps").join(format!("{id}.yml"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return draft;
    };
    let mut mode = "root";
    let mut cur_id: Option<String> = None;
    let mut cur_port = String::new();
    let mut cur_url = String::new();
    let mut cur_cwd = String::new();
    let flush = |draft: &mut UserConfigDraft,
                 cur_id: &mut Option<String>,
                 cur_port: &mut String,
                 cur_url: &mut String,
                 cur_cwd: &mut String| {
        if let Some(id) = cur_id.take() {
            if let Some(row) = draft.services.iter_mut().find(|s| s.id == id) {
                row.port = std::mem::take(cur_port);
                row.url = std::mem::take(cur_url);
                row.cwd = std::mem::take(cur_cwd);
            }
        } else {
            cur_port.clear();
            cur_url.clear();
            cur_cwd.clear();
        }
    };
    for raw in text.lines() {
        let trimmed = raw.split('#').next().unwrap_or("").trim_end();
        let indent = trimmed.len() - trimmed.trim_start().len();
        let line = trimmed.trim();
        if line.is_empty() {
            continue;
        }
        if indent == 0 {
            flush(
                &mut draft,
                &mut cur_id,
                &mut cur_port,
                &mut cur_url,
                &mut cur_cwd,
            );
            mode = "root";
            if let Some(rest) = line.strip_prefix("cwd:") {
                draft.cwd = unquote_yaml(rest.trim());
            } else if line == "service_env:" {
                mode = "env";
                draft.env_rows.clear();
            } else if line == "services:" {
                mode = "services";
            }
            continue;
        }
        if mode == "env" && indent >= 2 {
            if let Some((k, v)) = line.split_once(':') {
                draft
                    .env_rows
                    .push((k.trim().to_string(), unquote_yaml(v.trim())));
            }
            continue;
        }
        if mode == "services" {
            if let Some(rest) = line.strip_prefix("- id:") {
                flush(
                    &mut draft,
                    &mut cur_id,
                    &mut cur_port,
                    &mut cur_url,
                    &mut cur_cwd,
                );
                cur_id = Some(unquote_yaml(rest.trim()));
            } else if let Some(rest) = line.strip_prefix("port:") {
                cur_port = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("url:") {
                cur_url = unquote_yaml(rest.trim());
            } else if let Some(rest) = line.strip_prefix("cwd:") {
                cur_cwd = unquote_yaml(rest.trim());
            }
        }
    }
    flush(
        &mut draft,
        &mut cur_id,
        &mut cur_port,
        &mut cur_url,
        &mut cur_cwd,
    );
    if draft.env_rows.is_empty() {
        draft.env_rows.push((String::new(), String::new()));
    }
    draft
}

fn yaml_scalar_gui(s: &str) -> String {
    if s.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '_' | '.' | '/' | '~' | '@' | '$' | '+' | ':' | '-')
    }) {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Write allowlisted user config. Empty draft removes optional file content (writes empty or deletes).
pub fn save_user_config_draft(root: &Path, id: &str, draft: &UserConfigDraft) -> Result<PathBuf> {
    let dir = root.join("config").join("apps");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let path = dir.join(format!("{id}.yml"));
    let mut lines: Vec<String> = Vec::new();
    if !draft.cwd.trim().is_empty() {
        lines.push(format!("cwd: {}", yaml_scalar_gui(draft.cwd.trim())));
    }
    let env: Vec<_> = draft
        .env_rows
        .iter()
        .filter(|(k, _)| !k.trim().is_empty())
        .collect();
    if !env.is_empty() {
        lines.push("service_env:".into());
        for (k, v) in env {
            lines.push(format!("  {}: {}", k.trim(), yaml_scalar_gui(v)));
        }
    }
    let svcs: Vec<_> = draft
        .services
        .iter()
        .filter(|s| {
            !s.port.trim().is_empty() || !s.url.trim().is_empty() || !s.cwd.trim().is_empty()
        })
        .collect();
    if !svcs.is_empty() {
        lines.push("services:".into());
        for s in svcs {
            lines.push(format!("  - id: {}", yaml_scalar_gui(&s.id)));
            if !s.port.trim().is_empty() {
                lines.push(format!("    port: {}", s.port.trim()));
            }
            if !s.url.trim().is_empty() {
                lines.push(format!("    url: {}", yaml_scalar_gui(s.url.trim())));
            }
            if !s.cwd.trim().is_empty() {
                lines.push(format!("    cwd: {}", yaml_scalar_gui(s.cwd.trim())));
            }
        }
    }
    let body = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    std::fs::write(&path, body).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

pub fn user_focus_value(draft: &UserConfigDraft, focus: UserFocus) -> &str {
    match focus {
        UserFocus::Cwd => draft.cwd.as_str(),
        UserFocus::EnvKey(i) => draft.env_rows.get(i).map(|r| r.0.as_str()).unwrap_or(""),
        UserFocus::EnvVal(i) => draft.env_rows.get(i).map(|r| r.1.as_str()).unwrap_or(""),
        UserFocus::SvcPort(i) => draft.services.get(i).map(|s| s.port.as_str()).unwrap_or(""),
        UserFocus::SvcUrl(i) => draft.services.get(i).map(|s| s.url.as_str()).unwrap_or(""),
        UserFocus::SvcCwd(i) => draft.services.get(i).map(|s| s.cwd.as_str()).unwrap_or(""),
    }
}

pub fn user_focus_value_mut(draft: &mut UserConfigDraft, focus: UserFocus) -> Option<&mut String> {
    match focus {
        UserFocus::Cwd => Some(&mut draft.cwd),
        UserFocus::EnvKey(i) => draft.env_rows.get_mut(i).map(|r| &mut r.0),
        UserFocus::EnvVal(i) => draft.env_rows.get_mut(i).map(|r| &mut r.1),
        UserFocus::SvcPort(i) => draft.services.get_mut(i).map(|s| &mut s.port),
        UserFocus::SvcUrl(i) => draft.services.get_mut(i).map(|s| &mut s.url),
        UserFocus::SvcCwd(i) => draft.services.get_mut(i).map(|s| &mut s.cwd),
    }
}

pub fn info_lines(info: &AppInfo) -> Vec<(String, String)> {
    let mut lines = vec![
        ("file".into(), info.file.clone()),
        ("source".into(), info.source.clone()),
        ("depends".into(), info.depends.clone()),
        ("exposes".into(), info.exposes.clone()),
    ];
    if !info.services.is_empty() {
        lines.push(("services".into(), info.services.clone()));
    }
    lines.push(("sudo".into(), yes_no(info.sudo)));
    for (k, v) in [
        ("pre install", &info.pre_install),
        ("install", &info.install),
        ("setup", &info.setup),
        ("post install", &info.post_install),
        ("update", &info.update),
        ("uninstall", &info.uninstall),
        ("purge", &info.purge),
        ("env", &info.env),
    ] {
        if let Some(v) = v {
            lines.push((k.into(), v.clone()));
        }
    }
    lines
}

fn source_label(v: &serde_json::Value) -> String {
    let kind = v["type"].as_str().unwrap_or("unknown");
    match v["package"]
        .as_str()
        .or_else(|| v["repo"].as_str())
        .or_else(|| v["url"].as_str())
    {
        Some(extra) => format!("{kind} {extra}"),
        None => kind.to_string(),
    }
}

fn join_strings(v: &serde_json::Value) -> String {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "—".into())
}

fn format_exposes_json(v: &serde_json::Value) -> String {
    let Some(a) = v.as_array() else {
        return "—".into();
    };
    let parts: Vec<String> = a
        .iter()
        .filter_map(|x| {
            if let Some(s) = x.as_str() {
                return Some(s.to_string());
            }
            let kind = x.get("kind")?.as_str()?;
            if kind == "cli" || kind == "gui" {
                let name = x.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                return Some(if kind == "gui" {
                    format!("{name} (gui)")
                } else {
                    name.to_string()
                });
            }
            let svc = x
                .get("service")
                .and_then(|s| s.as_str())
                .or_else(|| x.get("id").and_then(|s| s.as_str()))
                .unwrap_or("?");
            Some(format!("{kind}:{svc}"))
        })
        .collect();
    if parts.is_empty() {
        "—".into()
    } else {
        parts.join(", ")
    }
}

fn cmd_text(v: &serde_json::Value) -> Option<String> {
    if v.is_null() {
        return None;
    }
    match v.get("kind").and_then(|k| k.as_str()) {
        Some("shell") => v
            .get("script")
            .and_then(|s| s.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        Some("github-install") => Some(format!(
            "github release {} ({})",
            v.get("repo").and_then(|s| s.as_str()).unwrap_or("?"),
            v.get("version")
                .and_then(|s| s.as_str())
                .unwrap_or("latest")
        )),
        Some("github-uninstall") => Some("remove placed binaries from ~/.local/bin".into()),
        _ => None,
    }
}

/// Installed version satisfies the pin, so `stackr update` will skip this app.
pub fn held_by_pin(row: &AppRow) -> bool {
    let (Some(cur), Some(pin)) = (&row.version, &row.pin) else {
        return false;
    };
    let cur = cur.trim().trim_start_matches('v');
    let pin = pin.trim().trim_start_matches('v');
    if cur.is_empty() || pin.is_empty() {
        return false;
    }
    cur == pin || cur.starts_with(&format!("{pin}."))
}

/// A pin field with something other than whitespace.
pub fn has_pin(row: &AppRow) -> bool {
    row.pin.as_ref().is_some_and(|p| !p.trim().is_empty())
}

/// Label for a non-empty pin.
pub fn pin_label(row: &AppRow) -> Option<String> {
    row.pin
        .as_ref()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| format!("pinned {p}"))
}

/// Cached `latest` differs from the installed version, and the pin is not holding it.
pub fn update_available(row: &AppRow) -> bool {
    if held_by_pin(row) {
        return false;
    }
    match (&row.version, &row.latest) {
        (Some(cur), Some(latest)) => !latest.is_empty() && cur != latest,
        (None, Some(latest)) => row.installed && !latest.is_empty(),
        _ => false,
    }
}

/// Installed version, and the cached latest when it differs.
pub fn version_label(row: &AppRow) -> String {
    match (&row.version, &row.latest) {
        (Some(cur), Some(latest)) if !latest.is_empty() && cur != latest => {
            format!("{cur}  →  {latest}")
        }
        (Some(cur), _) => cur.clone(),
        (None, Some(latest)) if !latest.is_empty() => format!("latest {latest}"),
        _ => "—".into(),
    }
}

/// Buttons that apply to this app. Installed apps can be removed. Others can be installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    Config,
    Enable,
    Disable,
    Adopt,
    Uninstall,
    Purge,
    Check,
    Update,
    Reinstall,
    Install,
}

/// Buttons for one card. `has_purge` is whether the app has a purge command (from
/// `stackr info --json`); Purge is hidden until that is known to be true. An invalid
/// file, or one for another platform, offers only what cannot run its recipe wrongly:
/// config, disable, and uninstall.
pub fn card_actions(row: &AppRow, has_purge: bool) -> Vec<CardAction> {
    let mut out = vec![CardAction::Config];
    let runnable = row.valid && row.platform_ok;
    if row.enabled {
        out.push(CardAction::Disable);
    } else if runnable {
        out.push(CardAction::Enable);
    }
    if !runnable {
        if row.installed {
            out.push(CardAction::Uninstall);
        }
        return out;
    }
    if row.installed && !row.installed_by_stackr {
        out.push(CardAction::Adopt);
    }
    if row.installed {
        out.push(CardAction::Uninstall);
        if has_purge {
            out.push(CardAction::Purge);
        }
        out.push(CardAction::Check);
        out.push(CardAction::Update);
        out.push(CardAction::Reinstall);
    } else {
        if row.enabled {
            if has_purge {
                out.push(CardAction::Purge);
            }
            out.push(CardAction::Check);
        }
        out.push(CardAction::Install);
    }
    out
}

/// Collapse whitespace and cut a long description to one line.
pub fn one_line(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if max == 0 || flat.is_empty() {
        return String::new();
    }
    if flat.chars().count() <= max {
        return flat;
    }
    let keep = max.saturating_sub(1);
    let cut: String = flat.chars().take(keep).collect();
    format!("{cut}…")
}

/// First clipboard line, trimmed. Empty is `None`.
pub fn paste_line(raw: &str) -> Option<String> {
    let line = raw.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_string())
    }
}

/// Drop the last word, then any spaces before it.
pub fn delete_word(value: &mut String) {
    while value.chars().last().is_some_and(char::is_whitespace) {
        value.pop();
    }
    while value.chars().last().is_some_and(|c| !c.is_whitespace()) {
        value.pop();
    }
}

/// Focused field shows a caret. Empty and unfocused shows the placeholder.
pub fn caret_text(value: &str, placeholder: &str, focused: bool) -> String {
    if value.is_empty() {
        if focused {
            "|".into()
        } else {
            placeholder.to_string()
        }
    } else if focused {
        format!("{value}|")
    } else {
        value.to_string()
    }
}

/// Apps whose cached latest differs from the installed version.
pub fn update_count(rows: &[AppRow]) -> usize {
    rows.iter().filter(|r| update_available(r)).count()
}

pub fn counts(rows: &[AppRow]) -> (usize, usize, usize) {
    let enabled = rows.iter().filter(|r| r.enabled).count();
    let installed = rows.iter().filter(|r| r.installed).count();
    (rows.len(), enabled, installed)
}

/// One line, plus a newline, for the CLI's stdin. The caller drops `password` after this.
pub fn sudo_reply(password: &str) -> String {
    format!("{password}\n")
}

/// One doctor finding the window can act on. `fixes` omits `leave` and any
/// choice that has no single `stackr` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorIssue {
    pub app: Option<String>,
    pub kind: String,
    pub message: String,
    pub detail: String,
    pub fixes: Vec<DoctorFix>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorFix {
    pub label: String,
    pub args: Vec<String>,
}

/// Parse `stackr doctor --json`.
pub fn parse_doctor(json: &str) -> Result<Vec<DoctorIssue>> {
    let raw: Vec<serde_json::Value> = serde_json::from_str(json).context("stackr doctor --json")?;
    Ok(raw.into_iter().map(doctor_issue).collect())
}

fn doctor_issue(v: serde_json::Value) -> DoctorIssue {
    let app = v["app"].as_str();
    let dependency = v["dependency"].as_str();
    let kind = kind_name(&v);
    let message = v["message"].as_str().unwrap_or("issue").to_string();
    let mut detail = v["errors"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| e.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let mut fixes = Vec::new();
    let mut skipped_forget = false;
    if let Some(choices) = v["choices"].as_array() {
        for choice in choices.iter().filter_map(|c| c.as_str()) {
            if choice == "forget-record" {
                skipped_forget = true;
            }
            if let Some((label, args)) = choice_command(choice, app, dependency) {
                fixes.push(DoctorFix { label, args });
            }
        }
    }
    if skipped_forget {
        if !detail.is_empty() {
            detail.push('\n');
        }
        detail.push_str("Forgetting the install record has no separate stackr command.");
    }
    DoctorIssue {
        app: app.map(str::to_string),
        kind,
        message,
        detail,
        fixes,
    }
}

/// `enabled-not-installed` or `{"kind":"enabled-not-installed"}` becomes words.
fn kind_name(v: &serde_json::Value) -> String {
    let kind = &v["kind"];
    let raw = kind
        .as_str()
        .or_else(|| kind.get("kind").and_then(|k| k.as_str()))
        .unwrap_or("issue");
    raw.replace('-', " ")
}

/// What the button will run, shown on the issue before confirm.
pub fn command_line(args: &[String]) -> String {
    format!("stackr {}", args.join(" "))
}

/// The `stackr` argv for one doctor choice. `None` means the window cannot run it alone.
fn choice_command(
    choice: &str,
    app: Option<&str>,
    dependency: Option<&str>,
) -> Option<(String, Vec<String>)> {
    match choice {
        "core-sync" => Some((
            "Core sync".into(),
            vec!["core".into(), "sync".into(), "--yes".into()],
        )),
        "enable-dependency" => {
            let dep = dependency?;
            Some((
                "Enable dependency".into(),
                vec!["enable".into(), dep.into(), "--yes".into()],
            ))
        }
        "install" | "reinstall" | "uninstall" | "uninstall-anyway" | "enable" => {
            let app = app?;
            let (label, mut args) = match choice {
                "install" => ("Install", vec!["install".into(), app.into()]),
                "reinstall" => (
                    "Reinstall",
                    vec!["install".into(), app.into(), "--force".into()],
                ),
                "uninstall" => ("Uninstall", vec!["uninstall".into(), app.into()]),
                "uninstall-anyway" => (
                    "Uninstall anyway",
                    vec!["uninstall".into(), app.into(), "--force".into()],
                ),
                "enable" => ("Enable", vec!["enable".into(), app.into()]),
                _ => return None,
            };
            args.push("--yes".into());
            Some((label.into(), args))
        }
        _ => None,
    }
}

/// Enable, disable, install, uninstall, and update print a plan. Check does not.
pub fn wants_plan(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some(
            "enable" | "disable" | "install" | "uninstall" | "update" | "setup" | "init" | "adopt"
            | "override" | "apply" | "install-package",
        ) => true,
        Some("stack") => matches!(
            args.get(1).map(String::as_str),
            Some("add" | "sync" | "remove")
        ),
        _ => false,
    }
}

/// Pin the installed version, or clear a pin that is already set.
pub fn pin_button(row: &AppRow) -> Option<(&'static str, Vec<String>)> {
    if has_pin(row) {
        return Some((
            "Unpin",
            vec!["app".into(), "pin".into(), row.id.clone(), "--clear".into()],
        ));
    }
    let version = row
        .version
        .as_ref()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())?;
    if !row.installed {
        return None;
    }
    Some((
        "Pin current",
        vec![
            "app".into(),
            "pin".into(),
            row.id.clone(),
            version.to_string(),
        ],
    ))
}

/// A single pin token. Empty, whitespace, or a leading `-` is rejected.
pub fn pin_version_arg(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.starts_with('-') || text.chars().any(char::is_whitespace) {
        return None;
    }
    Some(text.to_string())
}

/// Text for a confirm page that has no dry-run plan.
pub fn confirm_blurb(args: &[String]) -> String {
    let cmd = args.join(" ");
    if args.len() >= 2 && args[0] == "app" && args[1] == "pin" {
        format!("This edits the pin line. This runs `stackr {cmd}`.")
    } else if args.first().map(String::as_str) == Some("services") {
        format!("Starts or stops a service. This runs `stackr {cmd}`.")
    } else {
        format!("No file changes. This runs `stackr {cmd}`.")
    }
}

/// Turn `stackr <cmd> --dry-run --json` stdout (or a plain stderr line) into rows.
pub fn plan_lines(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() {
        return vec!["Nothing to do.".into()];
    }
    if let Some(lines) = crate::stacks::preview_lines(text) {
        return lines;
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text) {
        if let Some(lines) = lines_from_plan(&value) {
            return lines;
        }
        if let Some(lines) = lines_from_self(&value) {
            return lines;
        }
        if let Some(lines) = lines_from_sync(&value) {
            return lines;
        }
    }
    let lines: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(12)
        .map(str::to_string)
        .collect();
    if lines.is_empty() {
        vec!["Nothing to do.".into()]
    } else {
        lines
    }
}

#[derive(Deserialize)]
struct PlanView {
    #[serde(default)]
    enable: Vec<String>,
    #[serde(default)]
    disable: Vec<String>,
    #[serde(default)]
    steps: Vec<StepView>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    sudo_apps: Vec<String>,
}

#[derive(Deserialize)]
struct StepView {
    app: String,
    action: String,
    reason: String,
    #[serde(default)]
    target_version: Option<String>,
    /// Kept so a step with a command object still deserializes. The row shows action and reason.
    #[serde(default)]
    #[allow(dead_code)]
    command: serde_json::Value,
}

fn lines_from_plan(value: &serde_json::Value) -> Option<Vec<String>> {
    let obj = value.as_object()?;
    if !obj.contains_key("steps") && !obj.contains_key("enable") {
        return None;
    }
    let plan: PlanView = serde_json::from_value(value.clone()).ok()?;
    let mut lines = Vec::new();
    if !plan.enable.is_empty() {
        lines.push(format!("enable: {}", plan.enable.join(", ")));
    }
    if !plan.disable.is_empty() {
        lines.push(format!("disable: {}", plan.disable.join(", ")));
    }
    for (i, step) in plan.steps.iter().enumerate() {
        let _ = &step.command;
        let target = step
            .target_version
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" -> {v}"))
            .unwrap_or_default();
        let reason = if step.reason.is_empty() {
            String::new()
        } else {
            format!(" — {}", step.reason)
        };
        lines.push(format!(
            "{}. {} {}{target}{reason}",
            i + 1,
            step.action,
            step.app
        ));
    }
    for note in &plan.notes {
        lines.push(format!("note: {note}"));
    }
    if !plan.sudo_apps.is_empty() {
        lines.push(format!("sudo: {}", plan.sudo_apps.join(", ")));
    }
    if lines.is_empty() {
        lines.push("Nothing to do.".into());
    }
    Some(lines)
}

/// `stack sync core --dry-run --json`: what a core sync would add, replace, or keep.
fn lines_from_sync(value: &serde_json::Value) -> Option<Vec<String>> {
    let obj = value.as_object()?;
    if !obj.contains_key("added") || !obj.contains_key("kept") {
        return None;
    }
    let mut lines = Vec::new();
    for (key, label) in [
        ("added", "new, copied in disabled"),
        (
            "replaced",
            "replaced (enabled and pin kept, backup written)",
        ),
        ("kept", "changed upstream, your version kept"),
        ("recipe_changed", "install recipe changed"),
        ("removed_upstream", "gone upstream, left in place"),
    ] {
        let ids: Vec<&str> = obj
            .get(key)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        if !ids.is_empty() {
            lines.push(format!("{label}: {}", ids.join(", ")));
        }
    }
    if lines.is_empty() {
        lines.push("Core apps are up to date.".into());
    }
    Some(lines)
}

fn lines_from_self(value: &serde_json::Value) -> Option<Vec<String>> {
    let method = value.get("method")?.as_str()?;
    let exe = value.get("exe")?.as_str()?;
    let mut line = format!("update the stackr CLI via {method} ({exe})");
    if let Some(cmd) = value.get("command").and_then(|c| c.as_str()) {
        line = format!("{line}: {cmd}");
    }
    Some(vec![line])
}

/// `stackr install x --dry-run --json failed: error: no such app` -> `no such app`.
pub fn preview_error(msg: &str) -> String {
    let tail = msg.split_once(" failed: ").map_or(msg, |(_, t)| t).trim();
    tail.strip_prefix("error:")
        .unwrap_or(tail)
        .trim()
        .to_string()
}

/// Steps in a `--dry-run --json` plan, so the run view can say "Step 2 of 5".
pub fn plan_step_count(text: &str) -> Option<usize> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    value.get("steps")?.as_array().map(Vec::len)
}

/// Tail of a command log, oldest line first.
pub fn progress_lines(log: &[String], limit: usize) -> Vec<String> {
    if limit == 0 || log.is_empty() {
        return Vec::new();
    }
    let skip = log.len().saturating_sub(limit);
    log[skip..].to_vec()
}

/// What the log says when a `stackr` process exits.
pub fn finish_line(cmd: &str, code: Option<i32>) -> String {
    match code {
        Some(0) => format!("stackr {cmd} finished"),
        Some(c) => format!("stackr {cmd} exited {c}"),
        None => format!("stackr {cmd} stopped"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GuiSettings {
    #[serde(default)]
    pub editor: String,
    /// `"dark"` (default) or `"light"`. Brand tokens (pink/turquoise/ginger) either way.
    #[serde(default)]
    pub theme: String,
}

impl GuiSettings {
    pub fn light(&self) -> bool {
        self.theme.trim().eq_ignore_ascii_case("light")
    }

    pub fn set_light(&mut self, on: bool) {
        self.theme = if on { "light".into() } else { "dark".into() };
    }
}

/// Editable `$STACKR_DIR/stackr.yml` fields (SPEC §3). UI may write; CLI only writes
/// surgical `skills:` / `packages:` entries, `providers.prefer`, and init `providers:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackrYmlDraft {
    pub shell: String,
    pub jobs: String,
    pub check_ttl: String,
    pub github_token_env: String,
    pub path_refresh_timeout: String,
    pub step_timeout: String,
    /// Empty = omit key (core default None); `"true"` / `"false"`.
    pub require_checksum: String,
    pub providers_enabled: String,
    pub providers_prefer: String,
    pub providers_allow_sudo: String,
    pub providers_min_trust: String,
    pub skills: Vec<String>,
    /// Desired-state `packages:` (edited via `stackr packages add|remove`; kept on Save).
    pub packages: Vec<String>,
}

impl Default for StackrYmlDraft {
    fn default() -> Self {
        Self {
            shell: "bash".into(),
            jobs: "8".into(),
            check_ttl: "6h".into(),
            github_token_env: "GITHUB_TOKEN".into(),
            path_refresh_timeout: "10s".into(),
            step_timeout: "1h".into(),
            require_checksum: String::new(),
            providers_enabled: String::new(),
            providers_prefer: String::new(),
            providers_allow_sudo: String::new(),
            providers_min_trust: "untrusted".into(),
            skills: Vec::new(),
            packages: Vec::new(),
        }
    }
}

impl StackrYmlDraft {
    pub fn from_yaml(text: &str) -> Self {
        let mut d = Self::default();
        let mut in_skills = false;
        let mut in_packages = false;
        let mut in_providers = false;
        for raw in text.lines() {
            let trimmed = raw.split('#').next().unwrap_or("");
            let indent = trimmed.chars().take_while(|c| *c == ' ').count();
            let line = trimmed.trim();
            if line.is_empty() {
                continue;
            }
            if indent == 0 {
                in_skills = false;
                in_packages = false;
                in_providers = false;
                let Some((key, val)) = line.split_once(':') else {
                    continue;
                };
                let key = key.trim();
                let val = unquote_yaml(val.trim());
                match key {
                    "shell" => d.shell = val,
                    "jobs" => d.jobs = val,
                    "check_ttl" => d.check_ttl = val,
                    "github_token_env" => d.github_token_env = val,
                    "path_refresh_timeout" => d.path_refresh_timeout = val,
                    "step_timeout" => d.step_timeout = val,
                    "require_checksum" => d.require_checksum = val,
                    "skills" => in_skills = true,
                    "packages" => {
                        in_packages = true;
                        d.packages.extend(
                            yaml_list_to_csv(&val)
                                .split(", ")
                                .filter(|s| !s.is_empty())
                                .map(str::to_string),
                        );
                    }
                    "providers" => in_providers = true,
                    _ => {}
                }
                continue;
            }
            if in_skills && indent >= 2 && line.starts_with("- ") {
                let item = unquote_yaml(line[2..].trim());
                if !item.is_empty() {
                    d.skills.push(item);
                }
                continue;
            }
            if in_packages && indent >= 2 && line.starts_with("- ") {
                let item = unquote_yaml(line[2..].trim());
                if !item.is_empty() {
                    d.packages.push(item);
                }
                continue;
            }
            if in_providers && indent >= 2 {
                let Some((key, val)) = line.split_once(':') else {
                    continue;
                };
                let key = key.trim();
                let val = val.trim();
                match key {
                    "enabled" => d.providers_enabled = yaml_list_to_csv(val),
                    "prefer" => d.providers_prefer = yaml_list_to_csv(val),
                    "allow_sudo" => d.providers_allow_sudo = yaml_list_to_csv(val),
                    "min_trust" => d.providers_min_trust = unquote_yaml(val),
                    _ => {}
                }
            }
        }
        d
    }

    pub fn to_yaml(&self) -> String {
        let mut lines = vec![
            format!("shell: {}", self.shell.trim()),
            format!(
                "jobs: {}",
                self.jobs.trim().parse::<usize>().unwrap_or(8).max(1)
            ),
            format!("check_ttl: {}", self.check_ttl.trim()),
            format!("github_token_env: {}", self.github_token_env.trim()),
            format!("path_refresh_timeout: {}", self.path_refresh_timeout.trim()),
            format!("step_timeout: {}", self.step_timeout.trim()),
        ];
        match self.require_checksum.trim() {
            "true" | "false" => lines.push(format!(
                "require_checksum: {}",
                self.require_checksum.trim()
            )),
            _ => {}
        }
        let enabled = csv_to_yaml_list(&self.providers_enabled);
        let prefer = csv_to_yaml_list(&self.providers_prefer);
        let allow_sudo = csv_to_yaml_list(&self.providers_allow_sudo);
        if !enabled.is_empty()
            || !prefer.is_empty()
            || !allow_sudo.is_empty()
            || !self.providers_min_trust.trim().is_empty()
        {
            lines.push("providers:".into());
            lines.push(format!("  enabled: [{enabled}]"));
            lines.push(format!("  prefer: [{prefer}]"));
            lines.push(format!("  allow_sudo: [{allow_sudo}]"));
            lines.push(format!(
                "  min_trust: {}",
                if self.providers_min_trust.trim().is_empty() {
                    "untrusted"
                } else {
                    self.providers_min_trust.trim()
                }
            ));
        }
        if !self.packages.is_empty() {
            lines.push("packages:".into());
            for name in &self.packages {
                lines.push(format!("  - {name}"));
            }
        }
        if !self.skills.is_empty() {
            lines.push("skills:".into());
            for skill in &self.skills {
                lines.push(format!("  - {skill}"));
            }
        }
        format!("{}\n", lines.join("\n"))
    }
}

fn yaml_list_to_csv(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t == "[]" {
        return String::new();
    }
    let inner = t
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(t);
    inner
        .split(',')
        .map(|s| unquote_yaml(s.trim()))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn csv_to_yaml_list(raw: &str) -> String {
    raw.split([',', ' '])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// One `stackr search --json` hit (core `pkgsearch::SearchHit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkgHit {
    pub name: String,
    pub provider: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub manager_installed: bool,
    /// Local stackr app file rather than a package-manager index entry.
    pub recipe: bool,
}

/// Package-name style search query: starts with a letter, digit or `@`, then only
/// `A-Za-z0-9._+@/-`, at most 100 chars. Rejects flags and whitespace.
pub fn valid_search_query(q: &str) -> bool {
    let mut chars = q.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    q.len() <= 100
        && (first.is_ascii_alphanumeric() || first == '@')
        && chars.all(|c| c.is_ascii_alphanumeric() || "._+@/-".contains(c))
}

pub fn parse_search_hits(json: &str) -> Result<Vec<PkgHit>> {
    let v: serde_json::Value = serde_json::from_str(json.trim()).context("search json")?;
    let rows = v.as_array().context("search json is not a list")?;
    Ok(rows
        .iter()
        .filter_map(|h| {
            Some(PkgHit {
                name: h["name"].as_str()?.to_string(),
                provider: h["provider"].as_str()?.to_string(),
                version: h["version"].as_str().map(str::to_string),
                description: h["description"].as_str().map(str::to_string),
                manager_installed: h["manager-installed"].as_bool().unwrap_or(false),
                recipe: h["kind"].as_str() == Some("recipe"),
            })
        })
        .collect())
}

/// Install argv for a hit: pinned provider for registry hits, enable+install for apps.
pub fn hit_install_args(hit: &PkgHit) -> Vec<String> {
    if hit.recipe {
        vec!["enable".into(), hit.name.clone(), "--install".into()]
    } else {
        vec![
            "install-package".into(),
            hit.name.clone(),
            "--provider".into(),
            hit.provider.clone(),
        ]
    }
}

/// Parsed `stackr host scan --json` / `cache/host.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostCard {
    pub line: String,
    pub managers: String,
    pub scanned_at: String,
}

pub fn parse_host_json(json: &str) -> Result<HostCard> {
    let v: serde_json::Value = serde_json::from_str(json).context("host json")?;
    let distro = &v["distro"];
    let distro_bit = match (
        distro["id"].as_str().unwrap_or(""),
        distro["version_id"].as_str(),
    ) {
        ("", _) => String::new(),
        (id, Some(ver)) => format!("{id} {ver}"),
        (id, None) => id.to_string(),
    };
    let line = [
        v["os"].as_str().unwrap_or(""),
        v["arch"].as_str().unwrap_or(""),
        distro_bit.as_str(),
        v["libc"].as_str().unwrap_or(""),
        v["env"].as_str().unwrap_or(""),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let mut managers = Vec::new();
    if let Some(obj) = v["managers"].as_object() {
        for (id, status) in obj {
            if status["available"].as_bool() == Some(true) {
                managers.push(id.clone());
            }
        }
    }
    managers.sort();
    Ok(HostCard {
        line,
        managers: managers.join(", "),
        scanned_at: v["scanned_at"].as_str().unwrap_or("").to_string(),
    })
}

/// Parsed `stackr cache status --json`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheCard {
    pub line: String,
}

pub fn parse_cache_status(json: &str) -> Result<CacheCard> {
    let v: serde_json::Value = serde_json::from_str(json).context("cache status json")?;
    let root = v["root"].as_str().unwrap_or("—");
    let blobs = v["blobs"].as_u64().unwrap_or(0);
    let bytes = v["blob_bytes"].as_u64().unwrap_or(0);
    Ok(CacheCard {
        line: format!("{root} · {blobs} blobs · {bytes} bytes"),
    })
}

/// Editable `$STACKR_DIR/mcp-server.yml` (loopback host/port).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerDraft {
    pub host: String,
    pub port: String,
}

impl Default for McpServerDraft {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: "3921".into(),
        }
    }
}

impl McpServerDraft {
    pub fn from_yaml(text: &str) -> Self {
        let mut d = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if let Some(rest) = line.strip_prefix("host:") {
                d.host = unquote_yaml(rest.trim());
            } else if let Some(rest) = line.strip_prefix("port:") {
                d.port = rest.trim().to_string();
            }
        }
        d
    }

    pub fn validate(&self) -> Result<()> {
        let host = self.host.trim();
        if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
            anyhow::bail!("host must be loopback (127.0.0.1, localhost, or ::1)");
        }
        let port: u16 = self.port.trim().parse().context("port must be 1–65535")?;
        if port == 0 {
            anyhow::bail!("port must be 1–65535");
        }
        let _ = port;
        Ok(())
    }

    pub fn to_yaml(&self) -> Result<String> {
        self.validate()?;
        Ok(format!(
            "host: {}\nport: {}\n",
            self.host.trim(),
            self.port.trim().parse::<u16>().unwrap_or(3921)
        ))
    }
}

fn unquote_yaml(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

pub fn load_stackr_yml_draft(root: &Path) -> StackrYmlDraft {
    let path = root.join("stackr.yml");
    std::fs::read_to_string(path)
        .map(|t| StackrYmlDraft::from_yaml(&t))
        .unwrap_or_default()
}

pub fn save_stackr_yml_draft(root: &Path, draft: &StackrYmlDraft) -> Result<()> {
    let path = root.join("stackr.yml");
    std::fs::write(&path, draft.to_yaml()).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

pub fn load_mcp_server_draft(root: &Path) -> McpServerDraft {
    let path = root.join("mcp-server.yml");
    std::fs::read_to_string(path)
        .map(|t| McpServerDraft::from_yaml(&t))
        .unwrap_or_default()
}

pub fn save_mcp_server_draft(root: &Path, draft: &McpServerDraft) -> Result<()> {
    let yaml = draft.to_yaml()?;
    let path = root.join("mcp-server.yml");
    std::fs::write(&path, yaml).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

/// Editable `$STACKR_DIR/services/<id>/service.yml` (standalone services).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostServiceDraft {
    pub name: String,
    pub start: String,
    pub cwd: String,
    pub port: String,
    pub pre_start: String,
    pub post_start: String,
    pub pre_stop: String,
    pub post_stop: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSvcFocus {
    Id,
    Name,
    Start,
    Cwd,
    Port,
    PreStart,
    PostStart,
    PreStop,
    PostStop,
}

impl HostServiceDraft {
    pub fn from_yaml(text: &str) -> Self {
        let mut d = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((key, rest)) = line.split_once(':') else {
                continue;
            };
            let val = unquote_yaml(rest.trim());
            match key.trim() {
                "name" => d.name = val,
                "start" => d.start = val,
                "cwd" => d.cwd = val,
                "port" => d.port = val,
                "pre_start" => d.pre_start = val,
                "post_start" => d.post_start = val,
                "pre_stop" => d.pre_stop = val,
                "post_stop" => d.post_stop = val,
                _ => {}
            }
        }
        d
    }

    pub fn validate(&self) -> Result<()> {
        if self.start.trim().is_empty() {
            anyhow::bail!("start command required");
        }
        if !self.port.trim().is_empty() {
            let port: u16 = self.port.trim().parse().context("port must be 1–65535")?;
            if port == 0 {
                anyhow::bail!("port must be 1–65535");
            }
        }
        Ok(())
    }
}

/// Folder id under `$STACKR_DIR/services/<id>/` (standalone services only).
pub fn validate_host_service_id(id: &str) -> Result<()> {
    let id = id.trim();
    if id.is_empty() {
        anyhow::bail!("id required");
    }
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        anyhow::bail!("id required");
    };
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        anyhow::bail!("id must start with a–z or 0–9");
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        anyhow::bail!("id may only use a–z, 0–9, _ and -");
    }
    if matches!(
        id,
        "mcp-server" | "services" | "webui" | "gui" | "mcp" | "stackr"
    ) {
        anyhow::bail!("id {id:?} is reserved");
    }
    Ok(())
}

impl HostServiceDraft {
    fn yaml_scalar(s: &str) -> String {
        let t = s.trim();
        if t.is_empty() {
            return String::new();
        }
        if t.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '.' | '/' | '~' | '@' | '$' | '+' | ':' | '-' | '_')
        }) {
            t.to_string()
        } else {
            format!("{:?}", t)
        }
    }

    pub fn to_yaml(&self) -> Result<String> {
        self.validate()?;
        let mut lines = Vec::new();
        if !self.name.trim().is_empty() {
            lines.push(format!("name: {}", Self::yaml_scalar(&self.name)));
        }
        lines.push(format!("start: {}", Self::yaml_scalar(&self.start)));
        if !self.cwd.trim().is_empty() {
            lines.push(format!("cwd: {}", Self::yaml_scalar(&self.cwd)));
        }
        if !self.port.trim().is_empty() {
            let port: u16 = self.port.trim().parse().unwrap_or(0);
            lines.push(format!("port: {port}"));
        }
        for (key, val) in [
            ("pre_start", &self.pre_start),
            ("post_start", &self.post_start),
            ("pre_stop", &self.pre_stop),
            ("post_stop", &self.post_stop),
        ] {
            if !val.trim().is_empty() {
                lines.push(format!("{key}: {}", Self::yaml_scalar(val)));
            }
        }
        Ok(format!("{}\n", lines.join("\n")))
    }
}

pub fn host_svc_focus_value<'a>(
    draft: &'a HostServiceDraft,
    id: &'a str,
    focus: HostSvcFocus,
) -> &'a str {
    match focus {
        HostSvcFocus::Id => id,
        HostSvcFocus::Name => &draft.name,
        HostSvcFocus::Start => &draft.start,
        HostSvcFocus::Cwd => &draft.cwd,
        HostSvcFocus::Port => &draft.port,
        HostSvcFocus::PreStart => &draft.pre_start,
        HostSvcFocus::PostStart => &draft.post_start,
        HostSvcFocus::PreStop => &draft.pre_stop,
        HostSvcFocus::PostStop => &draft.post_stop,
    }
}

pub fn host_svc_focus_value_mut<'a>(
    draft: &'a mut HostServiceDraft,
    id: &'a mut String,
    focus: HostSvcFocus,
) -> &'a mut String {
    match focus {
        HostSvcFocus::Id => id,
        HostSvcFocus::Name => &mut draft.name,
        HostSvcFocus::Start => &mut draft.start,
        HostSvcFocus::Cwd => &mut draft.cwd,
        HostSvcFocus::Port => &mut draft.port,
        HostSvcFocus::PreStart => &mut draft.pre_start,
        HostSvcFocus::PostStart => &mut draft.post_start,
        HostSvcFocus::PreStop => &mut draft.pre_stop,
        HostSvcFocus::PostStop => &mut draft.post_stop,
    }
}

pub fn host_service_path(root: &Path, id: &str) -> PathBuf {
    root.join("services").join(id).join("service.yml")
}

pub fn load_host_service_draft(root: &Path, id: &str) -> HostServiceDraft {
    let path = host_service_path(root, id);
    std::fs::read_to_string(path)
        .map(|t| HostServiceDraft::from_yaml(&t))
        .unwrap_or_default()
}

pub fn save_host_service_draft(root: &Path, id: &str, draft: &HostServiceDraft) -> Result<PathBuf> {
    validate_host_service_id(id)?;
    let yaml = draft.to_yaml()?;
    let dir = root.join("services").join(id.trim());
    std::fs::create_dir_all(&dir).with_context(|| format!("mkdir {}", dir.display()))?;
    let path = dir.join("service.yml");
    std::fs::write(&path, yaml).with_context(|| format!("write {}", path.display()))?;
    Ok(path)
}

pub fn delete_host_service(root: &Path, id: &str) -> Result<()> {
    validate_host_service_id(id)?;
    let dir = root.join("services").join(id.trim());
    if !dir.is_dir() {
        anyhow::bail!("missing {}", dir.display());
    }
    std::fs::remove_dir_all(&dir).with_context(|| format!("remove {}", dir.display()))?;
    Ok(())
}

pub fn settings_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("stackr-gui").join("settings.json")
}

pub fn load_settings(path: &Path) -> GuiSettings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(path: &Path, settings: &GuiSettings) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_string_pretty(settings).context("settings json")?;
    std::fs::write(path, format!("{body}\n"))
        .with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

/// Command that opens a file. A blank setting uses `$VISUAL`, then `$EDITOR`,
/// then the first desktop editor on `PATH` (`cursor`, `code`, `cosmic-edit`, `xdg-open`),
/// then `vi`.
pub fn editor_program(settings: &GuiSettings) -> String {
    let editor = settings.editor.trim();
    if !editor.is_empty() {
        return editor.to_string();
    }
    env_editor()
        .or_else(|| pick_desktop_editor(cmd_on_path).map(str::to_string))
        .unwrap_or_else(|| "vi".into())
}

fn env_editor() -> Option<String> {
    std::env::var("VISUAL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("EDITOR")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
}

/// First of these names for which `exists` is true.
pub fn pick_desktop_editor(exists: impl Fn(&str) -> bool) -> Option<&'static str> {
    ["cursor", "code", "cosmic-edit", "xdg-open"]
        .into_iter()
        .find(|cmd| exists(cmd))
}

fn cmd_on_path(cmd: &str) -> bool {
    let Ok(path) = std::env::var("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(cmd).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
      {"id":"jq","label":"jq","description":"json","category":"cli","enabled":true,"installed":true,
       "installed_by_stackr":true,"version":"1.8.2","pin":"1.8.2","latest":"1.8.2","platform_ok":true,
       "valid":true,"errors":[],"notes":["cached"]},
      {"id":"nix","label":"Nix","description":"package manager","category":null,"enabled":false,"installed":false,
       "installed_by_stackr":false,"version":null,"pin":null,"latest":null,"platform_ok":true,
       "valid":true,"errors":[],"notes":[]},
      {"id":"bad","label":"Bad","description":"broken","category":null,"enabled":true,"installed":false,
       "installed_by_stackr":false,"version":"0.1.0","pin":null,"latest":null,"platform_ok":false,
       "valid":false,"errors":["no source"],"notes":[]}
    ]"#;

    #[test]
    fn list_json_becomes_rows() {
        let rows = parse_list(LIST).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].id, "jq");
        assert_eq!(rows[0].version.as_deref(), Some("1.8.2"));
        assert_eq!(rows[0].description, "json");
        assert!(rows[0].installed);
        assert!(!rows[1].enabled);
        assert_eq!(counts(&rows), (3, 2, 1));
        assert!(!update_available(&rows[0]));
        assert_eq!(version_label(&rows[0]), "1.8.2");
        let mut newer = rows[0].clone();
        newer.pin = None;
        newer.latest = Some("9.9.9".into());
        assert!(update_available(&newer));
        assert_eq!(version_label(&newer), "1.8.2  →  9.9.9");
        let mut held = rows[0].clone();
        held.latest = Some("9.9.9".into());
        assert!(held_by_pin(&held));
        assert!(!update_available(&held));
        assert_eq!(pin_label(&held).as_deref(), Some("pinned 1.8.2"));
        assert_eq!(
            card_actions(&rows[0], true),
            vec![
                CardAction::Config,
                CardAction::Disable,
                CardAction::Uninstall,
                CardAction::Purge,
                CardAction::Check,
                CardAction::Update,
                CardAction::Reinstall,
            ]
        );
        assert!(!card_actions(&rows[0], false).contains(&CardAction::Purge));
        assert_eq!(
            card_actions(&rows[1], false),
            vec![CardAction::Config, CardAction::Enable, CardAction::Install]
        );
        // Invalid and enabled: no install, purge, or check.
        assert_eq!(
            card_actions(&rows[2], true),
            vec![CardAction::Config, CardAction::Disable]
        );
        let mut ok = rows[2].clone();
        ok.valid = true;
        ok.platform_ok = true;
        assert_eq!(
            card_actions(&ok, true),
            vec![
                CardAction::Config,
                CardAction::Disable,
                CardAction::Purge,
                CardAction::Check,
                CardAction::Install,
            ]
        );
        assert_eq!(one_line("  a \n b  ", 80), "a b");
        assert_eq!(one_line("abcdef", 4), "abc…");
    }

    #[test]
    fn search_matches_id_or_label() {
        let rows = parse_list(LIST).unwrap();
        assert_eq!(filter_rows(&rows, "ni").len(), 1);
        assert_eq!(filter_rows(&rows, "JQ").len(), 1);
        assert_eq!(filter_rows(&rows, "package").len(), 1);
        assert!(filter_rows(&rows, "nope").is_empty());
    }

    #[test]
    fn filter_and_sort() {
        let rows = parse_list(LIST).unwrap();
        let installed = view_rows(&rows, "", StatusFilter::Installed, SortKey::Name, None);
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].id, "jq");
        let off = view_rows(&rows, "", StatusFilter::Off, SortKey::Name, None);
        assert_eq!(off.len(), 1);
        assert_eq!(off[0].id, "nix");
        let by_status = view_rows(&rows, "", StatusFilter::All, SortKey::Status, None);
        assert_eq!(by_status[0].id, "jq");
        assert_eq!(by_status.last().unwrap().id, "nix");
        let by_ver = view_rows(&rows, "", StatusFilter::All, SortKey::Version, None);
        assert_eq!(by_ver.last().unwrap().id, "nix");
        assert_eq!(by_ver[0].id, "bad");
        let cli = view_rows(&rows, "", StatusFilter::All, SortKey::Name, Some("cli"));
        assert_eq!(cli.len(), 1);
        assert_eq!(cli[0].id, "jq");
        assert_eq!(categories(&rows), vec!["cli".to_string()]);
        assert_eq!(update_count(&rows), 0);
        let mut newer = rows.clone();
        newer[0].pin = None;
        newer[0].latest = Some("9.9.9".into());
        let updates = view_rows(&newer, "", StatusFilter::Updates, SortKey::Name, None);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].id, "jq");
        assert_eq!(update_count(&newer), 1);
        let mut held = rows.clone();
        held[0].latest = Some("9.9.9".into());
        assert!(view_rows(&held, "", StatusFilter::Updates, SortKey::Name, None).is_empty());
        let pinned = view_rows(&rows, "", StatusFilter::Pinned, SortKey::Name, None);
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].id, "jq");
        let mut blank_pin = rows.clone();
        blank_pin[0].pin = Some("  ".into());
        assert!(view_rows(&blank_pin, "", StatusFilter::Pinned, SortKey::Name, None).is_empty());
        assert_eq!(caret_text("", "Search apps", false), "Search apps");
        assert_eq!(caret_text("", "Search apps", true), "|");
        assert_eq!(caret_text("jq", "Search apps", true), "jq|");
        assert_eq!(caret_text("••", "Password", false), "••");
        assert_eq!(paste_line("  jq \nmore"), Some("jq".into()));
        assert_eq!(paste_line(" \n"), None);
        let mut words = "hello world ".to_string();
        delete_word(&mut words);
        assert_eq!(words, "hello ");
        delete_word(&mut words);
        assert_eq!(words, "");
    }

    #[test]
    fn attention_is_enabled_missing_or_invalid() {
        let rows = parse_list(LIST).unwrap();
        let ids: Vec<_> = attention(&rows)
            .into_iter()
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(ids, vec!["bad"]);
        assert_eq!(missing_count(&rows), 0);
        let mut missing = rows.clone();
        missing[1].enabled = true;
        assert_eq!(missing_count(&missing), 1);
        assert!(can_install(&missing[1]));
        assert!(!can_install(&rows[0]));
        assert!(!can_install(&rows[2]));
        assert_eq!(card_error(&rows[2]).as_deref(), Some("no source"));
        assert!(card_error(&rows[0]).is_none());
        let mut blank = rows[2].clone();
        blank.errors.clear();
        assert_eq!(card_error(&blank).as_deref(), Some("invalid app file"));
        assert!(platform_note(&rows[0]).is_none());
        let mut other = rows[1].clone();
        other.platform_ok = false;
        assert_eq!(platform_note(&other), Some("not this platform"));
        let lines = detail_lines(&rows[0]);
        assert!(lines.iter().any(|(k, v)| k == "pin" && v == "1.8.2"));
        assert!(lines.iter().any(|(k, v)| k == "notes" && v == "cached"));
    }

    #[test]
    fn plan_json_becomes_lines() {
        assert!(wants_plan(&["install".into(), "jq".into(), "--yes".into()]));
        assert!(wants_plan(&["setup".into(), "--apps".into(), "jq".into()]));
        assert!(wants_plan(&["stack".into(), "sync".into()]));
        assert!(!wants_plan(&["stack".into(), "list".into()]));
        assert!(wants_plan(&[
            "update".into(),
            "stackr".into(),
            "--yes".into()
        ]));
        assert!(!wants_plan(&[
            "check".into(),
            "jq".into(),
            "--refresh".into()
        ]));
        assert!(wants_plan(&["init".into(), "--yes".into()]));
        assert!(wants_plan(&["adopt".into(), "jq".into(), "--yes".into()]));
        assert!(wants_plan(&[
            "override".into(),
            "jq".into(),
            "--mode".into(),
            "external".into()
        ]));
        let rows = parse_list(LIST).unwrap();
        let (label, args) = pin_button(&rows[0]).unwrap();
        assert_eq!(label, "Unpin");
        assert_eq!(
            args,
            vec!["app", "pin", "jq", "--clear"]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        );
        let mut open = rows[0].clone();
        open.pin = None;
        let (label, args) = pin_button(&open).unwrap();
        assert_eq!(label, "Pin current");
        assert_eq!(args[3], "1.8.2");
        open.installed = false;
        assert!(pin_button(&open).is_none());
        assert!(confirm_blurb(&args).contains("edits the pin line"));
        assert_eq!(pin_version_arg("  1.8  "), Some("1.8".into()));
        assert_eq!(pin_version_arg("v1.8.2"), Some("v1.8.2".into()));
        assert!(pin_version_arg("").is_none());
        assert!(pin_version_arg("  ").is_none());
        assert!(pin_version_arg("-1").is_none());
        assert!(pin_version_arg("1.8 2").is_none());
        assert!(confirm_blurb(&["check".into(), "jq".into()]).starts_with("No file changes"));
        assert_eq!(plan_lines(""), vec!["Nothing to do.".to_string()]);
        assert_eq!(
            plan_lines("everything is up to date"),
            vec!["everything is up to date".to_string()]
        );
        let json = r#"{"enable":["jq"],"disable":[],"steps":[{"app":"jq","action":"install","reason":"missing","command":{"kind":"shell","script":"true"},"after":[]}],"notes":["pulls nix"],"sudo_apps":["nix"]}"#;
        let lines = plan_lines(json);
        assert_eq!(lines[0], "enable: jq");
        assert_eq!(lines[1], "1. install jq — missing");
        assert_eq!(lines[2], "note: pulls nix");
        assert_eq!(lines[3], "sudo: nix");
        let empty = r#"{"enable":[],"disable":[],"steps":[],"notes":[],"sudo_apps":[]}"#;
        assert_eq!(plan_lines(empty), vec!["Nothing to do.".to_string()]);
        let self_update =
            r#"{"method":"release","exe":"/home/me/.local/bin/stackr","command":null}"#;
        assert_eq!(
            plan_lines(self_update),
            vec!["update the stackr CLI via release (/home/me/.local/bin/stackr)".to_string()]
        );
    }

    #[test]
    fn preview_error_drops_the_command_prefix() {
        assert_eq!(
            preview_error(
                "stackr stack add /x --dry-run failed: error: stack directory /x does not exist"
            ),
            "stack directory /x does not exist"
        );
        assert_eq!(
            preview_error("run stackr: not found"),
            "run stackr: not found"
        );
    }

    #[test]
    fn core_sync_preview_lists_what_changes() {
        let text = r#"{"added":["new1"],"replaced":[],"kept":["jq"],"removed_upstream":[],"recipe_changed":[],"backups":[]}"#;
        assert_eq!(
            plan_lines(text),
            vec![
                "new, copied in disabled: new1".to_string(),
                "changed upstream, your version kept: jq".to_string()
            ]
        );
        let empty = r#"{"added":[],"replaced":[],"kept":[],"removed_upstream":[],"recipe_changed":[],"backups":[]}"#;
        assert_eq!(
            plan_lines(empty),
            vec!["Core apps are up to date.".to_string()]
        );
    }

    #[test]
    fn plan_step_count_reads_the_steps_array() {
        assert_eq!(
            plan_step_count(r#"{"enable":["jq"],"steps":[{"app":"jq"},{"app":"fd"}]}"#),
            Some(2)
        );
        assert_eq!(plan_step_count(r#"{"enable":["jq"],"steps":[]}"#), Some(0));
        assert_eq!(plan_step_count("nothing to do"), None);
    }

    #[test]
    fn progress_keeps_oldest_of_the_tail() {
        let log: Vec<String> = (1..=5).map(|n| format!("line {n}")).collect();
        assert_eq!(
            progress_lines(&log, 3),
            vec!["line 3".to_string(), "line 4".into(), "line 5".into()]
        );
        assert!(progress_lines(&log, 0).is_empty());
    }

    #[test]
    fn settings_roundtrip_and_editor() {
        let dir = std::env::temp_dir().join(format!(
            "stackr-gui-settings-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        assert_eq!(load_settings(&path).editor, "");
        save_settings(
            &path,
            &GuiSettings {
                editor: "cursor".into(),
                theme: "light".into(),
            },
        )
        .unwrap();
        let loaded = load_settings(&path);
        assert_eq!(loaded.editor, "cursor");
        assert!(loaded.light());
        assert_eq!(
            editor_program(&GuiSettings {
                editor: " code ".into(),
                ..Default::default()
            }),
            "code"
        );
        assert_eq!(pick_desktop_editor(|c| c == "code"), Some("code"));
        assert_eq!(pick_desktop_editor(|_| false), None);
        assert!(!editor_program(&GuiSettings::default()).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stackr_yml_draft_keeps_packages_on_save() {
        let block = StackrYmlDraft::from_yaml(
            "shell: bash\npackages:\n  - ripgrep\n  - \"jq\"\nskills:\n  - a/b\n",
        );
        assert_eq!(block.packages, ["ripgrep", "jq"]);
        assert_eq!(block.skills, ["a/b"]);
        let out = block.to_yaml();
        assert!(out.contains("packages:\n  - ripgrep\n  - jq\n"), "{out}");
        assert_eq!(StackrYmlDraft::from_yaml(&out).packages, ["ripgrep", "jq"]);
        let flow = StackrYmlDraft::from_yaml("packages: [fd, bat]\n");
        assert_eq!(flow.packages, ["fd", "bat"]);
        assert!(
            StackrYmlDraft::from_yaml("packages: []\n")
                .packages
                .is_empty()
        );
        assert!(!StackrYmlDraft::default().to_yaml().contains("packages"));
    }

    #[test]
    fn search_query_validation() {
        for ok in ["ripgrep", "@scope/pkg", "g++", "python3.12"] {
            assert!(valid_search_query(ok), "{ok}");
        }
        for bad in ["", "-rf", "--json", "a b", "x;y", ".hidden"] {
            assert!(!valid_search_query(bad), "{bad}");
        }
        assert!(!valid_search_query(&"x".repeat(101)));
    }

    #[test]
    fn search_hits_parse_and_pick_install_args() {
        let hits = parse_search_hits(
            r#"[{"name":"ripgrep","provider":"cargo","version":"16.0.0","manager-installed":true,"kind":"registry"},
                {"name":"ripgrep","provider":"recipe","description":"ripgrep","manager-installed":true,"kind":"recipe"},
                {"provider":"npm"}]"#,
        )
        .unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].version.as_deref(), Some("16.0.0"));
        assert!(hits[0].manager_installed && !hits[0].recipe);
        assert_eq!(
            hit_install_args(&hits[0]),
            ["install-package", "ripgrep", "--provider", "cargo"]
        );
        assert_eq!(
            hit_install_args(&hits[1]),
            ["enable", "ripgrep", "--install"]
        );
        assert!(wants_plan(&hit_install_args(&hits[1])));
        assert!(parse_search_hits("{}").is_err());
    }

    #[test]
    fn desired_state_installs_show_a_plan_first() {
        assert!(wants_plan(&["apply".into()]));
        assert!(wants_plan(&["install-package".into(), "jq".into()]));
        assert!(!wants_plan(&["packages".into(), "add".into(), "jq".into()]));
    }

    #[test]
    fn stackr_yml_draft_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "stackr-yml-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let draft = StackrYmlDraft {
            shell: "zsh".into(),
            jobs: "4".into(),
            check_ttl: "2h".into(),
            github_token_env: "GH_TOKEN".into(),
            path_refresh_timeout: "5s".into(),
            step_timeout: "30m".into(),
            require_checksum: "true".into(),
            providers_enabled: "npm, nix".into(),
            providers_prefer: "npm".into(),
            providers_allow_sudo: String::new(),
            providers_min_trust: "community".into(),
            skills: vec!["example/skills".into()],
            packages: vec!["ripgrep".into(), "jq".into()],
        };
        save_stackr_yml_draft(&dir, &draft).unwrap();
        let loaded = load_stackr_yml_draft(&dir);
        assert_eq!(loaded.shell, "zsh");
        assert_eq!(loaded.jobs, "4");
        assert_eq!(loaded.require_checksum, "true");
        assert_eq!(loaded.packages, ["ripgrep", "jq"]);
        assert!(dir.join("stackr.yml").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mcp_server_draft_rejects_non_loopback() {
        let bad = McpServerDraft {
            host: "0.0.0.0".into(),
            port: "3921".into(),
        };
        assert!(bad.validate().is_err());
        let good = McpServerDraft::default();
        assert!(good.to_yaml().unwrap().contains("127.0.0.1"));
        let dir = std::env::temp_dir().join(format!(
            "mcp-yml-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        save_mcp_server_draft(&dir, &good).unwrap();
        assert_eq!(load_mcp_server_draft(&dir).port, "3921");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_service_draft_roundtrip() {
        let empty = HostServiceDraft::default();
        assert!(empty.validate().is_err());
        assert!(validate_host_service_id("").is_err());
        assert!(validate_host_service_id("mcp-server").is_err());
        assert!(validate_host_service_id("ok-svc").is_ok());
        let draft = HostServiceDraft {
            name: "demo".into(),
            start: "sleep 60".into(),
            cwd: "~/work".into(),
            port: "8080".into(),
            pre_start: String::new(),
            post_start: String::new(),
            pre_stop: String::new(),
            post_stop: String::new(),
        };
        let yaml = draft.to_yaml().unwrap();
        assert!(yaml.contains("sleep 60"));
        assert!(yaml.contains("port: 8080"));
        let parsed = HostServiceDraft::from_yaml(&yaml);
        assert_eq!(parsed.name, "demo");
        assert_eq!(parsed.start, "sleep 60");
        assert_eq!(parsed.port, "8080");
        let dir = std::env::temp_dir().join(format!(
            "host-svc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        save_host_service_draft(&dir, "demo", &draft).unwrap();
        let loaded = load_host_service_draft(&dir, "demo");
        assert_eq!(loaded.cwd, "~/work");
        delete_host_service(&dir, "demo").unwrap();
        assert!(!host_service_path(&dir, "demo").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn info_json_becomes_config_lines() {
        let info = parse_info(
            r#"{"file":"/tmp/jq.md","frontmatter":{"source":{"type":"nix","package":"jq"},
            "depends":["nix"],"exposes":["jq"],
            "services":[{"id":"default","label":"Demo UI","type":"webui","port":8787}],
            "sudo":true,"post_install":"jq --version",
            "env":["export A=1"]},"resolved":{"install":{"kind":"shell","script":"nix profile add 'nixpkgs#jq'"},
            "update":{"kind":"github-install","repo":"jqlang/jq","version":null},"uninstall":null}}"#,
        )
        .unwrap();
        assert_eq!(info.source, "nix jq");
        assert_eq!(info.depends, "nix");
        assert_eq!(info.services, "Demo UI (:8787)");
        assert_eq!(info.service_list.len(), 1);
        assert_eq!(info.service_list[0].id, "default");
        assert!(info.sudo);
        assert_eq!(
            info.install.as_deref(),
            Some("nix profile add 'nixpkgs#jq'")
        );
        assert!(info.uninstall.is_none());
        let lines = info_lines(&info);
        assert!(lines.iter().any(|(k, v)| k == "file" && v == "/tmp/jq.md"));
        assert!(lines.iter().any(|(k, v)| k == "env" && v == "export A=1"));
        assert!(
            lines
                .iter()
                .any(|(k, v)| k == "update" && v.contains("jqlang/jq"))
        );
    }

    #[test]
    fn host_and_cache_json_parse() {
        let host = parse_host_json(
            r#"{"os":"linux","arch":"x86_64","distro":{"id":"ubuntu","version_id":"24.04"},
            "libc":"gnu","env":"bare","managers":{"npm":{"available":true},"apt":{"available":false}},
            "machine_key":"abc","scanned_at":"2026-01-01T00:00:00Z"}"#,
        )
        .unwrap();
        assert!(host.line.contains("linux"));
        assert!(host.line.contains("ubuntu 24.04"));
        assert_eq!(host.managers, "npm");
        assert!(!host.scanned_at.is_empty());
        let cache = parse_cache_status(
            r#"{"root":"/tmp/cache","blobs":2,"indexes":1,"blob_bytes":10,"mirror_bytes":0}"#,
        )
        .unwrap();
        assert!(cache.line.contains("/tmp/cache"));
        assert!(cache.line.contains("2 blobs"));
    }

    #[test]
    fn only_the_sudo_line_asks_for_a_password() {
        assert_eq!(sudo_needed("sudo needed: nix"), Some("nix"));
        assert_eq!(sudo_needed("  sudo needed: docker  "), Some("docker"));
        assert_eq!(sudo_needed("sudo needed:"), None);
        assert_eq!(sudo_needed("[nix] installing"), None);
        assert_eq!(sudo_reply("s3cret"), "s3cret\n");
        assert_eq!(
            finish_line("install jq --yes", Some(0)),
            "stackr install jq --yes finished"
        );
        assert_eq!(
            finish_line("install jq --yes", Some(3)),
            "stackr install jq --yes exited 3"
        );
        assert_eq!(finish_line("doctor", None), "stackr doctor stopped");
    }

    #[test]
    fn doctor_json_becomes_fix_commands() {
        let issues = parse_doctor(
            r#"[
              {"app":"jq","kind":"enabled-not-installed","message":"jq: enabled, not installed","choices":["install","leave"]},
              {"app":"top","kind":"disabled-dependency","dependency":"dep","message":"top needs dep","choices":["enable-dependency","leave"]},
              {"app":null,"kind":"core-version-behind","message":"core behind","choices":["core-sync","leave"]},
              {"app":"gone","kind":"recorded-but-missing","enabled":false,"message":"gone missing","choices":["forget-record","leave"]},
              {"app":"broken","kind":"invalid-app","message":"broken","errors":["bad pin"],"choices":["leave"]}
            ]"#,
        )
        .unwrap();
        assert_eq!(issues.len(), 5);
        assert_eq!(issues[0].app.as_deref(), Some("jq"));
        assert_eq!(issues[2].app, None);
        assert_eq!(issues[0].kind, "enabled not installed");
        assert_eq!(
            command_line(&issues[0].fixes[0].args),
            "stackr install jq --yes"
        );
        assert_eq!(issues[0].fixes[0].args, vec!["install", "jq", "--yes"]);
        assert_eq!(issues[1].fixes[0].args, vec!["enable", "dep", "--yes"]);
        assert_eq!(issues[2].fixes[0].args, vec!["core", "sync", "--yes"]);
        assert!(issues[3].fixes.is_empty());
        assert!(issues[3].detail.contains("no separate stackr command"));
        assert_eq!(issues[4].detail, "bad pin");
        let again = parse_doctor(
            r#"[{"app":"nix","kind":"enabled-not-installed","message":"re","choices":["reinstall","uninstall-anyway"]}]"#,
        )
        .unwrap();
        assert_eq!(
            again[0].fixes[0].args,
            vec!["install", "nix", "--force", "--yes"]
        );
        assert_eq!(
            again[0].fixes[1].args,
            vec!["uninstall", "nix", "--force", "--yes"]
        );
        let nested = parse_doctor(
            r#"[{"app":null,"kind":{"kind":"core-version-behind","running":"0.1.0"},"message":"behind","choices":["core-sync"]}]"#,
        )
        .unwrap();
        assert_eq!(nested[0].kind, "core version behind");
    }
}
