//! Host services as the window shows them: `stackr services list` (TSV `id\tstatus`).
//! Pure, no window.

use anyhow::{Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRow {
    pub id: String,
    /// `running` or `stopped` (and any other status the manager prints).
    pub status: String,
}

impl ServiceRow {
    pub fn running(&self) -> bool {
        self.status == "running"
    }
}

/// Parse `stackr services list` stdout: one `id\\tstatus` line per service.
pub fn parse_services(text: &str) -> Result<Vec<ServiceRow>> {
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (id, status) = line.split_once('\t').with_context(|| {
            format!(
                "services list line {}: expected id\\tstatus, got {line:?}",
                i + 1
            )
        })?;
        let id = id.trim();
        let status = status.trim();
        if id.is_empty() {
            anyhow::bail!("services list line {}: empty id", i + 1);
        }
        rows.push(ServiceRow {
            id: id.to_string(),
            status: if status.is_empty() {
                "unknown".into()
            } else {
                status.to_string()
            },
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
        assert_eq!(rows[1].id, "demo");
        assert!(rows[1].running());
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
