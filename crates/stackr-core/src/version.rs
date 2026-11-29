//! Version extraction and comparison (§8).

use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

static DEFAULT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"v?(\d+\.\d+(?:\.\d+)?(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?)")
        .expect("valid regex")
});

/// Extract a version from command output. Uses stdout, falling back to stderr.
pub fn extract(stdout: &str, stderr: &str, custom: Option<&str>) -> Option<String> {
    let re_custom = custom.and_then(|r| Regex::new(r).ok());
    let re = re_custom.as_ref().unwrap_or(&DEFAULT_RE);
    for text in [stdout, stderr] {
        if let Some(c) = re.captures(text)
            && let Some(m) = c.get(1).or_else(|| c.get(0))
        {
            return Some(normalize(m.as_str()));
        }
    }
    None
}

/// Strip a leading `v` and pad a missing patch with `.0`.
pub fn normalize(v: &str) -> String {
    let v = v.trim();
    let v = v.strip_prefix('v').unwrap_or(v);
    // split off pre-release/build
    let idx = v.find(['-', '+']).unwrap_or(v.len());
    let (core, rest) = v.split_at(idx);
    let parts: Vec<&str> = core.split('.').collect();
    let core = match parts.len() {
        1 if parts[0].chars().all(|c| c.is_ascii_digit()) && !parts[0].is_empty() => {
            format!("{}.0.0", parts[0])
        }
        2 => format!("{}.0", core),
        _ => core.to_string(),
    };
    format!("{core}{rest}")
}

/// Extract a version from a release tag like `v1.2.3`, `bun-v1.1.0`, `1.2`.
pub fn from_tag(tag: &str) -> String {
    extract(tag, "", None).unwrap_or_else(|| tag.to_string())
}

/// How `latest` relates to `current`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Comparison {
    UpToDate,
    /// latest is newer
    UpdateAvailable,
    /// current is newer than latest (pre-release, local build…)
    Ahead,
    /// not comparable as semver, and not equal
    Differs,
}

impl Comparison {
    pub fn has_update(self) -> bool {
        matches!(self, Comparison::UpdateAvailable | Comparison::Differs)
    }
}

/// Compare with semver; fall back to string equality.
pub fn compare(current: &str, latest: &str) -> Comparison {
    let (c, l) = (normalize(current), normalize(latest));
    match (semver::Version::parse(&c), semver::Version::parse(&l)) {
        (Ok(a), Ok(b)) => match a.cmp(&b) {
            std::cmp::Ordering::Equal => Comparison::UpToDate,
            std::cmp::Ordering::Less => Comparison::UpdateAvailable,
            std::cmp::Ordering::Greater => Comparison::Ahead,
        },
        _ if c == l => Comparison::UpToDate,
        _ => Comparison::Differs,
    }
}

/// Whether `current` satisfies `pin` (equal after normalization, or pin is a
/// prefix like `14` / `14.1` of current).
pub fn matches_pin(current: &str, pin: &str) -> bool {
    let c = normalize(current);
    let p = pin.trim().trim_start_matches('v');
    if c == normalize(p) {
        return true;
    }
    c.starts_with(&format!("{p}.")) || c == p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_world_outputs() {
        let table: &[(&str, &str, &str)] = &[
            ("rustc 1.83.0 (90b35a623 2024-11-26)", "", "1.83.0"),
            ("cargo 1.98.0 (797e8a9bc 2026-08-05)", "", "1.98.0"),
            ("v22.11.0\n", "", "22.11.0"),
            ("10.9.0", "", "10.9.0"),
            ("1.1.38\n", "", "1.1.38"),
            ("ripgrep 14.1.1\n\nfeatures:+pcre2", "", "14.1.1"),
            ("nix (Nix) 2.24.10", "", "2.24.10"),
            ("0.13.7", "", "0.13.7"),
            ("2.0.14 (Claude Code)", "", "2.0.14"),
            ("git version 2.43.0", "", "2.43.0"),
            ("Python 3.12", "", "3.12.0"),
            ("", "java version \"21.0.2\" 2024-01-16", "21.0.2"),
            ("go version go1.22.5 linux/amd64", "", "1.22.5"),
            (
                "deno 2.1.4 (stable, release, x86_64-unknown-linux-gnu)",
                "",
                "2.1.4",
            ),
            ("rustup 1.27.1 (54dd3d00f 2024-04-24)", "", "1.27.1"),
            ("tool v1.0.0-beta.2+build.5", "", "1.0.0-beta.2+build.5"),
            ("fnm 1.38.1", "", "1.38.1"),
        ];
        for (o, e, want) in table {
            assert_eq!(extract(o, e, None).as_deref(), Some(*want), "{o:?}");
        }
        assert_eq!(extract("no version here", "", None), None);
    }

    #[test]
    fn custom_regex() {
        assert_eq!(
            extract("build 2024 version=7.3", "", Some(r"version=(\d+\.\d+)")).as_deref(),
            Some("7.3.0")
        );
    }

    #[test]
    fn tags() {
        assert_eq!(from_tag("v1.2.3"), "1.2.3");
        assert_eq!(from_tag("bun-v1.1.38"), "1.1.38");
        assert_eq!(from_tag("0.13.7"), "0.13.7");
        assert_eq!(from_tag("nightly"), "nightly");
    }

    #[test]
    fn comparisons() {
        assert_eq!(compare("1.2.3", "1.2.3"), Comparison::UpToDate);
        assert_eq!(compare("v1.2", "1.2.0"), Comparison::UpToDate);
        assert_eq!(compare("1.2.3", "1.10.0"), Comparison::UpdateAvailable);
        assert_eq!(compare("2.0.0", "1.9.9"), Comparison::Ahead);
        assert_eq!(compare("1.0.0-rc.1", "1.0.0"), Comparison::UpdateAvailable);
        assert_eq!(compare("nightly-a", "nightly-b"), Comparison::Differs);
        assert_eq!(compare("nightly", "nightly"), Comparison::UpToDate);
    }

    #[test]
    fn pins() {
        assert!(matches_pin("14.1.1", "14.1.1"));
        assert!(matches_pin("14.1.0", "14.1"));
        assert!(matches_pin("14.1.0", "14"));
        assert!(!matches_pin("14.10.0", "14.1"));
        assert!(matches_pin("1.2.0", "v1.2.0"));
    }
}
