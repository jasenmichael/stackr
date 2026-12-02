//! Classify whether an on-PATH install matches what the recipe would place.

use crate::app::{App, Source};
use crate::probe;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// How the live install relates to the recipe’s expected layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Paths look like stackr’s recipe would produce — safe to claim.
    Compatible,
    /// Paths look like a different install method — require `--reinstall` to take over.
    Foreign,
    /// Not enough signal (script sources, odd prefixes) — claim allowed, reinstall optional.
    Unknown,
}

impl Kind {
    /// Stable label for notes / UI.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compatible => "compatible",
            Self::Foreign => "foreign",
            Self::Unknown => "unknown",
        }
    }
}

/// Provenance result for one app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Provenance {
    pub kind: Kind,
    pub reason: String,
    /// Resolved PATH locations for PATH exposes (command → path).
    pub locations: Vec<(String, PathBuf)>,
}

impl Provenance {
    /// `compatible` / `foreign` / `unknown`.
    pub fn kind_label(&self) -> &'static str {
        self.kind.as_str()
    }
}

/// Classify an app that is already on PATH.
pub fn classify(app: &App, path: &str) -> Provenance {
    let locations: Vec<(String, PathBuf)> = probe::locate_exposes(app, path)
        .into_iter()
        .filter_map(|(c, p)| p.map(|p| (c, p)))
        .collect();
    if locations.is_empty() {
        return Provenance {
            kind: Kind::Unknown,
            reason: "no PATH exposes resolved".into(),
            locations,
        };
    }
    let home = dirs_home();
    let (kind, reason) = match &app.def.source {
        Source::Npm { .. } => classify_npm(&locations, home.as_deref()),
        Source::Cargo { .. } => classify_prefix(&locations, home.as_deref(), ".cargo/bin", "cargo"),
        Source::GithubRelease { .. } => {
            classify_prefix(&locations, home.as_deref(), ".local/bin", "github-release")
        }
        Source::Devbox { .. } => classify_devbox(&locations, home.as_deref()),
        Source::Script | Source::Repo { .. } => (
            Kind::Unknown,
            format!(
                "source type '{}' has no fixed bin dir; claim allowed, prefer --reinstall for a clean layout",
                app.def.source.kind()
            ),
        ),
    };
    Provenance {
        kind,
        reason,
        locations,
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn classify_prefix(
    locations: &[(String, PathBuf)],
    home: Option<&Path>,
    rel: &str,
    label: &str,
) -> (Kind, String) {
    let Some(home) = home else {
        return (
            Kind::Unknown,
            format!("cannot resolve $HOME for {label} check"),
        );
    };
    let want = home.join(rel);
    if locations.iter().all(|(_, p)| p.starts_with(&want)) {
        (
            Kind::Compatible,
            format!("all PATH exposes under {}", want.display()),
        )
    } else {
        let odd: Vec<_> = locations
            .iter()
            .filter(|(_, p)| !p.starts_with(&want))
            .map(|(c, p)| format!("{c}={}", p.display()))
            .collect();
        (
            Kind::Foreign,
            format!(
                "expected under {} for {label}; found {}",
                want.display(),
                odd.join(", ")
            ),
        )
    }
}

fn classify_npm(locations: &[(String, PathBuf)], home: Option<&Path>) -> (Kind, String) {
    let Some(home) = home else {
        return (Kind::Unknown, "cannot resolve $HOME for npm check".into());
    };
    let global = home.join(".npm-global");
    let ok = locations.iter().all(|(_, p)| {
        p.starts_with(&global) || p.components().any(|c| c.as_os_str() == "node_modules")
    });
    if ok {
        (
            Kind::Compatible,
            format!(
                "PATH exposes under {} or a node_modules tree",
                global.display()
            ),
        )
    } else {
        let odd: Vec<_> = locations
            .iter()
            .map(|(c, p)| format!("{c}={}", p.display()))
            .collect();
        (
            Kind::Foreign,
            format!(
                "npm recipe expects ~/.npm-global (or node_modules); found {}",
                odd.join(", ")
            ),
        )
    }
}

fn classify_devbox(locations: &[(String, PathBuf)], home: Option<&Path>) -> (Kind, String) {
    let nix_store = Path::new("/nix/store");
    let all_nix = locations.iter().all(|(_, p)| p.starts_with(nix_store));
    if all_nix {
        return (
            Kind::Compatible,
            "PATH exposes resolve into /nix/store (devbox/nix profile)".into(),
        );
    }
    if let Some(home) = home {
        let virtenv = home.join(".local/share/devbox");
        if locations.iter().all(|(_, p)| p.starts_with(&virtenv)) {
            return (
                Kind::Compatible,
                format!("PATH exposes under {}", virtenv.display()),
            );
        }
    }
    (
        Kind::Unknown,
        "devbox paths not clearly under /nix/store or ~/.local/share/devbox".into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::parse_app_text;

    fn app_with(source_yaml: &str, exposes: &str) -> App {
        let t = format!(
            "---\nschema: 1\nlabel: T\nenabled: false\ndescription: d\n{exposes}\nsource: {source_yaml}\nversion: t\ninstall: i\nuninstall: u\n---\n"
        );
        let (def, body) = parse_app_text(&t).unwrap();
        App {
            id: "t".into(),
            dir: PathBuf::from("/tmp/t"),
            file: PathBuf::from("/tmp/t/t.md"),
            raw: t,
            def,
            body,
        }
    }

    #[test]
    fn npm_under_global_is_compatible() {
        let app = app_with("{ type: npm, package: x }", "exposes: [x]");
        let home = tempfile::tempdir().unwrap();
        // SAFETY: test-only HOME override for path classification.
        unsafe { std::env::set_var("HOME", home.path()) };
        let bin = home.path().join(".npm-global/bin/x");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let p = classify(
            &app,
            &format!("{}:/usr/bin", home.path().join(".npm-global/bin").display()),
        );
        assert_eq!(p.kind, Kind::Compatible, "{p:?}");
    }

    #[test]
    fn cargo_outside_cargo_bin_is_foreign() {
        let app = app_with("{ type: cargo, package: x }", "exposes: [x]");
        let home = tempfile::tempdir().unwrap();
        // SAFETY: test-only HOME override for path classification.
        unsafe { std::env::set_var("HOME", home.path()) };
        let bin = home.path().join("elsewhere/x");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let p = classify(
            &app,
            &format!("{}:/usr/bin", home.path().join("elsewhere").display()),
        );
        assert_eq!(p.kind, Kind::Foreign, "{p:?}");
    }
}
