//! Cross-provider package search for desired-state installs (#41).
//!
//! Policy:
//! - **Host / distro PMs** (`apt`, `dnf`, `pacman`, `apk`): search only when that
//!   manager is already on the host.
//! - **Portable PMs** (`nix`, `brew`, `npm`, `cargo`, `flatpak`): always included
//!   in search when they have a searchable index / API, even if not installed yet
//!   (stackr can install them as core apps).
//! - **Custom recipes**: matching app ids/labels appear so non-PM packages show up.

use crate::error::Result;
use crate::host::HostProfile;
use crate::registry::Registry;
use serde::Serialize;

/// Why a search backend participates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchGate {
    /// Only when `HostProfile` says the manager binary is available.
    HostPresent,
    /// Always offer results (manager may be installed later via core apps).
    Always,
}

/// One search hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct SearchHit {
    pub name: String,
    pub provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether that package manager is currently on PATH.
    pub manager_installed: bool,
    /// `registry` = PM index; `recipe` = local/custom app file.
    pub kind: HitKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HitKind {
    Registry,
    Recipe,
}

/// A searchable backend (real HTTP/CLI or test fake).
pub trait SearchBackend: Send + Sync {
    fn id(&self) -> &'static str;
    fn gate(&self) -> SearchGate;
    fn search(&self, query: &str) -> Result<Vec<SearchHit>>;
}

/// Built-in source ids and gates.
pub fn builtin_source_meta() -> &'static [(&'static str, SearchGate)] {
    &[
        ("apt", SearchGate::HostPresent),
        ("dnf", SearchGate::HostPresent),
        ("pacman", SearchGate::HostPresent),
        ("apk", SearchGate::HostPresent),
        ("nix", SearchGate::Always),
        ("brew", SearchGate::Always),
        ("npm", SearchGate::Always),
        ("cargo", SearchGate::Always),
        ("flatpak", SearchGate::Always),
    ]
}

/// Which builtin sources should run for this host.
pub fn active_source_ids(host: &HostProfile) -> Vec<&'static str> {
    builtin_source_meta()
        .iter()
        .filter(|(id, gate)| match gate {
            SearchGate::Always => true,
            SearchGate::HostPresent => host.manager_available(id),
        })
        .map(|(id, _)| *id)
        .collect()
}

/// Run enabled backends + recipe catalog matches.
pub fn search(
    query: &str,
    host: &HostProfile,
    backends: &[&dyn SearchBackend],
    registry: Option<&Registry>,
) -> Result<Vec<SearchHit>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let active: std::collections::BTreeSet<&str> = active_source_ids(host).into_iter().collect();
    let mut out = Vec::new();
    for backend in backends {
        let id = backend.id();
        let allowed = match backend.gate() {
            SearchGate::Always => active.contains(id) || builtin_is_always(id),
            SearchGate::HostPresent => host.manager_available(id),
        };
        if !allowed {
            continue;
        }
        let installed = host.manager_available(id);
        for mut hit in backend.search(q)? {
            hit.manager_installed = installed;
            hit.provider = id.to_string();
            hit.kind = HitKind::Registry;
            out.push(hit);
        }
    }
    if let Some(reg) = registry {
        out.extend(recipe_hits(q, reg));
    }
    Ok(out)
}

fn builtin_is_always(id: &str) -> bool {
    builtin_source_meta()
        .iter()
        .any(|(sid, gate)| *sid == id && *gate == SearchGate::Always)
}

fn recipe_hits(query: &str, registry: &Registry) -> Vec<SearchHit> {
    let q = query.to_ascii_lowercase();
    let mut hits = Vec::new();
    for app in registry.apps.values() {
        let id = app.id.to_ascii_lowercase();
        let label = app.def.label.to_ascii_lowercase();
        let desc = app.def.description.to_ascii_lowercase();
        if id.contains(&q) || label.contains(&q) || desc.contains(&q) {
            hits.push(SearchHit {
                name: app.id.clone(),
                provider: "recipe".into(),
                version: None,
                description: Some(app.def.label.clone()),
                manager_installed: true,
                kind: HitKind::Recipe,
            });
        }
    }
    hits
}

/// Exact-name probe backends for npm/cargo/nix (existence via latest lookup).
/// Used when HTTP registries are configured; unit tests inject fakes instead.
pub mod probes {
    use super::{HitKind, SearchBackend, SearchGate, SearchHit};
    use crate::check::RegistryClient;
    use crate::error::{Error, Result};

    pub struct NpmExact<'a> {
        pub client: &'a dyn RegistryClient,
    }
    pub struct CargoExact<'a> {
        pub client: &'a dyn RegistryClient,
    }
    pub struct NixExact<'a> {
        pub client: &'a dyn RegistryClient,
    }

    impl SearchBackend for NpmExact<'_> {
        fn id(&self) -> &'static str {
            "npm"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::Always
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            match self.client.npm_latest(query) {
                Ok(version) => Ok(vec![SearchHit {
                    name: query.to_string(),
                    provider: "npm".into(),
                    version: Some(version),
                    description: None,
                    manager_installed: false,
                    kind: HitKind::Registry,
                }]),
                Err(_) => Ok(Vec::new()),
            }
        }
    }

    impl SearchBackend for CargoExact<'_> {
        fn id(&self) -> &'static str {
            "cargo"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::Always
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            match self.client.crates_latest(query) {
                Ok(version) => Ok(vec![SearchHit {
                    name: query.to_string(),
                    provider: "cargo".into(),
                    version: Some(version),
                    description: None,
                    manager_installed: false,
                    kind: HitKind::Registry,
                }]),
                Err(_) => Ok(Vec::new()),
            }
        }
    }

    impl SearchBackend for NixExact<'_> {
        fn id(&self) -> &'static str {
            "nix"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::Always
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            match self.client.nixhub_latest(query) {
                Ok(version) => Ok(vec![SearchHit {
                    name: query.to_string(),
                    provider: "nix".into(),
                    version: Some(version),
                    description: None,
                    manager_installed: false,
                    kind: HitKind::Registry,
                }]),
                Err(_) => Ok(Vec::new()),
            }
        }
    }

    type LineParse = fn(&str) -> Option<(String, Option<String>)>;

    fn host_cli_search(
        provider: &'static str,
        program: &str,
        args: &[&str],
        query: &str,
        parse: LineParse,
    ) -> Result<Vec<SearchHit>> {
        let out = std::process::Command::new(program)
            .args(args)
            .arg(query)
            .output()
            .map_err(|e| Error::Other(format!("{provider} search ({program}): {e}")))?;
        if !out.status.success() {
            return Ok(Vec::new());
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut hits = Vec::new();
        for line in text.lines().take(25) {
            let Some((name, desc)) = parse(line.trim()) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            hits.push(SearchHit {
                name,
                provider: provider.into(),
                version: None,
                description: desc,
                manager_installed: true,
                kind: HitKind::Registry,
            });
        }
        Ok(hits)
    }

    fn parse_dash_desc(line: &str) -> Option<(String, Option<String>)> {
        if line.is_empty() {
            return None;
        }
        Some(match line.split_once(" - ") {
            Some((n, d)) => (n.trim().to_string(), Some(d.trim().to_string())),
            None => (line.to_string(), None),
        })
    }

    /// Host apt via `apt-cache search --names-only` when apt is present.
    pub struct AptCache;
    impl SearchBackend for AptCache {
        fn id(&self) -> &'static str {
            "apt"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::HostPresent
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            host_cli_search(
                "apt",
                "/usr/bin/apt-cache",
                &["search", "--names-only"],
                query,
                parse_dash_desc,
            )
        }
    }

    /// Host dnf via `dnf search -q` when present.
    pub struct DnfSearch;
    impl SearchBackend for DnfSearch {
        fn id(&self) -> &'static str {
            "dnf"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::HostPresent
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            host_cli_search(
                "dnf",
                "/usr/bin/dnf",
                &["search", "-q"],
                query,
                parse_dash_desc,
            )
        }
    }

    /// Host pacman via `pacman -Ssq` when present.
    pub struct PacmanSearch;
    impl SearchBackend for PacmanSearch {
        fn id(&self) -> &'static str {
            "pacman"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::HostPresent
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            host_cli_search("pacman", "/usr/bin/pacman", &["-Ssq"], query, |line| {
                if line.is_empty() {
                    None
                } else {
                    Some((line.to_string(), None))
                }
            })
        }
    }

    /// Host apk via `apk search -q` when present.
    pub struct ApkSearch;
    impl SearchBackend for ApkSearch {
        fn id(&self) -> &'static str {
            "apk"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::HostPresent
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            host_cli_search("apk", "/sbin/apk", &["search", "-q"], query, |line| {
                if line.is_empty() {
                    None
                } else {
                    Some((line.to_string(), None))
                }
            })
        }
    }

    /// Brew via `brew search --formula --desc` when brew is on PATH; empty offline.
    pub struct BrewExact;

    impl SearchBackend for BrewExact {
        fn id(&self) -> &'static str {
            "brew"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::Always
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            let out = std::process::Command::new("brew")
                .args(["search", "--formula", query])
                .output();
            let Ok(out) = out else {
                return Ok(Vec::new());
            };
            if !out.status.success() {
                return Ok(Vec::new());
            }
            let text = String::from_utf8_lossy(&out.stdout);
            let mut hits = Vec::new();
            for line in text.lines().take(25) {
                let name = line.trim();
                if name.is_empty() {
                    continue;
                }
                hits.push(SearchHit {
                    name: name.to_string(),
                    provider: "brew".into(),
                    version: None,
                    description: None,
                    manager_installed: false,
                    kind: HitKind::Registry,
                });
            }
            Ok(hits)
        }
    }

    /// Flatpak via `flatpak search` when available; empty otherwise.
    pub struct FlatpakExact;

    impl SearchBackend for FlatpakExact {
        fn id(&self) -> &'static str {
            "flatpak"
        }
        fn gate(&self) -> SearchGate {
            SearchGate::Always
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            let out = std::process::Command::new("flatpak")
                .args(["search", query])
                .output();
            let Ok(out) = out else {
                return Ok(Vec::new());
            };
            if !out.status.success() {
                return Ok(Vec::new());
            }
            let text = String::from_utf8_lossy(&out.stdout);
            let mut hits = Vec::new();
            for line in text.lines().skip(1).take(25) {
                // Application Name  Description  Application ID  Version  Branch  Remotes
                let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
                if cols.len() < 3 {
                    continue;
                }
                let id = cols[2];
                if id.is_empty() {
                    continue;
                }
                hits.push(SearchHit {
                    name: id.to_string(),
                    provider: "flatpak".into(),
                    version: cols.get(3).map(|s| (*s).to_string()),
                    description: Some(cols[0].to_string()),
                    manager_installed: false,
                    kind: HitKind::Registry,
                });
            }
            Ok(hits)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{Distro, HostEnvironment, HostProfile, ManagerStatus};
    use chrono::Utc;
    use std::collections::BTreeMap;

    fn host_with(managers: &[(&str, bool)]) -> HostProfile {
        let mut map = BTreeMap::new();
        for (id, available) in managers {
            map.insert(
                (*id).to_string(),
                ManagerStatus {
                    available: *available,
                    executable: available.then(|| format!("/usr/bin/{id}")),
                },
            );
        }
        HostProfile {
            os: "linux".into(),
            arch: "x86_64".into(),
            distro: Distro {
                id: "ubuntu".into(),
                id_like: vec!["debian".into()],
                version_id: Some("24.04".into()),
                codename: None,
            },
            libc: "gnu".into(),
            env: HostEnvironment::Bare,
            desktop: None,
            system_manager: Some("apt".into()),
            managers: map,
            machine_key: "test".into(),
            scanned_at: Utc::now(),
        }
    }

    struct Fake {
        id: &'static str,
        gate: SearchGate,
        hits: Vec<&'static str>,
    }

    impl SearchBackend for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn gate(&self) -> SearchGate {
            self.gate
        }
        fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
            Ok(self
                .hits
                .iter()
                .filter(|n| n.contains(query))
                .map(|n| SearchHit {
                    name: (*n).to_string(),
                    provider: self.id.to_string(),
                    version: None,
                    description: None,
                    manager_installed: false,
                    kind: HitKind::Registry,
                })
                .collect())
        }
    }

    #[test]
    fn host_pms_only_when_present_portable_always() {
        let host = host_with(&[("apt", true), ("dnf", false), ("nix", false)]);
        let ids = active_source_ids(&host);
        assert!(ids.contains(&"apt"));
        assert!(!ids.contains(&"dnf"));
        assert!(ids.contains(&"nix"));
        assert!(ids.contains(&"brew"));
        assert!(ids.contains(&"npm"));
        assert!(ids.contains(&"cargo"));
        assert!(ids.contains(&"flatpak"));
    }

    #[test]
    fn search_skips_absent_host_pm_but_keeps_portable() {
        let host = host_with(&[("apt", false)]);
        let apt = Fake {
            id: "apt",
            gate: SearchGate::HostPresent,
            hits: vec!["ripgrep"],
        };
        let nix = Fake {
            id: "nix",
            gate: SearchGate::Always,
            hits: vec!["ripgrep"],
        };
        let hits = search("ripgrep", &host, &[&apt, &nix], None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].provider, "nix");
        assert!(!hits[0].manager_installed);
    }

    #[test]
    fn search_includes_apt_when_present() {
        let host = host_with(&[("apt", true)]);
        let apt = Fake {
            id: "apt",
            gate: SearchGate::HostPresent,
            hits: vec!["jq"],
        };
        let hits = search("jq", &host, &[&apt], None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].provider, "apt");
        assert!(hits[0].manager_installed);
    }
}
