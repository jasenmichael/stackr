//! Global settings: `stackr.yml` (§3). The CLI only writes surgical `skills:` edits
//! (ADR 0005), `providers:` initialization (ADR 0006), and `packages:` desired-state
//! (#41); UIs may save intentional full-file edits.

use crate::error::{Error, Result};
use crate::provider::TrustTier;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

/// Parsed global settings with defaults applied.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Settings {
    /// Shell used to run app commands.
    pub shell: String,
    /// Parallelism for checks/probes.
    pub jobs: usize,
    /// Cache lifetime for latest-version lookups.
    #[serde(with = "dur_secs")]
    pub check_ttl: Duration,
    /// Env var holding a GitHub token.
    pub github_token_env: String,
    /// Timeout for the fresh-shell PATH refresh.
    #[serde(with = "dur_secs")]
    pub path_refresh_timeout: Duration,
    /// github-release installs must have a published checksum. `None` (default) =
    /// required for apps from external stacks, optional for core and your own apps.
    pub require_checksum: Option<bool>,
    /// Upper bound for one install/update/uninstall/purge command (`0` = none).
    #[serde(with = "dur_secs")]
    pub step_timeout: Duration,
    /// Skill packages managed via `npx skills` (source of truth in `stackr.yml`).
    pub skills: Vec<String>,
    /// Desired-state package names (PM-resolvable; default empty).
    pub packages: Vec<String>,
    /// Enabled providers, preference order, sudo allowlist and trust floor.
    pub providers: ProviderSettings,
}

/// Provider policy from `stackr.yml`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ProviderSettings {
    pub enabled: Vec<String>,
    pub prefer: Vec<String>,
    pub allow_sudo: Vec<String>,
    pub min_trust: TrustTier,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            // Safe non-interactive baseline: user-level and direct providers.
            // Host detection removes managers that are not installed.
            enabled: [
                "script",
                "npm",
                "cargo",
                "github-release",
                "nix",
                "repo",
                "appimage",
                "deb",
                "flatpak",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
            prefer: Vec::new(),
            allow_sudo: Vec::new(),
            min_trust: TrustTier::Untrusted,
        }
    }
}

mod dur_secs {
    pub fn serialize<S: serde::Serializer>(
        d: &std::time::Duration,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.serialize_u64(d.as_secs())
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shell: "bash".into(),
            jobs: 8,
            check_ttl: Duration::from_secs(6 * 3600),
            github_token_env: "GITHUB_TOKEN".into(),
            path_refresh_timeout: Duration::from_secs(10),
            require_checksum: None,
            step_timeout: Duration::from_secs(60 * 60),
            skills: Vec::new(),
            packages: Vec::new(),
            providers: ProviderSettings::default(),
        }
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawSettings {
    shell: Option<String>,
    jobs: Option<usize>,
    check_ttl: Option<String>,
    github_token_env: Option<String>,
    path_refresh_timeout: Option<String>,
    require_checksum: Option<bool>,
    step_timeout: Option<String>,
    skills: Option<Vec<String>>,
    packages: Option<Vec<String>>,
    providers: Option<RawProviderSettings>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawProviderSettings {
    enabled: Option<Vec<String>>,
    prefer: Option<Vec<String>>,
    allow_sudo: Option<Vec<String>>,
    min_trust: Option<TrustTier>,
}

impl Settings {
    /// Load settings from `path`; a missing file yields defaults.
    pub fn load(path: &Path) -> Result<Settings> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(Error::io(path, e)),
        };
        Self::parse(&text).map_err(|message| Error::Settings {
            path: path.to_path_buf(),
            message,
        })
    }

    /// Parse settings YAML text.
    pub fn parse(text: &str) -> std::result::Result<Settings, String> {
        let mut s = Settings::default();
        if text.trim().is_empty() {
            return Ok(s);
        }
        let raw: RawSettings = serde_saphyr::from_str(text).map_err(|e| e.to_string())?;
        if let Some(v) = raw.shell {
            s.shell = v;
        }
        if let Some(v) = raw.jobs {
            s.jobs = v.max(1);
        }
        if let Some(v) = raw.check_ttl {
            s.check_ttl = parse_duration(&v)?;
        }
        if let Some(v) = raw.github_token_env {
            s.github_token_env = v;
        }
        if let Some(v) = raw.path_refresh_timeout {
            s.path_refresh_timeout = parse_duration(&v)?;
        }
        s.require_checksum = raw.require_checksum;
        if let Some(v) = raw.step_timeout {
            s.step_timeout = parse_duration(&v)?;
        }
        if let Some(v) = raw.skills {
            s.skills = v
                .into_iter()
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect();
        }
        if let Some(v) = raw.packages {
            s.packages = clean_list(v);
        }
        if let Some(providers) = raw.providers {
            if let Some(values) = providers.enabled {
                s.providers.enabled = clean_list(values);
            }
            if let Some(values) = providers.prefer {
                s.providers.prefer = clean_list(values);
            }
            if let Some(values) = providers.allow_sudo {
                s.providers.allow_sudo = clean_list(values);
            }
            if let Some(value) = providers.min_trust {
                s.providers.min_trust = value;
            }
        }
        Ok(s)
    }
}

fn clean_list(values: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    values
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && seen.insert(value.clone()))
        .collect()
}

/// Replace the `skills:` list in `stackr.yml` text, preserving other keys/comments
/// when the block is a simple list. Creates the block if missing.
pub fn set_skills_yaml(text: &str, skills: &[String]) -> String {
    let block = format_skills_block(skills);
    if let Some((start, end)) = skills_block_span(text) {
        let mut out = String::new();
        out.push_str(&text[..start]);
        out.push_str(&block);
        if !block.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&text[end..]);
        return out;
    }
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&block);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Append `pkg` to the skills list in YAML text (no-op if already present).
pub fn add_skill_yaml(text: &str, pkg: &str) -> String {
    let mut s = Settings::parse(text).unwrap_or_default();
    let pkg = pkg.trim();
    if pkg.is_empty() || s.skills.iter().any(|x| x == pkg) {
        return text.to_string();
    }
    s.skills.push(pkg.to_string());
    set_skills_yaml(text, &s.skills)
}

/// Remove `pkg` from the skills list in YAML text (no-op if absent).
pub fn remove_skill_yaml(text: &str, pkg: &str) -> String {
    let mut s = Settings::parse(text).unwrap_or_default();
    let before = s.skills.len();
    s.skills.retain(|x| x != pkg);
    if s.skills.len() == before {
        return text.to_string();
    }
    set_skills_yaml(text, &s.skills)
}

/// Replace the `packages:` list in `stackr.yml` text, preserving other keys.
pub fn set_packages_yaml(text: &str, packages: &[String]) -> String {
    let block = format_packages_block(packages);
    if let Some((start, end)) = top_level_block_span(text, "packages") {
        let mut out = String::new();
        out.push_str(&text[..start]);
        out.push_str(&block);
        if !block.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&text[end..]);
        return out;
    }
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&block);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Append `name` to the packages list (no-op if already present).
pub fn add_package_yaml(text: &str, name: &str) -> String {
    let mut s = Settings::parse(text).unwrap_or_default();
    let name = name.trim();
    if name.is_empty() || s.packages.iter().any(|x| x == name) {
        return text.to_string();
    }
    s.packages.push(name.to_string());
    set_packages_yaml(text, &s.packages)
}

/// Remove `name` from the packages list (no-op if absent).
pub fn remove_package_yaml(text: &str, name: &str) -> String {
    let mut s = Settings::parse(text).unwrap_or_default();
    let before = s.packages.len();
    s.packages.retain(|x| x != name);
    if s.packages.len() == before {
        return text.to_string();
    }
    set_packages_yaml(text, &s.packages)
}

/// Atomically write only the `packages:` desired-state block.
pub fn write_packages(path: &Path, text: &str, packages: &[String]) -> Result<()> {
    let updated = set_packages_yaml(text, packages);
    Settings::parse(&updated).map_err(|message| Error::Settings {
        path: path.to_path_buf(),
        message,
    })?;
    crate::fsutil::write_atomic(path, updated.as_bytes())
}

/// Replace the top-level `providers:` block while preserving every other byte.
pub fn set_providers_yaml(
    text: &str,
    providers: &ProviderSettings,
) -> std::result::Result<String, String> {
    Settings::parse(text)?;
    let block = format_providers_block(providers);
    let mut out = if let Some((start, end)) = top_level_block_span(text, "providers") {
        let mut out = String::with_capacity(text.len() + block.len());
        out.push_str(&text[..start]);
        out.push_str(&block);
        out.push_str(&text[end..]);
        out
    } else {
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&block);
        out
    };
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Settings::parse(&out)?;
    Ok(out)
}

/// Atomically write only the `providers:` initialization block.
pub fn write_providers(path: &Path, text: &str, providers: &ProviderSettings) -> Result<()> {
    let updated = set_providers_yaml(text, providers).map_err(|message| Error::Settings {
        path: path.to_path_buf(),
        message,
    })?;
    crate::fsutil::write_atomic(path, updated.as_bytes())
}

fn format_skills_block(skills: &[String]) -> String {
    let mut b = String::from("skills:\n");
    if skills.is_empty() {
        b.push_str("  []\n");
        return b;
    }
    for s in skills {
        b.push_str("  - ");
        b.push_str(s);
        b.push('\n');
    }
    b
}

fn format_packages_block(packages: &[String]) -> String {
    let mut b = String::from("packages:\n");
    if packages.is_empty() {
        b.push_str("  []\n");
        return b;
    }
    for name in packages {
        b.push_str("  - ");
        b.push_str(name);
        b.push('\n');
    }
    b
}

fn format_providers_block(providers: &ProviderSettings) -> String {
    let list = |values: &[String]| format!("[{}]", values.join(", "));
    let trust = match providers.min_trust {
        TrustTier::Untrusted => "untrusted",
        TrustTier::Community => "community",
        TrustTier::Verified => "verified",
        TrustTier::System => "system",
    };
    format!(
        "providers:\n  enabled: {}\n  prefer: {}\n  allow_sudo: {}\n  min_trust: {trust}\n",
        list(&providers.enabled),
        list(&providers.prefer),
        list(&providers.allow_sudo),
    )
}

fn top_level_block_span(text: &str, key: &str) -> Option<(usize, usize)> {
    let prefix = format!("{key}:");
    let mut offset = 0usize;
    let mut start = None;
    let mut end = None;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        if start.is_none() {
            if !content.starts_with(char::is_whitespace) && content.starts_with(&prefix) {
                start = Some(offset);
                end = Some(offset + line.len());
            }
        } else if content.starts_with(char::is_whitespace) && !content.is_empty() {
            end = Some(offset + line.len());
        } else if content.is_empty() {
            // Keep trailing blank lines outside the replacement span. If another
            // indented line follows, its end offset naturally includes this gap.
        } else {
            break;
        }
        offset += line.len();
    }
    match (start, end) {
        (Some(start), Some(end)) => Some((start, end)),
        _ => None,
    }
}

/// Byte span of a top-level `skills:` block (from `skills:` through the last list item).
fn skills_block_span(text: &str) -> Option<(usize, usize)> {
    let mut start = None;
    let mut end = None;
    let mut in_skills = false;
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        let content = trimmed.trim_start();
        if !in_skills {
            if content == "skills:" || content.starts_with("skills:") {
                start = Some(offset);
                in_skills = true;
                end = Some(offset + line.len());
            }
        } else {
            let indent = trimmed.len() - trimmed.trim_start().len();
            let empty = content.is_empty() || content.starts_with('#');
            if empty
                || indent > 0
                || content == "[]"
                || content.starts_with('-')
                || content.starts_with('[')
            {
                end = Some(offset + line.len());
            } else {
                break;
            }
        }
        offset += line.len();
    }
    match (start, end) {
        (Some(s), Some(e)) if e >= s => Some((s, e)),
        _ => None,
    }
}

/// Render a duration compactly (`1h`, `90s`).
pub fn fmt_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s > 0 && s.is_multiple_of(3600) {
        format!("{}h", s / 3600)
    } else if s > 0 && s.is_multiple_of(60) {
        format!("{}m", s / 60)
    } else {
        format!("{s}s")
    }
}

/// Parse durations like `10s`, `5m`, `6h`, `1d`, `1h30m`, or a bare number of seconds.
pub fn parse_duration(s: &str) -> std::result::Result<Duration, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty duration".into());
    }
    if let Ok(n) = s.parse::<u64>() {
        return Ok(Duration::from_secs(n));
    }
    let mut total = 0u64;
    let mut num = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        let mult = match c {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86400,
            _ => return Err(format!("invalid duration '{s}'")),
        };
        let n: u64 = num.parse().map_err(|_| format!("invalid duration '{s}'"))?;
        total += n * mult;
        num.clear();
    }
    if !num.is_empty() {
        return Err(format!("invalid duration '{s}' (missing unit)"));
    }
    Ok(Duration::from_secs(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_empty() {
        let settings = Settings::parse("").unwrap();
        assert_eq!(settings, Settings::default());
        assert!(settings.providers.allow_sudo.is_empty());
        assert!(!settings.providers.enabled.iter().any(|id| id == "apt"));
    }

    #[test]
    fn parses_all_fields() {
        let s = Settings::parse(
            "shell: zsh\njobs: 3\ncheck_ttl: 1h30m\ngithub_token_env: GH\npath_refresh_timeout: 5s\nstep_timeout: 2h\nrequire_checksum: true\n",
        )
        .unwrap();
        assert_eq!(s.step_timeout, Duration::from_secs(7200));
        assert_eq!(s.require_checksum, Some(true));
        assert_eq!(Settings::default().step_timeout, Duration::from_secs(3600));
        assert_eq!(s.shell, "zsh");
        assert_eq!(s.jobs, 3);
        assert_eq!(s.check_ttl, Duration::from_secs(5400));
        assert_eq!(s.github_token_env, "GH");
        assert_eq!(s.path_refresh_timeout, Duration::from_secs(5));
    }

    #[test]
    fn rejects_unknown_and_bad_durations() {
        assert!(Settings::parse("bogus: 1\n").is_err());
        assert!(Settings::parse("check_ttl: 6x\n").is_err());
        assert!(parse_duration("10").is_ok());
        assert!(parse_duration("1h5").is_err());
    }

    #[test]
    fn missing_file_is_default() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            Settings::load(&d.path().join("nope.yml")).unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn parses_skills_list() {
        let s = Settings::parse("skills:\n  - jasenmichael/stackr\n  - vercel-labs/agent-skills\n")
            .unwrap();
        assert_eq!(
            s.skills,
            vec![
                "jasenmichael/stackr".to_string(),
                "vercel-labs/agent-skills".to_string()
            ]
        );
        assert!(Settings::default().skills.is_empty());
    }

    #[test]
    fn parses_provider_preferences_and_rejects_unknown_nested_fields() {
        let settings = Settings::parse(
            "providers:\n  enabled: [cargo, npm]\n  prefer: [npm, cargo]\n  allow_sudo: [apt]\n  min_trust: community\n",
        );
        let settings = settings.unwrap();
        assert_eq!(settings.providers.enabled, ["cargo", "npm"]);
        assert_eq!(settings.providers.prefer, ["npm", "cargo"]);
        assert_eq!(settings.providers.allow_sudo, ["apt"]);
        assert_eq!(settings.providers.min_trust, TrustTier::Community);
        assert!(Settings::parse("providers:\n  enabled: [npm]\n  surprise: true\n").is_err());
    }

    #[test]
    fn set_skills_yaml_appends_and_preserves_other_keys() {
        let text = "shell: zsh\njobs: 2\n";
        let out = set_skills_yaml(text, &["jasenmichael/stackr".into()]);
        assert!(out.contains("shell: zsh\n"));
        assert!(out.contains("jobs: 2\n"));
        assert!(out.contains("skills:\n  - jasenmichael/stackr\n"));
        let s = Settings::parse(&out).unwrap();
        assert_eq!(s.shell, "zsh");
        assert_eq!(s.skills, vec!["jasenmichael/stackr".to_string()]);
    }

    #[test]
    fn add_and_remove_skill_yaml_round_trip() {
        let text = "shell: bash\n";
        let added = add_skill_yaml(text, "jasenmichael/stackr");
        let again = add_skill_yaml(&added, "jasenmichael/stackr");
        assert_eq!(added, again);
        let removed = remove_skill_yaml(&added, "jasenmichael/stackr");
        let s = Settings::parse(&removed).unwrap();
        assert!(s.skills.is_empty());
        assert!(removed.contains("shell: bash"));
    }

    #[test]
    fn packages_default_empty_and_parses_list() {
        assert!(Settings::default().packages.is_empty());
        let s = Settings::parse("packages:\n  - ripgrep\n  - jq\n").unwrap();
        assert_eq!(s.packages, vec!["ripgrep".to_string(), "jq".to_string()]);
    }

    #[test]
    fn set_packages_yaml_preserves_other_keys_and_round_trips() {
        let text = "shell: zsh\njobs: 2\n";
        let out = set_packages_yaml(text, &["ripgrep".into(), "fd".into()]);
        assert!(out.contains("shell: zsh\n"));
        assert!(out.contains("jobs: 2\n"));
        assert!(out.contains("packages:\n  - ripgrep\n  - fd\n"));
        let added = add_package_yaml(&out, "jq");
        let again = add_package_yaml(&added, "jq");
        assert_eq!(added, again);
        let removed = remove_package_yaml(&added, "fd");
        let s = Settings::parse(&removed).unwrap();
        assert_eq!(s.packages, vec!["ripgrep".to_string(), "jq".to_string()]);
        assert_eq!(s.shell, "zsh");
    }

    #[test]
    fn set_providers_yaml_replaces_only_that_top_level_block() {
        let text = "shell: zsh\nproviders:\n  enabled: [cargo]\n  # old comment\n  allow_sudo: [apt]\n\nskills:\n  - example/skills\n";
        let providers = ProviderSettings {
            enabled: vec!["npm".into(), "nix".into()],
            prefer: vec!["npm".into(), "nix".into()],
            allow_sudo: Vec::new(),
            min_trust: TrustTier::Community,
        };
        let out = set_providers_yaml(text, &providers).unwrap();
        assert_eq!(
            out,
            "shell: zsh\nproviders:\n  enabled: [npm, nix]\n  prefer: [npm, nix]\n  allow_sudo: []\n  min_trust: community\n\nskills:\n  - example/skills\n"
        );
        assert_eq!(Settings::parse(&out).unwrap().providers, providers);
    }
}
