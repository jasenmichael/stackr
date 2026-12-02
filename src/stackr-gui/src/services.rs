//! Services as the window shows them: `stackr services list`
//! (TSV `id\\tstatus` or `id\\tstatus\\tkind`). Pure, no window.

use anyhow::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRow {
    pub id: String,
    /// `running` or `stopped` (and any other status the manager prints).
    pub status: String,
    /// `host` or `app` (empty if older CLI omitted the column).
    pub kind: String,
}

impl ServiceRow {
    pub fn running(&self) -> bool {
        self.status == "running"
    }

    pub fn is_app(&self) -> bool {
        self.kind == "app" || (self.kind.is_empty() && self.id.contains('/'))
    }

    pub fn is_core(&self) -> bool {
        self.kind == "core" || (self.kind.is_empty() && self.id == "mcp-server")
    }

    /// App id when this row is `app/svc`; else None.
    pub fn app_id(&self) -> Option<&str> {
        if self.is_app() {
            self.id.split_once('/').map(|(a, _)| a)
        } else {
            None
        }
    }
}

/// Parse `stackr services list` stdout: `id\\tstatus` or `id\\tstatus\\tkind`.
pub fn parse_services(text: &str) -> Result<Vec<ServiceRow>> {
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('\t');
        let id = parts.next().map(str::trim).unwrap_or("");
        let status = parts.next().map(str::trim).unwrap_or("");
        let kind = parts.next().map(str::trim).unwrap_or("");
        if id.is_empty() {
            anyhow::bail!("services list line {}: empty id", i + 1);
        }
        if status.is_empty() && kind.is_empty() && !line.contains('\t') {
            anyhow::bail!(
                "services list line {}: expected id\\tstatus, got {line:?}",
                i + 1
            );
        }
        let _ = parts.next(); // ignore trailing columns
        let kind = if kind.is_empty() {
            if id.contains('/') {
                "app".into()
            } else if id == "mcp-server" {
                "core".into()
            } else {
                "standalone".into()
            }
        } else if kind == "host" {
            // Older stackr-services printed "host".
            "standalone".into()
        } else {
            kind.to_string()
        };
        rows.push(ServiceRow {
            id: id.to_string(),
            status: if status.is_empty() {
                "unknown".into()
            } else {
                status.to_string()
            },
            kind,
        });
    }
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tsv_rows() {
        let rows = parse_services("demo\trunning\napi\tstopped\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "api");
        assert!(!rows[0].running());
        assert_eq!(rows[0].kind, "standalone");
        assert_eq!(rows[1].id, "demo");
        assert!(rows[1].running());
    }

    #[test]
    fn parse_kind_column() {
        let rows =
            parse_services("demo\trunning\tstandalone\nopencode/default\tstopped\tapp\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "demo");
        assert_eq!(rows[0].kind, "standalone");
        assert_eq!(rows[1].id, "opencode/default");
        assert!(rows[1].is_app());
        assert_eq!(rows[1].app_id(), Some("opencode"));
    }

    #[test]
    fn parse_legacy_host_kind() {
        let rows = parse_services("demo\trunning\thost\n").unwrap();
        assert_eq!(rows[0].kind, "standalone");
    }

    #[test]
    fn empty_list_ok() {
        assert!(parse_services("").unwrap().is_empty());
        assert!(parse_services("\n  \n").unwrap().is_empty());
    }

    #[test]
    fn bad_line_errors() {
        assert!(parse_services("no-tab-here\n").is_err());
    }
}
