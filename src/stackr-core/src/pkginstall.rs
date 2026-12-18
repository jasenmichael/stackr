//! Install desired-state packages without a Markdown recipe (#41).

use crate::app::{AppDef, Expose, Source};
use crate::error::{Error, Result};
use crate::host::HostProfile;
use crate::pkgsearch::{self, SearchBackend, SearchHit};
use crate::plan::{Action, Plan, Step};
use crate::settings::ProviderSettings;
use crate::source::{self, Cmd};
use crate::state::Owner;
use serde::Serialize;

/// How a package name was resolved to a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct PackageResolution {
    pub name: String,
    pub provider: String,
    pub hit: SearchHit,
    pub owner: Owner,
}

/// Walk preferred PMs (then active sources) and pick the first that can provide `name`.
pub fn resolve_package(
    name: &str,
    prefer: &[String],
    host: &HostProfile,
    backends: &[&dyn SearchBackend],
) -> Result<Option<PackageResolution>> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let active = pkgsearch::active_source_ids(host);
    let mut order: Vec<String> = Vec::new();
    for id in prefer {
        if active.contains(&id.as_str()) && !order.iter().any(|x| x == id) {
            order.push(id.clone());
        }
    }
    for id in &active {
        if !order.iter().any(|x| x == id) {
            order.push((*id).to_string());
        }
    }
    resolve_in_order(name, order, host, backends)
}

/// Try each provider in `order` and return the first exact-name hit.
fn resolve_in_order(
    name: &str,
    order: Vec<String>,
    host: &HostProfile,
    backends: &[&dyn SearchBackend],
) -> Result<Option<PackageResolution>> {
    for provider in order {
        let Some(backend) = backends.iter().find(|b| b.id() == provider) else {
            continue;
        };
        let allowed = match backend.gate() {
            pkgsearch::SearchGate::Always => true,
            pkgsearch::SearchGate::HostPresent => host.manager_available(&provider),
        };
        if !allowed {
            continue;
        }
        let hits = backend.search(name)?;
        let hit = hits.into_iter().find(|h| h.name.eq_ignore_ascii_case(name));
        let Some(mut hit) = hit else {
            continue;
        };
        hit.provider = provider.clone();
        hit.manager_installed = host.manager_available(&provider);
        return Ok(Some(PackageResolution {
            name: name.to_string(),
            provider: provider.clone(),
            hit,
            owner: Owner {
                provider: provider.clone(),
                package: name.to_string(),
                reference: None,
            },
        }));
    }
    Ok(None)
}

/// Build a `Source` for a resolved provider + package name.
pub fn source_for(provider: &str, name: &str) -> Result<Source> {
    match provider {
        "npm" => Ok(Source::Npm {
            package: name.to_string(),
        }),
        "cargo" => Ok(Source::Cargo {
            package: name.to_string(),
            locked: true,
        }),
        "nix" => Ok(Source::Nix {
            package: name.to_string(),
        }),
        "apt" => Ok(Source::Apt {
            package: name.to_string(),
            repo: None,
            keyring: None,
        }),
        "dnf" => Ok(Source::Dnf {
            package: name.to_string(),
        }),
        "pacman" => Ok(Source::Pacman {
            package: name.to_string(),
        }),
        "apk" => Ok(Source::Apk {
            package: name.to_string(),
        }),
        "flatpak" => Ok(Source::Flatpak {
            id: name.to_string(),
            remote: None,
            branch: None,
            bin: None,
        }),
        "brew" => Err(Error::Other(
            "brew recipe-free install uses a direct brew command (see plan_install_package)".into(),
        )),
        other => Err(Error::Other(format!(
            "no recipe-free install mapping for provider '{other}'"
        ))),
    }
}

fn def_for(name: &str, source: Source) -> AppDef {
    let sudo = matches!(
        &source,
        Source::Apt { .. } | Source::Dnf { .. } | Source::Pacman { .. } | Source::Apk { .. }
    );
    AppDef {
        schema: 1,
        label: name.to_string(),
        enabled: false,
        pin: None,
        description: format!("desired-state package {name}"),
        category: None,
        tags: vec![],
        repo: None,
        website: None,
        docs: vec![],
        platforms: vec![],
        depends: vec![],
        exposes: vec![Expose::Name(name.to_string())],
        source: Some(source),
        sources: Default::default(),
        version: None,
        version_regex: None,
        check: None,
        install: None,
        pre_install: None,
        setup: None,
        post_install: None,
        env: vec![],
        update: None,
        uninstall: None,
        purge: None,
        sudo,
        timeout: None,
        services: vec![],
    }
}

fn install_cmd_for(provider: &str, name: &str) -> Result<(Cmd, bool)> {
    if provider == "brew" {
        let name_q = source::sh_quote(name);
        return Ok((Cmd::shell(format!("brew install {name_q}")), false));
    }
    let source = source_for(provider, name)?;
    let def = def_for(name, source.clone());
    let resolved = source::resolve_for(&def, &source);
    let cmd = resolved.install.ok_or_else(|| {
        Error::Other(format!(
            "provider '{provider}' has no install command for '{name}'"
        ))
    })?;
    Ok((cmd, def.sudo))
}

/// Whether apply should install the core `nix` app first.
///
/// True when nix is preferred (or enabled) and not present on the host.
pub fn needs_nix_bootstrap(providers: &ProviderSettings, host: &HostProfile) -> bool {
    let wants_nix = providers.prefer.iter().any(|id| id == "nix")
        || providers.enabled.iter().any(|id| id == "nix");
    wants_nix && !host.manager_available("nix")
}

/// Plan a recipe-free install for one package name.
pub fn plan_install_package(
    name: &str,
    providers: &ProviderSettings,
    host: &HostProfile,
    backends: &[&dyn SearchBackend],
) -> Result<Option<(PackageResolution, Plan)>> {
    plan_install_package_via(name, None, providers, host, backends)
}

/// Like [`plan_install_package`], but `only` pins one provider (e.g. the manager a
/// search hit came from). A pinned provider must be an active source on this host;
/// otherwise nothing resolves.
pub fn plan_install_package_via(
    name: &str,
    only: Option<&str>,
    providers: &ProviderSettings,
    host: &HostProfile,
    backends: &[&dyn SearchBackend],
) -> Result<Option<(PackageResolution, Plan)>> {
    let resolved = match only {
        None => resolve_package(name, &providers.prefer, host, backends)?,
        Some(provider) => {
            let name = name.trim();
            let active = pkgsearch::active_source_ids(host);
            if name.is_empty() || !active.contains(&provider) {
                None
            } else {
                resolve_in_order(name, vec![provider.to_string()], host, backends)?
            }
        }
    };
    let Some(resolution) = resolved else {
        return Ok(None);
    };
    let (cmd, sudo) = install_cmd_for(&resolution.provider, &resolution.name)?;
    let mut plan = Plan::default();
    plan.notes.push(format!(
        "install '{name}' via {} (no recipe)",
        resolution.provider
    ));
    if sudo {
        plan.sudo_apps.push(resolution.name.clone());
    }
    plan.steps.push(Step {
        app: resolution.name.clone(),
        action: Action::Install,
        command: cmd,
        reason: format!("desired-state via {}", resolution.provider),
        after: Vec::new(),
        target_version: resolution.hit.version.clone(),
    });
    Ok(Some((resolution, plan)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{Distro, HostEnvironment, HostProfile, ManagerStatus};
    use crate::pkgsearch::{HitKind, SearchGate, SearchHit};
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
        names: Vec<&'static str>,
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
                .names
                .iter()
                .filter(|n| n.eq_ignore_ascii_case(query))
                .map(|n| SearchHit {
                    name: (*n).to_string(),
                    provider: self.id.to_string(),
                    version: Some("1.0.0".into()),
                    description: None,
                    manager_installed: false,
                    kind: HitKind::Registry,
                })
                .collect())
        }
    }

    #[test]
    fn prefer_order_picks_first_provider_that_can_provide() {
        let host = host_with(&[("npm", true), ("cargo", true)]);
        let npm = Fake {
            id: "npm",
            gate: SearchGate::Always,
            names: vec!["left-pad"],
        };
        let cargo = Fake {
            id: "cargo",
            gate: SearchGate::Always,
            names: vec!["left-pad"],
        };
        let prefer = vec!["cargo".into(), "npm".into()];
        let got = resolve_package("left-pad", &prefer, &host, &[&npm, &cargo])
            .unwrap()
            .unwrap();
        assert_eq!(got.provider, "cargo");
    }

    #[test]
    fn needs_nix_bootstrap_when_preferred_and_missing() {
        let host = host_with(&[("nix", false), ("npm", true)]);
        let providers = ProviderSettings {
            prefer: vec!["nix".into(), "npm".into()],
            enabled: vec!["nix".into(), "npm".into()],
            ..ProviderSettings::default()
        };
        assert!(needs_nix_bootstrap(&providers, &host));
        let host2 = host_with(&[("nix", true)]);
        assert!(!needs_nix_bootstrap(&providers, &host2));
    }

    #[test]
    fn plan_install_package_builds_npm_step() {
        let host = host_with(&[("npm", true)]);
        let npm = Fake {
            id: "npm",
            gate: SearchGate::Always,
            names: vec!["cowsay"],
        };
        let providers = ProviderSettings {
            prefer: vec!["npm".into()],
            ..ProviderSettings::default()
        };
        let (res, plan) = plan_install_package("cowsay", &providers, &host, &[&npm])
            .unwrap()
            .unwrap();
        assert_eq!(res.provider, "npm");
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].action, Action::Install);
        assert!(plan.notes[0].contains("no recipe"));
    }

    #[test]
    fn pinned_provider_overrides_prefer_order() {
        let host = host_with(&[("npm", true), ("cargo", true)]);
        let npm = Fake {
            id: "npm",
            gate: SearchGate::Always,
            names: vec!["left-pad"],
        };
        let cargo = Fake {
            id: "cargo",
            gate: SearchGate::Always,
            names: vec!["left-pad"],
        };
        let providers = ProviderSettings {
            prefer: vec!["npm".into(), "cargo".into()],
            ..ProviderSettings::default()
        };
        let (res, _) = plan_install_package_via(
            "left-pad",
            Some("cargo"),
            &providers,
            &host,
            &[&npm, &cargo],
        )
        .unwrap()
        .unwrap();
        assert_eq!(res.provider, "cargo");
        // A pinned provider that cannot supply the name does not fall back to another one.
        let only_npm = Fake {
            id: "cargo",
            gate: SearchGate::Always,
            names: vec![],
        };
        assert!(
            plan_install_package_via(
                "left-pad",
                Some("cargo"),
                &providers,
                &host,
                &[&npm, &only_npm]
            )
            .unwrap()
            .is_none()
        );
        // Unknown / inactive providers resolve to nothing.
        assert!(
            plan_install_package_via(
                "left-pad",
                Some("bogus"),
                &providers,
                &host,
                &[&npm, &cargo]
            )
            .unwrap()
            .is_none()
        );
    }
}
