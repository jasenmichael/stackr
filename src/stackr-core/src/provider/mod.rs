//! Provider contracts and built-in provider registry.
//!
//! Schema 1 still deserializes into [`Source`]. This module adapts each source
//! variant to a provider without changing the on-disk format.

mod builtin;

use crate::app::{AppDef, Source};
use crate::platform::Platform;
use crate::source::Resolved;

/// Result of a provider availability check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detection {
    /// Host scanning has not determined availability.
    Unknown,
    /// Provider is available on the host.
    Available,
    /// Provider is not available on the host.
    Unavailable,
}

/// Install-source behavior behind a stable provider boundary.
pub trait Provider: Send + Sync {
    /// Stable source/provider id used by app YAML.
    fn id(&self) -> &'static str;

    /// Whether this provider can conceptually run on the host.
    ///
    /// Existing providers return true to preserve schema-1 behavior. Host-aware
    /// filtering arrives with the host scan, not this refactor.
    fn supports_host(&self, _host: &Platform) -> bool {
        true
    }

    /// Detect provider availability without changing the host.
    ///
    /// Detection remains inert until host scanning is implemented.
    fn detect(&self, _host: &Platform) -> Detection {
        Detection::Unknown
    }

    /// Source-specific semantic validation errors.
    fn validate(&self, def: &AppDef) -> Vec<String>;

    /// Source defaults before explicit app fields override them.
    fn resolve_defaults(&self, def: &AppDef) -> Resolved;

    /// Resolve source defaults and schema-1 explicit overrides.
    fn resolve(&self, def: &AppDef) -> Resolved {
        crate::source::apply_overrides(def, self.resolve_defaults(def))
    }
}

/// Provider for a schema-1 source.
pub fn for_source(source: &Source) -> &'static dyn Provider {
    match source {
        Source::Script => &builtin::SCRIPT,
        Source::Npm { .. } => &builtin::NPM,
        Source::Cargo { .. } => &builtin::CARGO,
        Source::GithubRelease { .. } => &builtin::GITHUB_RELEASE,
        Source::Nix { .. } => &builtin::NIX,
        Source::Repo { .. } => &builtin::REPO,
        Source::Appimage { .. } => &builtin::APPIMAGE,
        Source::Deb { .. } => &builtin::DEB,
        Source::Flatpak { .. } => &builtin::FLATPAK,
        Source::Apt { .. } => &builtin::APT,
    }
}

/// Built-in providers in stable registry order.
pub fn all() -> &'static [&'static dyn Provider] {
    &builtin::ALL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AssetSpec, BinSpec, Source};
    use std::collections::BTreeMap;

    const FIXTURES: &[(&str, &str)] = &[
        (
            "script",
            "exposes: [stackr-fixture-script]\nsource: { type: script }\nversion: stackr-fixture-script --version\ninstall: echo install-script\nuninstall: echo uninstall-script\n",
        ),
        (
            "npm",
            "pin: \"1.2.3\"\nexposes: [stackr-fixture-npm]\nsource: { type: npm, package: \"@example/tool\" }\n",
        ),
        (
            "cargo",
            "pin: \"2.3.4\"\nexposes: [stackr-fixture-cargo]\nsource: { type: cargo, package: example-tool, locked: false }\n",
        ),
        (
            "github-release",
            "pin: v3.4.5\nexposes: [stackr-fixture-github]\nsource: { type: github-release, repo: acme/tool, asset: \"tool-{arch}.tar.gz\", bin: stackr-fixture-github }\n",
        ),
        (
            "nix",
            "exposes: [stackr-fixture-nix]\nsource: { type: nix, package: example-tool }\n",
        ),
        (
            "repo",
            "exposes: [stackr-fixture-repo]\nsource: { type: repo, url: \"https://github.com/acme/tool.git\", ref: v4.5.6, path: \"~/src/provider fixture\" }\n",
        ),
        (
            "appimage",
            "exposes: [stackr-fixture-appimage]\nsource: { type: appimage, url: \"https://example.com/tool-{arch}.AppImage\", bin: stackr-fixture-appimage }\n",
        ),
        (
            "deb",
            "exposes: [stackr-fixture-deb]\nsource: { type: deb, url: \"https://example.com/tool-{arch}.deb\", bin: stackr-fixture-deb }\n",
        ),
        (
            "flatpak",
            "exposes: [stackr-fixture-flatpak]\nsource: { type: flatpak, id: org.example.Tool, remote: flathub, branch: stable, bin: stackr-fixture-flatpak }\n",
        ),
        (
            "apt",
            "exposes: [stackr-fixture-apt]\nsource: { type: apt, package: example-tool }\nsudo: true\n",
        ),
    ];

    fn fixture_text(id: &str, fields: &str) -> String {
        format!(
            "---\nschema: 1\nlabel: {id}\nenabled: false\ndescription: provider fixture\n{fields}---\n"
        )
    }

    fn sort_json(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                for value in map.values_mut() {
                    sort_json(value);
                }
                map.sort_keys();
            }
            serde_json::Value::Array(values) => {
                for value in values {
                    sort_json(value);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn registry_wraps_every_schema_one_source() {
        let sources = [
            Source::Script,
            Source::Npm {
                package: "pkg".into(),
            },
            Source::Cargo {
                package: "crate".into(),
                locked: true,
            },
            Source::GithubRelease {
                repo: "owner/repo".into(),
                asset: AssetSpec::One("asset".into()),
                bin: BinSpec::One("tool".into()),
            },
            Source::Nix {
                package: "pkg".into(),
            },
            Source::Repo {
                url: Some("https://example.com/repo".into()),
                git_ref: None,
                path: None,
            },
            Source::Appimage {
                url: AssetSpec::One("https://example.com/tool.AppImage".into()),
                bin: BinSpec::One("tool".into()),
                checksum: None,
            },
            Source::Deb {
                url: AssetSpec::One("https://example.com/tool.deb".into()),
                bin: BinSpec::One("tool".into()),
                checksum: None,
            },
            Source::Flatpak {
                id: "org.example.Tool".into(),
                remote: None,
                branch: None,
                bin: None,
            },
            Source::Apt {
                package: "tool".into(),
            },
        ];
        let ids: Vec<_> = sources
            .iter()
            .map(|source| for_source(source).id())
            .collect();
        assert_eq!(
            ids,
            [
                "script",
                "npm",
                "cargo",
                "github-release",
                "nix",
                "repo",
                "appimage",
                "deb",
                "flatpak",
                "apt",
            ]
        );
        assert_eq!(all().len(), sources.len());
    }

    #[test]
    fn detection_is_an_inert_hook_until_host_scan_exists() {
        let host = crate::platform::Platform {
            os: "linux",
            arch: "x86_64",
        };
        for provider in all() {
            assert!(provider.supports_host(&host));
            assert_eq!(provider.detect(&host), Detection::Unknown);
        }
    }

    #[test]
    fn schema_one_fixture_resolve_and_plan_snapshot() {
        let mut resolved = BTreeMap::new();
        let fixture = crate::testutil::Fx::new();
        for (id, fields) in FIXTURES {
            let text = fixture_text(id, fields);
            let def = crate::app::parse_app_text(&text).unwrap().0;
            assert_eq!(for_source(&def.source).id(), *id);
            resolved.insert(*id, crate::source::resolve(&def));

            let dir = fixture.tmp.path().join("s/apps").join(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("{id}.md")), text).unwrap();
        }

        let stackr = fixture.open();
        let ids = FIXTURES
            .iter()
            .map(|(id, _)| (*id).to_string())
            .collect::<Vec<_>>();
        let plan = stackr
            .plan_install(&ids, &crate::planner::InstallOpts { force: true })
            .unwrap();
        let mut snapshot = serde_json::json!({
            "resolved": resolved,
            "plan": plan,
        });
        sort_json(&mut snapshot);
        let actual = serde_json::to_string_pretty(&snapshot).unwrap();

        assert_eq!(actual, include_str!("fixtures/schema-one.json").trim_end());
    }
}
