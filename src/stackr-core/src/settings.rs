//! Global settings: `stackr.yml` (§3). The CLI never auto-writes this file; UIs may save user edits.

use crate::error::{Error, Result};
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
        Ok(s)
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
        assert_eq!(Settings::parse("").unwrap(), Settings::default());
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
}
