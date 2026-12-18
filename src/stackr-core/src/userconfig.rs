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

/// How this machine overrides the recipe's provider resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OverrideMode {
    Provider,
    Local,
    External,
}

/// Allowlisted machine-local app override. Shell commands are intentionally absent.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AppOverride {
    pub mode: OverrideMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl AppOverride {
    /// Compact label for status and info output.
    pub fn label(&self) -> String {
        let mode = match self.mode {
            OverrideMode::Provider => "provider",
            OverrideMode::Local => "local",
            OverrideMode::External => "external",
        };
        let detail = match self.mode {
            OverrideMode::Provider => self.provider.as_deref(),
            OverrideMode::Local | OverrideMode::External => self.path.as_deref(),
        };
        match detail {
            Some(detail) => format!("{mode} ({detail})"),
            None => mode.to_string(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        let has_provider = self
            .provider
            .as_deref()
            .is_some_and(|value| !value.is_empty());
        let has_path = self.path.as_deref().is_some_and(|value| !value.is_empty());
        match self.mode {
            OverrideMode::Provider if !has_provider => {
                Err(Error::Other("provider override requires provider".into()))
            }
            OverrideMode::Provider if self.path.is_some() => {
                Err(Error::Other("provider override does not allow path".into()))
            }
            OverrideMode::Local if !has_path => {
                Err(Error::Other("local override requires path".into()))
            }
            OverrideMode::Local | OverrideMode::External if self.provider.is_some() => Err(
                Error::Other("local/external override does not allow provider".into()),
            ),
            _ => Ok(()),
        }
    }
}

/// User settings for one app (allowlisted fields only).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AppUserConfig {
    /// Machine-local provider/path choice.
    #[serde(default, rename = "override", skip_serializing_if = "Option::is_none")]
    pub override_config: Option<AppOverride>,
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
    let config: AppUserConfig = serde_saphyr::from_str(text)
        .map_err(|e| Error::Other(format!("invalid user config: {e}")))?;
    if let Some(app_override) = &config.override_config {
        app_override.validate()?;
    }
    Ok(config)
}

/// Load from `$STACKR_DIR/config/apps/<id>.yml`.
pub fn load_for(layout: &Layout, id: &str) -> Result<AppUserConfig> {
    load(&layout.app_user_config(id))
}

/// Atomically save to `$STACKR_DIR/config/apps/<id>.yml`.
pub fn save_for(layout: &Layout, id: &str, config: &AppUserConfig) -> Result<()> {
    if let Some(app_override) = &config.override_config {
        app_override.validate()?;
    }
    let mut text = serde_saphyr::to_string(config)
        .map_err(|error| Error::Other(format!("serializing user config: {error}")))?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    crate::fsutil::write_atomic(&layout.app_user_config(id), text.as_bytes())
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
    pub override_config: Option<AppOverride>,
}

/// Load md def already parsed + user file and merge.
pub fn resolve(def: &AppDef, layout: &Layout, id: &str) -> Result<ResolvedAppConfig> {
    let user = load_for(layout, id)?;
    let def = merge(def, &user)?;
    Ok(ResolvedAppConfig {
        def,
        service_env: user.service_env,
        override_config: user.override_config,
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
            override_config: None,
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

    #[test]
    fn parses_allowlisted_override_modes() {
        let provider =
            parse("override:\n  mode: provider\n  provider: npm\n  reason: use system policy\n")
                .unwrap();
        assert_eq!(
            provider.override_config,
            Some(AppOverride {
                mode: OverrideMode::Provider,
                provider: Some("npm".into()),
                path: None,
                reason: Some("use system policy".into()),
            })
        );

        let local = parse("override:\n  mode: local\n  path: ~/src/tool\n").unwrap();
        assert_eq!(
            local.override_config,
            Some(AppOverride {
                mode: OverrideMode::Local,
                provider: None,
                path: Some("~/src/tool".into()),
                reason: None,
            })
        );

        let external = parse(
            "override:\n  mode: external\n  path: /opt/tool/bin/tool\n  reason: managed by IT\n",
        )
        .unwrap();
        assert_eq!(
            external.override_config,
            Some(AppOverride {
                mode: OverrideMode::External,
                provider: None,
                path: Some("/opt/tool/bin/tool".into()),
                reason: Some("managed by IT".into()),
            })
        );
    }

    #[test]
    fn override_denies_unknown_and_shell_fields() {
        for field in ["shell", "install", "command", "unknown"] {
            let text = format!("override:\n  mode: external\n  {field}: echo pwned\n");
            let error = parse(&text).unwrap_err().to_string();
            assert!(error.contains("unknown field"), "{field}: {error}");
        }
    }

    #[test]
    fn override_mode_fields_are_validated() {
        for text in [
            "override:\n  mode: provider\n",
            "override:\n  mode: provider\n  provider: npm\n  path: /tmp/tool\n",
            "override:\n  mode: local\n",
            "override:\n  mode: local\n  path: /tmp/tool\n  provider: npm\n",
            "override:\n  mode: external\n  provider: npm\n",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn save_for_roundtrips_without_dropping_service_settings() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let config = AppUserConfig {
            cwd: Some("~/work".into()),
            service_env: BTreeMap::from([("THEME".into(), "dark".into())]),
            services: vec![],
            override_config: Some(AppOverride {
                mode: OverrideMode::Provider,
                provider: Some("npm".into()),
                path: None,
                reason: Some("preferred locally".into()),
            }),
        };

        save_for(&layout, "tool", &config).unwrap();

        assert_eq!(load_for(&layout, "tool").unwrap(), config);
    }
}
