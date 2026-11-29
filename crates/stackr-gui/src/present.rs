//! Pure view of `stackr` CLI output. No window, no process.

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRow {
    pub id: String,
    pub label: String,
    pub version: Option<String>,
    pub enabled: bool,
    pub installed: bool,
}

#[derive(Deserialize)]
struct RawStatus {
    id: String,
    label: String,
    version: Option<String>,
    enabled: bool,
    installed: bool,
}

/// Parse `stackr list --json`.
pub fn parse_list(json: &str) -> Result<Vec<AppRow>> {
    let raw: Vec<RawStatus> = serde_json::from_str(json).context("stackr list --json")?;
    Ok(raw
        .into_iter()
        .map(|r| AppRow {
            id: r.id,
            label: r.label,
            version: r.version,
            enabled: r.enabled,
            installed: r.installed,
        })
        .collect())
}

/// `sudo needed: <id>` on its own line. Anything else is ordinary output.
pub fn sudo_needed(line: &str) -> Option<&str> {
    let id = line.trim().strip_prefix("sudo needed: ")?.trim();
    if id.is_empty() { None } else { Some(id) }
}

pub fn filter_rows<'a>(rows: &'a [AppRow], query: &str) -> Vec<&'a AppRow> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return rows.iter().collect();
    }
    rows.iter()
        .filter(|r| {
            r.id.to_ascii_lowercase().contains(&q) || r.label.to_ascii_lowercase().contains(&q)
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
      {"id":"jq","label":"jq","description":"d","category":null,"enabled":true,"installed":true,
       "installed_by_stackr":true,"version":"1.8.2","pin":null,"latest":null,"platform_ok":true,
       "valid":true,"errors":[],"notes":[]},
      {"id":"nix","label":"Nix","description":"d","category":null,"enabled":false,"installed":false,
       "installed_by_stackr":false,"version":null,"pin":null,"latest":null,"platform_ok":true,
       "valid":true,"errors":[],"notes":[]}
    ]"#;

    #[test]
    fn list_json_becomes_rows() {
        let rows = parse_list(LIST).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "jq");
        assert_eq!(rows[0].version.as_deref(), Some("1.8.2"));
        assert!(rows[0].installed);
        assert!(!rows[1].enabled);
        assert_eq!(counts(&rows), (2, 1, 1));
    }

    #[test]
    fn search_matches_id_or_label() {
        let rows = parse_list(LIST).unwrap();
        assert_eq!(filter_rows(&rows, "ni").len(), 1);
        assert_eq!(filter_rows(&rows, "JQ").len(), 1);
        assert!(filter_rows(&rows, "nope").is_empty());
    }

    #[test]
    fn only_the_sudo_line_asks_for_a_password() {
        assert_eq!(sudo_needed("sudo needed: nix"), Some("nix"));
        assert_eq!(sudo_needed("  sudo needed: docker  "), Some("docker"));
        assert_eq!(sudo_needed("sudo needed:"), None);
        assert_eq!(sudo_needed("[nix] installing"), None);
        assert_eq!(sudo_reply("s3cret"), "s3cret\n");
    }
}
