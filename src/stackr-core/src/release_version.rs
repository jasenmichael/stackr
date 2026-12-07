//! The next release version, from conventional commits since the last tag.
//!
//! `fix:` and `perf:` raise the patch. `feat:` raises the minor. A `!` after the
//! type, or a `BREAKING CHANGE:` footer, raises the major. On `0.x` that major
//! bump raises the minor instead, so `0.0.1` does not become `1.0.0`.
//! `docs:`, `ci:`, `chore:`, `test:`, `style:`, and `refactor:` do not release.
//! One release takes the highest bump in the range. It does not add one bump per commit.

use crate::error::{Error, Result};
use semver::Version;

/// How far the next release moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bump {
    None,
    Patch,
    Minor,
    Major,
}

/// The bump one commit message asks for. The highest one in a range wins.
///
/// Scans every line, not only the subject. GitHub squash merges often keep
/// `feat:` / `fix:` / `perf:` lines as `* …` bullets under a title like
/// `release vX.Y.Z (#N)`; those must still publish.
pub fn commit_bump(message: &str) -> Bump {
    let mut bump = Bump::None;
    for line in message.lines() {
        let trimmed = line.trim();
        if is_breaking_footer(trimmed) {
            bump = Bump::Major;
            continue;
        }
        bump = bump.max(subject_bump(strip_list_marker(trimmed)));
    }
    bump
}

/// Drop a leading markdown/GitHub list marker (`*`, `-`) so squash bodies match.
fn strip_list_marker(line: &str) -> &str {
    match line.as_bytes().first().copied() {
        Some(b'*' | b'-') => line[1..].trim_start(),
        _ => line,
    }
}

/// `Some(version)` when a commit since the last release asks for a release.
/// `current` is the last released version, without a leading `v`.
pub fn next_version(current: &str, messages: &[impl AsRef<str>]) -> Result<Option<String>> {
    let bump = messages
        .iter()
        .map(|m| commit_bump(m.as_ref()))
        .max()
        .unwrap_or(Bump::None);
    if bump == Bump::None {
        return Ok(None);
    }
    let mut version = Version::parse(current)
        .map_err(|e| Error::Other(format!("released version '{current}' is not semver: {e}")))?;
    let bump = if version.major == 0 && bump == Bump::Major {
        Bump::Minor
    } else {
        bump
    };
    match bump {
        Bump::Patch => version.patch += 1,
        Bump::Minor => {
            version.minor += 1;
            version.patch = 0;
        }
        Bump::Major => {
            version.major += 1;
            version.minor = 0;
            version.patch = 0;
        }
        Bump::None => return Ok(None),
    }
    version.pre = semver::Prerelease::EMPTY;
    version.build = semver::BuildMetadata::EMPTY;
    Ok(Some(version.to_string()))
}

/// The version in the repo's `VERSION` file: the one line that is not blank and
/// not a `#` comment.
pub fn version_file_value(text: &str) -> Result<String> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let (Some(value), None) = (lines.next(), lines.next()) else {
        return Err(Error::Other(
            "VERSION must have exactly one line that is not a comment".into(),
        ));
    };
    Version::parse(value)
        .map_err(|e| Error::Other(format!("VERSION '{value}' is not semver: {e}")))?;
    Ok(value.to_string())
}

/// Replace the version line of a `VERSION` file and keep its comments.
pub fn rewrite_version_file(text: &str, new_version: &str) -> Result<String> {
    let old = version_file_value(text)?;
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let (raw, nl) = line_parts(line);
        if raw.trim() == old {
            out.push_str(new_version);
        } else {
            out.push_str(raw);
        }
        if nl {
            out.push('\n');
        }
    }
    Ok(out)
}

/// Split `git log --pretty=format:%x1e%B` into commit messages.
pub fn split_commits(log: &str) -> Vec<String> {
    log.split('\u{1e}')
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_string)
        .collect()
}

/// The `version` in `[workspace.package]`.
pub fn workspace_version(toml: &str) -> Result<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[workspace.package]";
            continue;
        }
        if in_package && let Some(value) = version_value(trimmed) {
            return Ok(value);
        }
    }
    Err(Error::Other(
        "Cargo.toml has no version in [workspace.package]".into(),
    ))
}

/// Set `[workspace.package] version` and the `stackr-core` path dependency to `new_version`.
/// The dependency is written as `=new_version`, so a crates.io install of `stackr-cli`
/// uses the `stackr-core` from the same release.
pub fn rewrite_workspace_version(toml: &str, new_version: &str) -> Result<String> {
    let mut in_package = false;
    let mut saw_package = false;
    let mut saw_dep = false;
    let mut out = String::new();
    for line in toml.split_inclusive('\n') {
        let (raw, nl) = line_parts(line);
        let trimmed = raw.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[workspace.package]";
        }
        let updated = if in_package && version_value(trimmed).is_some() {
            saw_package = true;
            assign_version(raw, new_version)
        } else if trimmed.contains("path = \"stackr-core\"")
            || trimmed.contains("path = \"src/stackr-core\"")
        {
            // Workspace root is src/ (`path = "stackr-core"`). Older checkouts used
            // `path = "src/stackr-core"` when Cargo.toml lived at the git root.
            saw_dep = true;
            replace_inline_version(raw, new_version)?
        } else {
            raw.to_string()
        };
        out.push_str(&updated);
        if nl {
            out.push('\n');
        }
    }
    if !saw_package || !saw_dep {
        return Err(Error::Other(
            "Cargo.toml is missing the workspace version or the stackr-core dependency".into(),
        ));
    }
    Ok(out)
}

/// Set the top-level `"version"` of an npm `package.json`.
pub fn rewrite_package_version(json: &str, new_version: &str) -> Result<String> {
    const KEY: &str = "\"version\": \"";
    let Some(start) = json.find(KEY) else {
        return Err(Error::Other("package.json has no \"version\" field".into()));
    };
    let value_at = start + KEY.len();
    let Some(end) = json[value_at..].find('"') else {
        return Err(Error::Other("package.json version is not quoted".into()));
    };
    let mut out = String::new();
    out.push_str(&json[..value_at]);
    out.push_str(new_version);
    out.push_str(&json[value_at + end..]);
    Ok(out)
}

/// Set every workspace package version in `Cargo.lock` (matches `[workspace.package]`).
pub fn rewrite_lock_versions(lock: &str, new_version: &str) -> Result<String> {
    const NAMES: [&str; 6] = [
        "stackr-cli",
        "stackr-core",
        "stackr-gui",
        "stackr-mcp",
        "stackr-mcp-server",
        "stackr-services",
    ];
    let mut saw = [false; 6];
    let lines: Vec<&str> = lock.split_inclusive('\n').collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let (raw, nl) = line_parts(lines[i]);
        let name_at = NAMES.iter().position(|n| raw == format!("name = \"{n}\""));
        if let Some(idx) = name_at {
            let Some(next) = lines.get(i + 1) else {
                return Err(Error::Other(format!(
                    "Cargo.lock package {} has no version",
                    NAMES[idx]
                )));
            };
            let (ver_raw, ver_nl) = line_parts(next);
            if version_value(ver_raw.trim()).is_none() {
                return Err(Error::Other(format!(
                    "Cargo.lock package {} has no version",
                    NAMES[idx]
                )));
            }
            saw[idx] = true;
            out.push_str(raw);
            if nl {
                out.push('\n');
            }
            out.push_str(&assign_version(ver_raw, new_version));
            if ver_nl {
                out.push('\n');
            }
            i += 2;
            continue;
        }
        out.push_str(raw);
        if nl {
            out.push('\n');
        }
        i += 1;
    }
    if let Some(idx) = saw.iter().position(|s| !s) {
        return Err(Error::Other(format!(
            "Cargo.lock is missing package {}",
            NAMES[idx]
        )));
    }
    Ok(out)
}

fn subject_bump(subject: &str) -> Bump {
    let Some((head, _)) = subject.split_once(": ") else {
        return Bump::None;
    };
    let breaking = head.ends_with('!');
    let head = head.trim_end_matches('!');
    let type_name = match head.split_once('(') {
        Some((name, scope)) => {
            if !scope.ends_with(')') || scope == ")" {
                return Bump::None;
            }
            name
        }
        None => head,
    };
    if type_name.is_empty() || !type_name.bytes().all(|b| b.is_ascii_lowercase()) {
        return Bump::None;
    }
    if breaking {
        return Bump::Major;
    }
    match type_name {
        "feat" => Bump::Minor,
        "fix" | "perf" => Bump::Patch,
        _ => Bump::None,
    }
}

fn is_breaking_footer(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:")
}

fn version_value(trimmed: &str) -> Option<String> {
    let rest = trimmed.strip_prefix("version = \"")?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn assign_version(line: &str, new_version: &str) -> String {
    let indent_len = line.len() - line.trim_start().len();
    format!("{}version = \"{new_version}\"", &line[..indent_len])
}

fn replace_inline_version(line: &str, new_version: &str) -> Result<String> {
    const KEY: &str = "version = \"";
    let Some(start) = line.find(KEY) else {
        return Err(Error::Other("stackr-core dependency has no version".into()));
    };
    let value_at = start + KEY.len();
    let Some(end) = line[value_at..].find('"') else {
        return Err(Error::Other(
            "stackr-core dependency version is not quoted".into(),
        ));
    };
    let mut out = String::new();
    out.push_str(&line[..value_at]);
    out.push('=');
    out.push_str(new_version);
    out.push_str(&line[value_at + end..]);
    Ok(out)
}

fn line_parts(line: &str) -> (&str, bool) {
    if let Some(raw) = line.strip_suffix('\n') {
        (raw.strip_suffix('\r').unwrap_or(raw), true)
    } else {
        (line, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_types_pick_the_bump() {
        assert_eq!(commit_bump("fix: crash"), Bump::Patch);
        assert_eq!(commit_bump("perf(gui): draw less"), Bump::Patch);
        assert_eq!(commit_bump("feat: window"), Bump::Minor);
        assert_eq!(commit_bump("feat(gui)!: drop the old flag"), Bump::Major);
        assert_eq!(
            commit_bump("fix: crash\n\nBREAKING CHANGE: flag is gone\n"),
            Bump::Major
        );
        assert_eq!(commit_bump("docs: readme"), Bump::None);
        assert_eq!(commit_bump("ci: shorter"), Bump::None);
        assert_eq!(commit_bump("chore: release v0.0.2"), Bump::None);
        assert_eq!(commit_bump("Merge pull request #1 from x"), Bump::None);
        assert_eq!(
            commit_bump("release v0.5.0 (#23)\n\n* fix(webui): bind\n* feat: window\n"),
            Bump::Minor
        );
        assert_eq!(
            commit_bump("release v0.5.0 (#23)\n\n* docs: only\n* ci: hooks\n"),
            Bump::None
        );
        assert_eq!(
            commit_bump("release v0.5.0 (#1)\n\n- fix: crash\n"),
            Bump::Patch
        );
    }

    #[test]
    fn highest_bump_wins_once() {
        let messages = ["fix: a", "feat: b", "docs: c", "fix: d"];
        assert_eq!(
            next_version("0.0.1", &messages).unwrap().as_deref(),
            Some("0.1.0")
        );
        assert_eq!(
            next_version("0.0.1", &["fix: a", "chore: release v0.0.2"][..])
                .unwrap()
                .as_deref(),
            Some("0.0.2")
        );
        assert_eq!(
            next_version("1.2.3", &["feat!: x"][..]).unwrap().as_deref(),
            Some("2.0.0")
        );
        assert_eq!(
            next_version("0.4.1", &["fix!: x"][..]).unwrap().as_deref(),
            Some("0.5.0")
        );
        assert_eq!(next_version("0.0.1", &["docs: x"][..]).unwrap(), None);
    }

    #[test]
    fn split_commits_drops_the_separator() {
        let log = "\u{1e}feat: one\n\nbody\u{1e}\nfix: two\n";
        assert_eq!(split_commits(log), vec!["feat: one\n\nbody", "fix: two"]);
    }

    const ROOT_TOML: &str = include_str!("../../Cargo.toml");
    const ROOT_VERSION: &str = include_str!("../../../VERSION");
    const NPM_PACKAGE_JSON: &str = include_str!("../../npm/package.json");

    #[test]
    fn version_file_is_the_source_of_truth() {
        let v = version_file_value(ROOT_VERSION).unwrap();
        assert_eq!(workspace_version(ROOT_TOML).unwrap(), v, "Cargo.toml");
        assert!(
            ROOT_TOML.contains(&format!("version = \"={v}\" }}")),
            "stackr-core dependency"
        );
        assert!(
            NPM_PACKAGE_JSON.contains(&format!("\"version\": \"{v}\"")),
            "src/npm/package.json"
        );
        // VERSION is one plain semver line (workspace layout); rewriting it stays that way.
        assert_eq!(ROOT_VERSION.trim(), v, "VERSION is a plain version line");
        let out = rewrite_version_file(ROOT_VERSION, "9.9.9").unwrap();
        assert_eq!(out.trim(), "9.9.9");
        // A file with comments keeps them.
        let commented = rewrite_version_file("# note\n1.2.3\n", "9.9.9").unwrap();
        assert_eq!(commented, "# note\n9.9.9\n");
    }

    #[test]
    fn version_file_needs_one_semver_line() {
        assert_eq!(version_file_value("# c\n\n1.2.3\n").unwrap(), "1.2.3");
        assert!(version_file_value("# only comments\n").is_err());
        assert!(version_file_value("1.2.3\n1.2.4\n").is_err());
        assert!(version_file_value("latest\n").is_err());
    }

    #[test]
    fn rewrite_sets_both_workspace_versions() {
        let toml = ROOT_TOML;
        let current = workspace_version(toml).unwrap();
        let out = rewrite_workspace_version(toml, "9.9.9").unwrap();
        assert_eq!(workspace_version(&out).unwrap(), "9.9.9");
        assert!(out.contains("stackr-core = { path = \"stackr-core\", version = \"=9.9.9\" }"));
        assert!(out.contains("anyhow = \"1.0.105\""));
        assert!(!out.contains(&format!("version = \"{current}\"")));
        let lock = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.lock"),
        )
        .unwrap();
        let lock = rewrite_lock_versions(&lock, "9.9.9").unwrap();
        assert!(lock.contains("name = \"stackr-cli\"\nversion = \"9.9.9\"\n"));
        assert!(lock.contains("name = \"stackr-core\"\nversion = \"9.9.9\"\n"));
        assert!(lock.contains("name = \"stackr-gui\"\nversion = \"9.9.9\"\n"));
        assert!(lock.contains("name = \"stackr-mcp\"\nversion = \"9.9.9\"\n"));
        assert!(lock.contains("name = \"stackr-mcp-server\"\nversion = \"9.9.9\"\n"));
        assert!(lock.contains("name = \"stackr-services\"\nversion = \"9.9.9\"\n"));
        assert!(lock.contains("name = \"stacksafe\"\nversion = \"0.1.4\"\n"));
    }

    #[test]
    fn package_json_version_tracks_the_workspace() {
        let current = workspace_version(ROOT_TOML).unwrap();
        let pkg = NPM_PACKAGE_JSON;
        assert!(pkg.contains(&format!("\"version\": \"{current}\"")));
        let out = rewrite_package_version(pkg, "9.9.9").unwrap();
        assert!(out.contains("\"version\": \"9.9.9\""));
        assert!(!out.contains(&format!("\"version\": \"{current}\"")));
    }
}
