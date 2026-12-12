//! Provider contracts and built-in provider registry.
//!
//! Schema 1 still deserializes into [`Source`]. This module adapts each source
//! variant to a provider without changing the on-disk format.

mod builtin;

use crate::app::{AppDef, Source};
use crate::check::RegistryClient;
use crate::host::HostProfile;
use crate::probe::ProbeCtx;
use crate::source::{Cmd, Resolved};
use crate::state::Owner;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Minimum provider trust accepted by settings. Ordering is least to most trusted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustTier {
    #[default]
    #[serde(alias = "low")]
    Untrusted,
    #[serde(alias = "medium")]
    Community,
    #[serde(alias = "official", alias = "trusted", alias = "high")]
    Verified,
    System,
}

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

    /// Trust tier used by the `providers.min_trust` filter.
    fn trust_tier(&self) -> TrustTier {
        TrustTier::Community
    }

    /// Whether this provider can conceptually run on the host.
    fn supports_host(&self, _host: &HostProfile) -> bool {
        true
    }

    /// Detect provider availability without changing the host.
    fn detect(&self, _host: &HostProfile) -> Detection {
        Detection::Unknown
    }

    /// Detect package ownership of one canonical executable path.
    fn detect_owner(&self, _realpath: &Path, _ctx: &ProbeCtx) -> Option<Owner> {
        None
    }

    /// Validate persisted owner coordinates before cache or command use.
    fn validate_owner(&self, owner: &Owner) -> Result<(), String> {
        (owner.provider == self.id()).then_some(()).ok_or_else(|| {
            format!(
                "owner provider '{}' does not match '{}'",
                owner.provider,
                self.id()
            )
        })
    }

    /// Probe the currently installed owner version without consulting state.
    fn current_version(&self, _owner: &Owner, _ctx: &ProbeCtx) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// Look up the latest version for a detected owner.
    fn check_latest(
        &self,
        _owner: &Owner,
        _ctx: &ProbeCtx,
        _client: &dyn RegistryClient,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// Build an owner-routed update command for an adopted app.
    ///
    /// Returns `Ok(None)` when the provider cannot update in place (check-only).
    /// Returns `Err` when policy blocks the update (for example missing `allow_sudo`).
    fn plan_owner_update(
        &self,
        _owner: &Owner,
        _allow_sudo: &[String],
    ) -> Result<Option<Cmd>, String> {
        Ok(None)
    }

    /// Whether owner updates need sudo (and thus `providers.allow_sudo`).
    fn owner_update_needs_sudo(&self) -> bool {
        false
    }

    /// Source-specific semantic validation errors.
    fn validate(&self, source: &Source, def: &AppDef) -> Vec<String>;

    /// Source defaults before explicit app fields override them.
    fn resolve_defaults(&self, source: &Source, def: &AppDef) -> Resolved;

    /// Resolve source defaults and schema-1 explicit overrides.
    fn resolve(&self, source: &Source, def: &AppDef) -> Resolved {
        crate::source::apply_overrides(def, self.resolve_defaults(source, def))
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
        Source::Dir { .. } => &builtin::DIR,
        Source::Compose { .. } => &builtin::COMPOSE,
        Source::Appimage { .. } => &builtin::APPIMAGE,
        Source::Deb { .. } => &builtin::DEB,
        Source::Flatpak { .. } => &builtin::FLATPAK,
        Source::Apt { .. } => &builtin::APT,
        Source::Dnf { .. } => &builtin::DNF,
        Source::Pacman { .. } => &builtin::PACMAN,
        Source::Apk { .. } => &builtin::APK,
    }
}

/// Built-in providers in stable registry order.
pub fn all() -> &'static [&'static dyn Provider] {
    &builtin::ALL
}

/// Find a provider by its stable id.
pub fn by_id(id: &str) -> Option<&'static dyn Provider> {
    all().iter().copied().find(|provider| provider.id() == id)
}

/// Detect one consistent package owner across all resolved executable paths.
pub fn detect_owner(paths: &[PathBuf], ctx: &ProbeCtx) -> Option<Owner> {
    let mut detected = paths.iter().map(|path| {
        let realpath = path.canonicalize().unwrap_or_else(|_| path.clone());
        all()
            .iter()
            .find_map(|provider| provider.detect_owner(&realpath, ctx))
    });
    let owner = detected.next()??;
    detected
        .all(|candidate| candidate.as_ref() == Some(&owner))
        .then_some(owner)
}

/// Installed package managers that can operate entirely at user level.
///
/// System providers such as apt are intentionally excluded: `stackr init --yes`
/// must not opt into sudo-capable providers.
pub fn detected_user_level_managers(host: &HostProfile) -> Vec<String> {
    ["npm", "cargo", "nix", "flatpak"]
        .into_iter()
        .filter(|id| host.manager_available(id))
        .map(str::to_string)
        .collect()
}

/// Select one explicitly declared coordinate using global preferences.
pub fn select_source<'a>(
    def: &'a AppDef,
    settings: &crate::settings::ProviderSettings,
    host: &HostProfile,
) -> Result<&'a Source, String> {
    select_source_with_override(def, settings, host, None)
}

/// Select one explicitly declared coordinate, with a per-app provider override first.
pub fn select_source_with_override<'a>(
    def: &'a AppDef,
    settings: &crate::settings::ProviderSettings,
    host: &HostProfile,
    provider_override: Option<&str>,
) -> Result<&'a Source, String> {
    if def.schema == 1 {
        let source = def
            .source
            .as_ref()
            .ok_or_else(|| "schema 1 app has no source".to_string());
        return match (source, provider_override) {
            (Ok(source), Some(provider)) if for_source(source).id() != provider => Err(format!(
                "override provider '{provider}' is not declared by this app"
            )),
            (source, _) => source,
        };
    }

    let candidates = def.sources_in_recipe_order().collect::<Vec<_>>();
    let eligible = candidates
        .iter()
        .copied()
        .filter(|source| {
            let provider = for_source(source);
            settings.enabled.iter().any(|id| id == provider.id())
                && provider.trust_tier() >= settings.min_trust
                && provider.supports_host(host)
                && provider.detect(host) == Detection::Available
        })
        .collect::<Vec<_>>();

    if let Some(provider) = provider_override {
        if !candidates
            .iter()
            .any(|source| for_source(source).id() == provider)
        {
            return Err(format!(
                "override provider '{provider}' is not declared by this app"
            ));
        }
        return eligible
            .iter()
            .copied()
            .find(|source| for_source(source).id() == provider)
            .ok_or_else(|| {
                format!(
                    "override provider '{provider}' is not enabled, trusted, and available on this host"
                )
            });
    }

    for preferred in &settings.prefer {
        if let Some(source) = eligible
            .iter()
            .copied()
            .find(|source| for_source(source).id() == preferred)
        {
            return Ok(source);
        }
    }
    eligible.first().copied().ok_or_else(|| {
        let declared = candidates
            .iter()
            .map(|source| source.kind())
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "no declared source is enabled, trusted, and available on this host (declared: {declared})"
        )
    })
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
                runtime: None,
            },
            Source::Dir {
                path: "/opt/tool".into(),
                link_bins: vec!["tool".into()],
            },
            Source::Compose {
                file: "compose.yml".into(),
                project: "tool".into(),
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
                repo: None,
                keyring: None,
            },
            Source::Dnf {
                package: "tool".into(),
            },
            Source::Pacman {
                package: "tool".into(),
            },
            Source::Apk {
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
                "dir",
                "compose",
                "appimage",
                "deb",
                "flatpak",
                "apt",
                "dnf",
                "pacman",
                "apk",
            ]
        );
        assert_eq!(all().len(), sources.len());
    }

    #[test]
    fn providers_use_scanned_manager_availability() {
        let host = test_host(&["npm"]);
        assert_eq!(
            for_source(&Source::Npm {
                package: "x".into()
            })
            .detect(&host),
            Detection::Available
        );
        assert_eq!(
            for_source(&Source::Cargo {
                package: "x".into(),
                locked: true
            })
            .detect(&host),
            Detection::Unavailable
        );
        assert!(
            for_source(&Source::Apt {
                package: "x".into(),
                repo: None,
                keyring: None,
            })
            .supports_host(&host)
        );
        assert_eq!(detected_user_level_managers(&host), ["npm"]);
        assert_eq!(
            detected_user_level_managers(&test_host(&["apt", "flatpak", "nix"])),
            ["nix", "flatpak"]
        );
    }

    fn test_host(managers: &[&str]) -> crate::host::HostProfile {
        crate::host::HostProfile {
            os: "linux".into(),
            arch: "x86_64".into(),
            distro: crate::host::Distro {
                id: "ubuntu".into(),
                id_like: vec!["debian".into()],
                version_id: Some("24.04".into()),
                codename: Some("noble".into()),
            },
            libc: "glibc".into(),
            env: crate::host::HostEnvironment::Bare,
            desktop: None,
            system_manager: Some("systemd".into()),
            managers: managers
                .iter()
                .map(|manager| {
                    (
                        (*manager).to_string(),
                        crate::host::ManagerStatus {
                            available: true,
                            executable: Some(format!("/usr/bin/{manager}")),
                        },
                    )
                })
                .collect(),
            machine_key: "x".repeat(64),
            scanned_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn schema_two_selection_prefers_settings_then_recipe_order() {
        let text = "---\nschema: 2\nlabel: x\nenabled: true\ndescription: d\nexposes: [x]\nsources:\n  cargo: { package: x }\n  npm: { package: x }\n---\n";
        let def = crate::app::parse_app_text(text).unwrap().0;
        let host = test_host(&["cargo", "npm"]);
        let mut settings = crate::settings::ProviderSettings {
            enabled: vec!["cargo".into(), "npm".into()],
            ..Default::default()
        };
        assert_eq!(
            select_source(&def, &settings, &host).unwrap().kind(),
            "cargo"
        );
        settings.prefer = vec!["npm".into()];
        assert_eq!(select_source(&def, &settings, &host).unwrap().kind(), "npm");
        settings.enabled = vec!["cargo".into()];
        assert_eq!(
            select_source(&def, &settings, &host).unwrap().kind(),
            "cargo"
        );
        settings.enabled = vec!["cargo".into(), "npm".into()];
        assert_eq!(
            select_source_with_override(&def, &settings, &host, Some("npm"))
                .unwrap()
                .kind(),
            "npm"
        );
        assert!(
            select_source_with_override(&def, &settings, &host, Some("apt"))
                .unwrap_err()
                .contains("not declared")
        );
        settings.enabled = vec!["cargo".into()];
        assert!(
            select_source_with_override(&def, &settings, &host, Some("npm"))
                .unwrap_err()
                .contains("not enabled, trusted, and available")
        );
        assert!(select_source(&def, &settings, &test_host(&[])).is_err());
        settings.min_trust = TrustTier::Verified;
        assert!(select_source(&def, &settings, &host).is_err());

        let legacy = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: npm, package: x }\n---\n",
        )
        .unwrap()
        .0;
        settings.enabled.clear();
        assert_eq!(
            select_source(&legacy, &settings, &test_host(&[]))
                .unwrap()
                .kind(),
            "npm"
        );
    }

    #[test]
    fn schema_one_fixture_resolve_and_plan_snapshot() {
        let mut resolved = BTreeMap::new();
        let fixture = crate::testutil::Fx::new();
        for (id, fields) in FIXTURES {
            let text = fixture_text(id, fields);
            let def = crate::app::parse_app_text(&text).unwrap().0;
            let source = def.source.as_ref().unwrap();
            assert_eq!(for_source(source).id(), *id);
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
