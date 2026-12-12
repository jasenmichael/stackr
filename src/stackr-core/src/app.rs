//! App definition types (§4.2) and loading of a single app file.

use crate::frontmatter;
use schemars::JsonSchema;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The current frontmatter schema version.
pub const SCHEMA_VERSION: u32 = 2;
/// The reserved id for stackr itself.
pub const RESERVED_ID: &str = "stackr";
/// Ids no app may use: stackr itself and its future packages
/// (`stackr install webui` / `gui`, see SPEC §13.3).
pub const RESERVED_IDS: &[&str] = &[RESERVED_ID, "webui", "gui", "mcp", "mcp-server", "services"];

/// Whether `id` is reserved.
pub fn is_reserved(id: &str) -> bool {
    RESERVED_IDS.contains(&id)
}

/// Ordered schema-2 provider coordinates. YAML keys are provider ids and values omit `type`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sources(Vec<Source>);

impl Sources {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Source> {
        self.0.iter()
    }

    pub fn as_slice(&self) -> &[Source] {
        &self.0
    }
}

impl From<Vec<Source>> for Sources {
    fn from(sources: Vec<Source>) -> Self {
        Self(sources)
    }
}

impl<'de> Deserialize<'de> for Sources {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Sources;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a map of provider ids to provider coordinates")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut sources = Vec::new();
                let mut seen = std::collections::BTreeSet::new();
                while let Some(kind) = map.next_key::<String>()? {
                    if !seen.insert(kind.clone()) {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate provider '{kind}' in sources"
                        )));
                    }
                    let mut coordinate = map.next_value::<serde_json::Value>()?;
                    let object = coordinate.as_object_mut().ok_or_else(|| {
                        serde::de::Error::custom(format!(
                            "sources.{kind} must be a provider coordinate map"
                        ))
                    })?;
                    if let Some(value) = object.get("type") {
                        let declared = value.as_str().ok_or_else(|| {
                            serde::de::Error::custom(format!(
                                "sources.{kind}.type must be a string when set"
                            ))
                        })?;
                        if declared != kind {
                            return Err(serde::de::Error::custom(format!(
                                "sources.{kind}.type is '{declared}'; omit type or make it match the key"
                            )));
                        }
                    }
                    object.insert("type".into(), serde_json::Value::String(kind.clone()));
                    let source = serde_json::from_value(coordinate).map_err(|error| {
                        serde::de::Error::custom(format!("sources.{kind}: {error}"))
                    })?;
                    sources.push(source);
                }
                Ok(Sources(sources))
            }
        }
        deserializer.deserialize_map(Visitor)
    }
}

impl Serialize for Sources {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for source in &self.0 {
            let mut coordinate = serde_json::to_value(source).map_err(serde::ser::Error::custom)?;
            let object = coordinate
                .as_object_mut()
                .ok_or_else(|| serde::ser::Error::custom("source did not serialize as a map"))?;
            object.remove("type");
            map.serialize_entry(source.kind(), &coordinate)?;
        }
        map.end()
    }
}

/// YAML frontmatter of an app file.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "stackr app frontmatter")]
pub struct AppDef {
    /// Schema version. Schema 1 uses `source`; schema 2 may use ordered `sources`.
    pub schema: u32,
    /// Display name.
    pub label: String,
    /// User intent: true = should be installed.
    pub enabled: bool,
    /// Pinned version. Quote it (`pin: "1.10"`) so YAML doesn't read it as a number.
    #[serde(
        default,
        deserialize_with = "de_opt_stringish",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub pin: Option<String>,
    /// One-line description.
    pub description: String,
    /// Grouping, e.g. runtime, cli, ai.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Free-form tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Source repository URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Homepage URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// Docs URLs or paths relative to the app dir.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<String>,
    /// Supported platforms, e.g. linux-x86_64. Omit for any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<String>,
    /// Other stackr apps needed first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends: Vec<String>,
    /// What the app exposes: PATH commands (`cli`/`gui`) and/or service links
    /// (`webui`/`api`/`openapi`/`mcp`). Bare strings are shorthand for `{ kind: cli, name: … }`.
    /// Service-kind entries must link to (or inline-define) a `services:` entry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exposes: Vec<Expose>,
    /// Legacy install source. Required by schema 1; optional in schema 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// Ordered provider coordinates keyed by provider id (schema 2).
    #[serde(default, skip_serializing_if = "Sources::is_empty")]
    #[schemars(with = "BTreeMap<String, serde_json::Value>")]
    pub sources: Sources,
    /// Shell command printing the installed version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Regex with one capture group overriding version extraction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_regex: Option<String>,
    /// Latest-version lookup: shell, or `github:owner/repo`, `npm:pkg`, `crates:pkg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// Install command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<String>,
    /// Shell command run before `install` / source default (Install action only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_install: Option<String>,
    /// Shell command after a successful install/update clone or package step, before
    /// PATH refresh — e.g. `npm install` in a cloned repo. Not the same as `post_install`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    /// Shell command run after a successful install (source default or `install`),
    /// once `env.sh` and PATH are refreshed, so it sees what the install put on PATH.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_install: Option<String>,
    /// Lines this app needs in new shells (PATH setup, sourcing a profile script).
    /// stackr keeps them in `$STACKR_DIR/env.sh` while the app is installed; recipes
    /// never edit shell rc files themselves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<String>,
    /// Update command; defaults to re-running install.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<String>,
    /// Uninstall command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uninstall: Option<String>,
    /// Removes leftover config/data/caches (runs only with --purge).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purge: Option<String>,
    /// Declares that commands call sudo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sudo: bool,
    /// Per-step timeout for this app's commands (e.g. `2h`; `0` = none).
    /// Default: `step_timeout` from stackr.yml (1h).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<String>,
    /// Long-running services this app can expose (webui/api/openapi/mcp).
    /// Linked from service-kind `exposes` entries; `stackr-services` starts/stops them.
    /// User settings may override port/url/cwd.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<ServiceDef>,
}

impl AppDef {
    /// Explicit source coordinates in recipe order: legacy `source`, then `sources`.
    pub fn sources_in_recipe_order(&self) -> impl Iterator<Item = &Source> {
        self.source.iter().chain(self.sources.iter())
    }

    /// First source coordinate, used only where no host/settings context exists.
    pub fn first_source(&self) -> Option<&Source> {
        self.sources_in_recipe_order().next()
    }

    /// PATH command names from `exposes` (`cli`/`gui` and bare-string shorthand).
    /// Service-kind exposes are not included — those are managed via `services`.
    pub fn path_commands(&self) -> Vec<&str> {
        self.exposes
            .iter()
            .filter_map(|e| match e {
                Expose::Name(n) => Some(n.as_str()),
                Expose::Item(i) if i.kind.is_path() => i.name.as_deref(),
                _ => None,
            })
            .collect()
    }

    /// Human-readable expose summary for tables / info.
    pub fn format_exposes(&self) -> String {
        self.exposes
            .iter()
            .map(|e| match e {
                Expose::Name(n) => n.clone(),
                Expose::Item(i) if i.kind.is_path() => {
                    let name = i.name.as_deref().unwrap_or("?");
                    match i.kind {
                        ExposeKind::Cli => name.to_string(),
                        ExposeKind::Gui => format!("{name} (gui)"),
                        _ => name.to_string(),
                    }
                }
                Expose::Item(i) => {
                    let svc = i.service.as_deref().unwrap_or("?");
                    let mark = if i.synthesized { " (synthesized)" } else { "" };
                    format!("{}:{svc}{mark}", i.kind.as_str())
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Service ids whose expose link was synthesized (migration shim).
    pub fn synthesized_service_links(&self) -> Vec<&str> {
        self.exposes
            .iter()
            .filter_map(|e| match e {
                Expose::Item(i) if i.synthesized => i.service.as_deref(),
                _ => None,
            })
            .collect()
    }

    /// Migration shim: for each `services:` entry with no matching service-kind
    /// expose, append `{ kind, service: id }` marked `synthesized`.
    /// `services:` stays the only place a service is defined; exposes are link-only.
    pub fn synthesize_service_exposes(&mut self) {
        let mut linked: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for exp in &self.exposes {
            if let Expose::Item(item) = exp
                && let Some(id) = item.service.as_ref()
            {
                linked.insert(id.clone());
            }
        }
        for svc in &self.services {
            if linked.contains(&svc.id) {
                continue;
            }
            self.exposes.push(Expose::Item(ExposeItem {
                kind: ExposeKind::from_service_type(svc.kind),
                name: None,
                service: Some(svc.id.clone()),
                synthesized: true,
            }));
        }
    }
}

/// One `exposes` entry: bare PATH name or structured item.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Expose {
    /// Shorthand for `{ kind: cli, name: … }` — PATH install check.
    Name(String),
    /// Structured expose (PATH kind or service link).
    Item(ExposeItem),
}

impl<'de> Deserialize<'de> for Expose {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // YAML 1.1 turns bare `n`/`y`/`yes`/`on`/`off` into bools and bare
        // numbers into numerics. Those must not become PATH names (`false` is
        // always on PATH). Authors must quote: `exposes: ["n"]`.
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Expose;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a command name string or an expose object")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Expose, E> {
                Ok(Expose::Name(v.to_string()))
            }
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Expose, E> {
                Ok(Expose::Name(v))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Expose, A::Error> {
                let item =
                    ExposeItem::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(Expose::Item(item))
            }
            fn visit_bool<E: serde::de::Error>(self, _v: bool) -> Result<Expose, E> {
                Err(E::custom(
                    "exposes entry was read as a boolean; quote YAML-ambiguous names (e.g. \"n\", \"y\", \"on\", \"off\")",
                ))
            }
            fn visit_i64<E: serde::de::Error>(self, _v: i64) -> Result<Expose, E> {
                Err(E::custom(
                    "exposes entry was read as a number; quote the command name as a string",
                ))
            }
            fn visit_u64<E: serde::de::Error>(self, _v: u64) -> Result<Expose, E> {
                Err(E::custom(
                    "exposes entry was read as a number; quote the command name as a string",
                ))
            }
            fn visit_f64<E: serde::de::Error>(self, _v: f64) -> Result<Expose, E> {
                Err(E::custom(
                    "exposes entry was read as a number; quote the command name as a string",
                ))
            }
        }
        d.deserialize_any(V)
    }
}

/// Kind of thing an app exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ExposeKind {
    /// CLI binary on PATH.
    Cli,
    /// Desktop / GUI binary on PATH.
    Gui,
    /// HTTP UI (links to `services` with `type: webui`).
    Webui,
    /// HTTP API (links to `services` with `type: api`).
    Api,
    /// OpenAPI document endpoint.
    Openapi,
    /// MCP over HTTP.
    Mcp,
}

impl ExposeKind {
    /// PATH-probe kinds (`cli` / `gui`).
    pub fn is_path(self) -> bool {
        matches!(self, Self::Cli | Self::Gui)
    }

    /// Matching `services[].type`, if this kind is service-managed.
    pub fn as_service_type(self) -> Option<ServiceType> {
        match self {
            Self::Webui => Some(ServiceType::Webui),
            Self::Api => Some(ServiceType::Api),
            Self::Openapi => Some(ServiceType::Openapi),
            Self::Mcp => Some(ServiceType::Mcp),
            Self::Cli | Self::Gui => None,
        }
    }

    fn from_service_type(t: ServiceType) -> Self {
        match t {
            ServiceType::Webui => Self::Webui,
            ServiceType::Api => Self::Api,
            ServiceType::Openapi => Self::Openapi,
            ServiceType::Mcp => Self::Mcp,
        }
    }

    /// Stable kebab-case name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cli => "cli",
            Self::Gui => "gui",
            Self::Webui => "webui",
            Self::Api => "api",
            Self::Openapi => "openapi",
            Self::Mcp => "mcp",
        }
    }
}

/// Structured `exposes` entry (PATH probe or link to `services:`).
/// Service definitions live only under `services:`; service-kind exposes are link-only.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExposeItem {
    /// What this entry exposes.
    pub kind: ExposeKind,
    /// PATH command name when `kind` is `cli` or `gui`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Link to `services[].id` when `kind` is a service type (required).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// Set when load synthesized this link for an orphan `services:` entry.
    #[serde(skip)]
    #[schemars(skip)]
    pub synthesized: bool,
}

/// What a service exposes to clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceType {
    /// HTTP UI.
    Webui,
    /// HTTP API.
    Api,
    /// OpenAPI document endpoint.
    Openapi,
    /// MCP over HTTP.
    Mcp,
}

impl ServiceType {
    /// Stable kebab-case name matching recipe YAML.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webui => "webui",
            Self::Api => "api",
            Self::Openapi => "openapi",
            Self::Mcp => "mcp",
        }
    }
}

/// One service declared on an app recipe (`services:` in frontmatter).
/// An app may declare several (different ports / processes).
/// Linked from service-kind `exposes`; what `stackr-services` starts/stops.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ServiceDef {
    /// Stable id within the app (e.g. `default`, `api`). List id is `app/id`.
    pub id: String,
    /// Human label for UIs (defaults to app label + id when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Interface kind.
    #[serde(rename = "type")]
    pub kind: ServiceType,
    /// Command to start the service (run with user cwd/env when set).
    pub start: String,
    /// Optional shell before `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_start: Option<String>,
    /// Optional shell after a successful start spawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_start: Option<String>,
    /// Optional shell before stop (kill).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_stop: Option<String>,
    /// Optional shell after stop (cleanup). Prefer this over overloading `post_start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_stop: Option<String>,
    /// Default listen port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Default open URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Default working directory (`~` allowed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Optional health URL (HTTP GET; 2xx = healthy). Polled after start and by `status`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
}

/// `source` (§4.3).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Source {
    /// All commands explicit.
    Script,
    /// Global npm package.
    Npm {
        /// npm package name.
        package: String,
    },
    /// `cargo install`.
    Cargo {
        /// crate name.
        package: String,
        /// Pass --locked (default true).
        #[serde(default = "default_true")]
        locked: bool,
    },
    /// A nixpkgs package in the user Nix profile (`nix profile add nixpkgs#…`).
    /// Implicitly depends on the `nix` app when it exists.
    Nix {
        /// nixpkgs attribute name, e.g. `ripgrep`, `yq-go`, `nodejs`.
        package: String,
    },
    /// Download a GitHub release asset and place `bin` in ~/.local/bin.
    GithubRelease {
        /// owner/repo.
        repo: String,
        /// Asset glob, or a map of platform -> glob.
        asset: AssetSpec,
        /// Binary name(s) inside the asset to place in ~/.local/bin.
        bin: BinSpec,
    },
    /// Download an AppImage through the CAS and link `bin` in ~/.local/bin.
    Appimage {
        /// Download URL, or per-platform map (`{os}` / `{arch}` placeholders ok).
        url: AssetSpec,
        /// Command name(s) on PATH (symlink to the verified app-local copy).
        bin: BinSpec,
        /// Optional digest: `sha256:<hex>`, `sha512:<hex>`, or bare hex (len picks algo).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        checksum: Option<String>,
    },
    /// Download a `.deb` URL, extract with `dpkg-deb -x` (no `dpkg -i`), place `bin`.
    Deb {
        /// Download URL, or per-platform map.
        url: AssetSpec,
        /// Binary name(s) to find inside the extracted tree and place in ~/.local/bin.
        bin: BinSpec,
        /// Optional digest: `sha256:<hex>`, `sha512:<hex>`, or bare hex (len picks algo).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        checksum: Option<String>,
    },
    /// Clone a git repository (then optional `setup:` / `post_install:`).
    Repo {
        /// Clone URL. If omitted, frontmatter `repo:` is used.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// Branch, tag, or commit. Defaults to `pin` when set.
        #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
        git_ref: Option<String>,
        /// Clone destination. Default: `$STACKR_DIR/repos/$STACKR_APP_ID`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        /// Optional post-clone runtime preset (`npm` → `npm ci --ignore-scripts`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        runtime: Option<String>,
    },
    /// Existing directory app: probe path exists; optionally link bins into `~/.local/bin`.
    Dir {
        /// Directory path. Supports `$STACKR_DIR` / `$HOME`.
        path: String,
        /// Binary names under `path` to symlink into `~/.local/bin`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        link_bins: Vec<String>,
    },
    /// Docker Compose project (`docker compose -f … -p …`).
    Compose {
        /// Compose file path (absolute or relative to the app directory).
        file: String,
        /// Compose project name (`-p`).
        project: String,
    },
    /// Flatpak app (`flatpak install --user`). Optional PATH shims in `~/.local/bin`.
    Flatpak {
        /// Flatpak application id (e.g. `org.gimp.GIMP`).
        id: String,
        /// Remote name (default `flathub`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remote: Option<String>,
        /// Optional branch (e.g. `stable`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        /// PATH shim name(s). Default: last id segment lowercased.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bin: Option<BinSpec>,
    },
    /// Debian/Ubuntu apt package (`apt-get`). Requires recipe `sudo: true`.
    Apt {
        /// Package name (e.g. `docker.io`).
        package: String,
        /// Optional third-party apt repository (requires `keyring.fingerprint`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repo: Option<AptRepo>,
        /// Optional signed-by keyring (fingerprint required when `repo` is set).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keyring: Option<AptKeyring>,
    },
    /// Fedora/RHEL dnf package. Requires recipe `sudo: true`.
    Dnf {
        /// Package name.
        package: String,
    },
    /// Arch pacman package. Requires recipe `sudo: true`.
    Pacman {
        /// Package name.
        package: String,
    },
    /// Alpine apk package. Requires recipe `sudo: true`.
    Apk {
        /// Package name.
        package: String,
    },
}

fn default_true() -> bool {
    true
}

impl Source {
    /// The `type` string.
    pub fn kind(&self) -> &'static str {
        crate::provider::for_source(self).id()
    }
}

/// Apt repository coordinate for [`Source::Apt`].
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AptRepo {
    /// HTTPS repository URIs.
    pub uris: Vec<String>,
    /// Suite names (e.g. `stable`, `noble`).
    pub suites: Vec<String>,
    /// Components (e.g. `main`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<String>,
}

/// Apt keyring pin for [`Source::Apt`].
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AptKeyring {
    /// Expected key fingerprint (hex; spaces/colons allowed).
    pub fingerprint: String,
    /// HTTPS URL of the keyring/key material written under `/etc/apt/keyrings`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Asset glob: one for all platforms, or per platform.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum AssetSpec {
    /// Same glob for every platform (may use `{os}`, `{arch}`).
    One(String),
    /// Platform (`linux-x86_64`…) -> glob.
    PerPlatform(BTreeMap<String, String>),
}

impl AssetSpec {
    /// The glob for a platform.
    pub fn for_platform(&self, platform: &crate::platform::Platform) -> Option<String> {
        let g = match self {
            AssetSpec::One(g) => g.clone(),
            AssetSpec::PerPlatform(m) => m.get(&platform.to_string())?.clone(),
        };
        Some(
            g.replace("{os}", platform.os)
                .replace("{arch}", platform.arch),
        )
    }
}

/// One or more binary names.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum BinSpec {
    One(String),
    Many(Vec<String>),
}

impl<'de> Deserialize<'de> for BinSpec {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = BinSpec;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a binary name or a list of names")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<BinSpec, E> {
                Ok(BinSpec::One(v.to_string()))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut a: A,
            ) -> Result<BinSpec, A::Error> {
                let mut v = Vec::new();
                while let Some(s) = a.next_element::<String>()? {
                    v.push(s);
                }
                Ok(BinSpec::Many(v))
            }
        }
        d.deserialize_any(V)
    }
}

impl BinSpec {
    pub fn names(&self) -> Vec<String> {
        match self {
            BinSpec::One(s) => vec![s.clone()],
            BinSpec::Many(v) => v.clone(),
        }
    }
}

fn de_opt_stringish<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum S {
        Str(String),
        U(u64),
        I(i64),
        F(f64),
    }
    Ok(Option::<S>::deserialize(d)?.map(|s| match s {
        S::Str(s) => s,
        S::U(n) => n.to_string(),
        S::I(n) => n.to_string(),
        S::F(n) => n.to_string(),
    }))
}

/// A loaded, parsed app.
#[derive(Debug, Clone)]
pub struct App {
    pub id: String,
    pub dir: PathBuf,
    pub file: PathBuf,
    /// Raw file contents.
    pub raw: String,
    pub def: AppDef,
    /// Markdown body.
    pub body: String,
}

/// Parse app file text (applies the service-expose synthesize shim).
pub fn parse_app_text(text: &str) -> Result<(AppDef, String), String> {
    parse_app_text_opts(text, true)
}

/// Parse app frontmatter; when `synthesize` is false, orphan `services:` stay unlinked
/// (used to assert core recipes declare explicit expose links).
pub fn parse_app_text_opts(text: &str, synthesize: bool) -> Result<(AppDef, String), String> {
    let sp = frontmatter::split(text)?;
    let mut def: AppDef = serde_saphyr::from_str(sp.yaml).map_err(|e| e.to_string())?;
    if def.schema == 1 {
        if def.source.is_none() {
            return Err("schema 1 requires source".into());
        }
        if !def.sources.is_empty() {
            return Err("sources is available in schema 2; schema 1 uses source".into());
        }
    } else if def.schema == 2 && def.first_source().is_none() {
        return Err("schema 2 requires source or sources".into());
    }
    if synthesize {
        def.synthesize_service_exposes();
    }
    Ok((def, sp.body.to_string()))
}

impl App {
    /// Load `<dir>/<id>.md` where `id` is the directory name.
    pub fn load(dir: &Path) -> Result<App, (String, PathBuf, Vec<String>)> {
        let id = dir
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file = dir.join(format!("{id}.md"));
        let raw = match std::fs::read_to_string(&file) {
            Ok(r) => r,
            Err(e) => return Err((id, file, vec![format!("cannot read app file: {e}")])),
        };
        match parse_app_text(&raw) {
            Ok((def, body)) => Ok(App {
                id,
                dir: dir.to_path_buf(),
                file,
                raw,
                def,
                body,
            }),
            Err(e) => Err((id, file, vec![e])),
        }
    }
}

/// JSON Schema for app frontmatter.
pub fn json_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(AppDef)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_npm_app() {
        let t = "---\nschema: 1\nlabel: Claude Code\nenabled: false\ndescription: d\ncategory: ai\ndepends: [node]\nexposes: [claude]\nsource: { type: npm, package: \"@anthropic-ai/claude-code\" }\n---\n# Claude\n";
        let (d, body) = parse_app_text(t).unwrap();
        assert_eq!(
            d.source,
            Some(Source::Npm {
                package: "@anthropic-ai/claude-code".into()
            })
        );
        assert_eq!(d.depends, vec!["node"]);
        assert_eq!(body, "# Claude\n");
        assert!(d.services.is_empty());
    }

    #[test]
    fn parses_schema_two_source_map_without_legacy_source() {
        let t = "---\nschema: 2\nlabel: ripgrep\nenabled: false\ndescription: d\nexposes: [rg]\nsources:\n  cargo: { package: ripgrep }\n  nix: { package: ripgrep }\n---\n";
        let (def, _) = parse_app_text(t).unwrap();
        assert!(def.source.is_none());
        assert_eq!(
            def.sources.iter().map(Source::kind).collect::<Vec<_>>(),
            ["cargo", "nix"]
        );
        let json = serde_json::to_value(&def).unwrap();
        assert_eq!(json["sources"]["cargo"]["package"], "ripgrep");
        assert!(json["sources"]["cargo"].get("type").is_none());
        assert!(parse_app_text(
            "---\nschema: 2\nlabel: x\nenabled: false\ndescription: d\nsources:\n  cargo: { type: npm, package: x }\n---\n"
        )
        .is_err());
        let both = parse_app_text(
            "---\nschema: 2\nlabel: x\nenabled: false\ndescription: d\nsource: { type: appimage, url: \"https://example.com/x.AppImage\", bin: x }\nsources:\n  github-release: { repo: a/x, asset: \"x.tgz\", bin: x }\n---\n",
        )
        .unwrap()
        .0;
        assert_eq!(
            both.sources_in_recipe_order()
                .map(Source::kind)
                .collect::<Vec<_>>(),
            ["appimage", "github-release"]
        );
    }

    #[test]
    fn parses_services_on_app() {
        let t = "---\nschema: 1\nlabel: OpenCode\nenabled: false\ndescription: d\nexposes: [opencode]\nsource: { type: npm, package: \"@opencode/cli\" }\nservices:\n  - id: default\n    label: OpenCode Web UI\n    type: webui\n    start: opencode serve --port 4096\n    port: 4096\n    url: http://127.0.0.1:4096/\n  - id: api\n    type: api\n    start: opencode serve --port 4097\n    pre_start: echo ready\n    post_start: curl -sf http://127.0.0.1:4097/health || true\n    pre_stop: echo stopping\n    post_stop: echo stopped\n    port: 4097\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        assert_eq!(d.services.len(), 2);
        assert_eq!(d.services[0].id, "default");
        assert_eq!(d.services[0].label.as_deref(), Some("OpenCode Web UI"));
        assert_eq!(d.services[0].kind, ServiceType::Webui);
        assert_eq!(d.services[0].port, Some(4096));
        assert_eq!(d.services[1].id, "api");
        assert!(d.services[1].label.is_none());
        assert_eq!(d.services[1].pre_start.as_deref(), Some("echo ready"));
        assert_eq!(d.services[1].post_stop.as_deref(), Some("echo stopped"));
        // Orphan services get synthesized exposes so services ↔ exposes stay linked.
        assert_eq!(d.path_commands(), vec!["opencode"]);
        assert!(d.exposes.iter().any(|e| matches!(
            e,
            Expose::Item(i) if i.kind == ExposeKind::Webui && i.service.as_deref() == Some("default")
        )));
        assert!(d.exposes.iter().any(|e| matches!(
            e,
            Expose::Item(i) if i.kind == ExposeKind::Api && i.service.as_deref() == Some("api")
        )));
        assert!(parse_app_text(
            "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: script }\nservices:\n  - id: default\n    type: no-such\n    start: x\n---\n"
        )
        .is_err());
    }

    #[test]
    fn bare_yaml_boolish_expose_names_are_rejected() {
        let t = "---\nschema: 1\nlabel: N\nenabled: false\ndescription: d\nexposes: [n]\nsource: { type: script }\nversion: x\ninstall: x\nuninstall: x\n---\n";
        let err = parse_app_text(t).unwrap_err();
        assert!(err.contains("boolean") || err.contains("quote"), "{err}");
        let t2 = "---\nschema: 1\nlabel: N\nenabled: false\ndescription: d\nexposes: [\"n\"]\nsource: { type: script }\nversion: x\ninstall: x\nuninstall: x\n---\n";
        let (d2, _) = parse_app_text(t2).unwrap();
        assert_eq!(d2.path_commands(), vec!["n"]);
    }

    #[test]
    fn structured_exposes_link_services() {
        let t = "---\nschema: 1\nlabel: Demo\nenabled: false\ndescription: d\nsource: { type: script }\nversion: x\ninstall: x\nuninstall: x\nexposes:\n  - { name: demo, kind: cli }\n  - { name: demo-gui, kind: gui }\n  - { kind: webui, service: default }\nservices:\n  - id: default\n    type: webui\n    start: demo ui --port 9\n    port: 9\n---\n";
        let (d, _) = parse_app_text_opts(t, false).unwrap();
        assert_eq!(d.path_commands(), vec!["demo", "demo-gui"]);
        assert_eq!(d.services.len(), 1);
        assert_eq!(d.services[0].id, "default");
        assert!(d.synthesized_service_links().is_empty());
        assert!(d.exposes.iter().any(|e| matches!(
            e,
            Expose::Item(i) if i.kind == ExposeKind::Webui && i.service.as_deref() == Some("default") && !i.synthesized
        )));
    }

    #[test]
    fn parses_repo_source_and_lifecycle_hooks() {
        let t = "---\nschema: 1\nlabel: Demo\nenabled: false\ndescription: d\nrepo: https://github.com/acme/demo\nsource:\n  type: repo\n  ref: main\n  path: ~/src/demo\npre_install: echo pre\nsetup: npm install\npost_install: npm link\nexposes: [demo]\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        assert_eq!(
            d.source,
            Some(Source::Repo {
                url: None,
                git_ref: Some("main".into()),
                path: Some("~/src/demo".into()),
                runtime: None,
            })
        );
        assert_eq!(d.pre_install.as_deref(), Some("echo pre"));
        assert_eq!(d.setup.as_deref(), Some("npm install"));
        assert_eq!(d.post_install.as_deref(), Some("npm link"));
        let t2 = "---\nschema: 1\nlabel: x\nenabled: false\ndescription: d\nsource: { type: repo, url: \"https://example.com/a.git\" }\n---\n";
        let (d2, _) = parse_app_text(t2).unwrap();
        assert!(matches!(d2.source, Some(Source::Repo { url: Some(_), .. })));
    }

    #[test]
    fn cargo_locked_defaults_true() {
        let t = "---\nschema: 1\nlabel: rg\nenabled: true\ndescription: d\nsource:\n  type: cargo\n  package: ripgrep\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        assert_eq!(
            d.source,
            Some(Source::Cargo {
                package: "ripgrep".into(),
                locked: true
            })
        );
    }

    #[test]
    fn github_release_variants() {
        let t = "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource:\n  type: github-release\n  repo: a/b\n  asset:\n    linux-x86_64: \"x-*-linux.tar.gz\"\n  bin: [x, z]\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        match d.source {
            Some(Source::GithubRelease {
                asset: AssetSpec::PerPlatform(m),
                bin,
                ..
            }) => {
                assert_eq!(m.len(), 1);
                assert_eq!(bin.names(), vec!["x", "z"]);
            }
            other => panic!("{other:?}"),
        }
        let t2 = "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: github-release, repo: a/b, asset: \"x-{arch}.tgz\", bin: x }\n---\n";
        let (d, _) = parse_app_text(t2).unwrap();
        assert!(matches!(
            d.source,
            Some(Source::GithubRelease {
                asset: AssetSpec::One(_),
                bin: BinSpec::One(_),
                ..
            })
        ));
    }

    #[test]
    fn pin_accepts_numbers_and_strings() {
        let base =
            "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: script }\n";
        let (d, _) = parse_app_text(&format!("{base}pin: \"1.10\"\n---\n")).unwrap();
        assert_eq!(d.pin.as_deref(), Some("1.10"));
        let (d, _) = parse_app_text(&format!("{base}pin: 14\n---\n")).unwrap();
        assert_eq!(d.pin.as_deref(), Some("14"));
        let (d, _) = parse_app_text(&format!("{base}---\n")).unwrap();
        assert_eq!(d.pin, None);
    }

    #[test]
    fn unknown_fields_and_types_rejected() {
        let base = "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\n";
        assert!(
            parse_app_text(&format!(
                "{base}source: {{ type: script }}\nbogus: 1\n---\n"
            ))
            .is_err()
        );
        assert!(parse_app_text(&format!("{base}source: {{ type: deb }}\n---\n")).is_err());
        assert!(parse_app_text(&format!("{base}source: {{ type: npm }}\n---\n")).is_err());
        assert!(parse_app_text(&format!("{base}---\n")).is_err());
        let (d, _) = parse_app_text(&format!(
            "{base}exposes: [x]\nsource: {{ type: deb, url: \"https://example.com/x.deb\", bin: x }}\n---\n"
        ))
        .unwrap();
        assert!(matches!(d.source, Some(Source::Deb { .. })));
        let (d, _) = parse_app_text(&format!(
            "{base}exposes: [x]\nsource: {{ type: appimage, url: \"https://example.com/x.AppImage\", bin: x }}\n---\n"
        ))
        .unwrap();
        assert!(matches!(d.source, Some(Source::Appimage { .. })));
    }

    #[test]
    fn schema_generates() {
        let s = json_schema();
        assert!(s.to_string().contains("github-release"));
        assert!(s.to_string().contains("appimage"));
        assert!(s.to_string().contains("\"deb\"") || s.to_string().contains("deb"));
        assert!(s.to_string().contains("pre_install"));
        assert!(s.to_string().contains("\"repo\""));
        assert!(s.to_string().contains("\"sources\""));
    }
}

#[cfg(all(test, unix))]
mod core_app_recipe_tests {
    use super::parse_app_text;
    use std::os::unix::fs::PermissionsExt;

    fn core(id: &str) -> super::AppDef {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("core-apps")
            .join(id)
            .join(format!("{id}.md"));
        parse_app_text(&std::fs::read_to_string(p).unwrap())
            .unwrap()
            .0
    }

    fn exe(p: &std::path::Path, body: &str) {
        std::fs::write(p, body).unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn ollama_uninstall_only_touches_usr_local_bin() {
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        exe(&bin.join("ollama"), "#!/bin/sh\n");
        let log = t.path().join("sudo-log");
        exe(
            &bin.join("sudo"),
            &format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display()),
        );
        let script = core("ollama").uninstall.unwrap();
        let out = std::process::Command::new("sh")
            .arg("-c")
            .arg(&script)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("not removing it"), "{err}");
        let ran = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(!ran.contains("rm"), "sudo rm ran: {ran}");
    }

    #[test]
    fn vendor_installers_download_before_running() {
        for id in ["docker", "ollama", "tailscale", "hermes", "brew"] {
            let d = core(id);
            for s in [
                d.install.as_deref(),
                d.update.as_deref(),
                d.uninstall.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                if !s.contains("curl") {
                    continue;
                }
                assert!(
                    !s.contains("| sh") && !s.contains("| bash"),
                    "{id}: pipe to shell: {s}"
                );
                assert!(
                    s.contains("--proto '=https' --tlsv1.2")
                        && (s.contains("-o \"$tmp/") || s.contains("-o '$tmp/")),
                    "{id}: download to temp file first: {s}"
                );
            }
        }
    }
}
