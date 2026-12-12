//! Per-app user settings: `$STACKR_DIR/config/apps/<id>.yml`.
//!
//! The app md remains the source of truth for the recipe and `services:`.
//! This file holds overrides and local-only fields. Core sync never writes it.

use crate::app::AppDef;
use crate::dirs::Layout;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// User settings for one app (allowlisted fields only).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AppUserConfig {
    /// Working directory for services (`~` allowed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Process environment for services (not shell-rc `env:` lines on the md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub service_env: BTreeMap<String, String>,
    /// Per-service overrides; each `id` must exist on the md.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<ServiceOverride>,
}

/// Override fields for one service declared in the app md.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceOverride {
    /// Must match a `services[].id` on the app md.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// Load user settings if the file exists; missing file → defaults.
pub fn load(path: &Path) -> Result<AppUserConfig> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AppUserConfig::default()),
        Err(e) => Err(Error::Io {
            path: path.to_path_buf(),
            source: e,
        }),
    }
}

/// Parse user settings YAML.
pub fn parse(text: &str) -> Result<AppUserConfig> {
    serde_saphyr::from_str(text).map_err(|e| Error::Other(format!("invalid user config: {e}")))
}

/// Load from `$STACKR_DIR/config/apps/<id>.yml`.
pub fn load_for(layout: &Layout, id: &str) -> Result<AppUserConfig> {
    load(&layout.app_user_config(id))
}

/// Apply user settings onto a recipe `AppDef`. Errors if a service id is unknown.
pub fn merge(def: &AppDef, user: &AppUserConfig) -> Result<AppDef> {
    let mut out = def.clone();
    for ov in &user.services {
        let Some(svc) = out.services.iter_mut().find(|s| s.id == ov.id) else {
            return Err(Error::Other(format!(
                "user config services id '{}' is not declared on the app",
                ov.id
            )));
        };
        if let Some(p) = ov.port {
            svc.port = Some(p);
        }
        if let Some(u) = &ov.url {
            svc.url = Some(u.clone());
        }
        if let Some(c) = &ov.cwd {
            svc.cwd = Some(c.clone());
        }
    }
    if let Some(cwd) = &user.cwd {
        for svc in &mut out.services {
            if svc.cwd.is_none() {
                svc.cwd = Some(cwd.clone());
            }
        }
    }
    Ok(out)
}

/// Merged recipe + user settings for runtime (services, webui).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedAppConfig {
    pub def: AppDef,
    pub service_env: BTreeMap<String, String>,
}

/// Load md def already parsed + user file and merge.
pub fn resolve(def: &AppDef, layout: &Layout, id: &str) -> Result<ResolvedAppConfig> {
    let user = load_for(layout, id)?;
    let def = merge(def, &user)?;
    Ok(ResolvedAppConfig {
        def,
        service_env: user.service_env,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{ServiceDef, ServiceType, Source};

    fn recipe() -> AppDef {
        AppDef {
            schema: 1,
            label: "OpenCode".into(),
            enabled: false,
            pin: None,
            description: "d".into(),
            category: None,
            tags: vec![],
            repo: None,
            website: None,
            docs: vec![],
            platforms: vec![],
            depends: vec![],
            exposes: vec![crate::app::Expose::Name("opencode".into())],
            source: Some(Source::Npm {
                package: "@opencode/cli".into(),
            }),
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
            sudo: false,
            timeout: None,
            services: vec![ServiceDef {
                id: "default".into(),
                label: Some("OpenCode Web UI".into()),
                kind: ServiceType::Webui,
                start: "opencode serve --port 4096".into(),
                pre_start: None,
                post_start: None,
                pre_stop: None,
                post_stop: None,
                port: Some(4096),
                url: Some("http://127.0.0.1:4096/".into()),
                cwd: None,
                health: None,
            }],
        }
    }

    #[test]
    fn merge_overrides_port_and_cwd() {
        let user = AppUserConfig {
            cwd: Some("~/.local/share/opencode".into()),
            service_env: BTreeMap::from([("OPENCODE_THEME".into(), "dark".into())]),
            services: vec![ServiceOverride {
                id: "default".into(),
                port: Some(4100),
                url: None,
                cwd: None,
            }],
        };
        let merged = merge(&recipe(), &user).unwrap();
        assert_eq!(merged.services[0].port, Some(4100));
        assert_eq!(
            merged.services[0].cwd.as_deref(),
            Some("~/.local/share/opencode")
        );
        assert_eq!(merged.services[0].kind, ServiceType::Webui);
        assert_eq!(merged.services[0].start, "opencode serve --port 4096");
    }

    #[test]
    fn unknown_service_id_errors() {
        let user = AppUserConfig {
            services: vec![ServiceOverride {
                id: "nope".into(),
                port: Some(1),
                url: None,
                cwd: None,
            }],
            ..Default::default()
        };
        let err = merge(&recipe(), &user).unwrap_err().to_string();
        assert!(err.contains("nope"), "{err}");
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let u = load_for(&layout, "x").unwrap();
        assert_eq!(u, AppUserConfig::default());
    }
}
