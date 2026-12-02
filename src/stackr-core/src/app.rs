//! App definition types (§4.2) and loading of a single app file.

use crate::frontmatter;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The current frontmatter schema version.
pub const SCHEMA_VERSION: u32 = 1;
/// The reserved id for stackr itself.
pub const RESERVED_ID: &str = "stackr";
/// Ids no app may use: stackr itself and its future packages
/// (`stackr install webui` / `gui`, see SPEC §13.3).
pub const RESERVED_IDS: &[&str] = &[RESERVED_ID, "webui", "gui", "mcp", "mcp-server", "services"];

/// Whether `id` is reserved.
pub fn is_reserved(id: &str) -> bool {
    RESERVED_IDS.contains(&id)
}

/// YAML frontmatter of an app file.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "stackr app frontmatter")]
pub struct AppDef {
    /// Schema version, currently 1.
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
    /// Commands that must be on PATH once installed (the installed check).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exposes: Vec<String>,
    /// Install source; determines default commands.
    pub source: Source,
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
    /// Source of truth in the app md; user settings may override port/url/cwd.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<ServiceDef>,
}

/// What a service exposes to clients.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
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

/// One service declared on an app recipe (`services:` in frontmatter).
/// An app may declare several (different ports / processes).
/// These are what `stackr-services` manages (webui/api/… today) — not PATH
/// commands (`exposes`).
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
    /// A nixpkgs package in the Devbox global profile (`devbox global add`).
    /// Implicitly depends on the `devbox` and `nix` apps, whichever exist.
    Devbox {
        /// nixpkgs package name as nixhub.io lists it, e.g. `ripgrep`, `yq-go`.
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
    },
}

fn default_true() -> bool {
    true
}

impl Source {
    /// The `type` string.
    pub fn kind(&self) -> &'static str {
        match self {
            Source::Script => "script",
            Source::Npm { .. } => "npm",
            Source::Cargo { .. } => "cargo",
            Source::Devbox { .. } => "devbox",
            Source::GithubRelease { .. } => "github-release",
            Source::Repo { .. } => "repo",
        }
    }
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

/// Parse app file text.
pub fn parse_app_text(text: &str) -> Result<(AppDef, String), String> {
    let sp = frontmatter::split(text)?;
    let def: AppDef = serde_saphyr::from_str(sp.yaml).map_err(|e| e.to_string())?;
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
            Source::Npm {
                package: "@anthropic-ai/claude-code".into()
            }
        );
        assert_eq!(d.depends, vec!["node"]);
        assert_eq!(body, "# Claude\n");
        assert!(d.services.is_empty());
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
        assert!(parse_app_text(
            "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: script }\nservices:\n  - id: default\n    type: no-such\n    start: x\n---\n"
        )
        .is_err());
    }

    #[test]
    fn parses_repo_source_and_lifecycle_hooks() {
        let t = "---\nschema: 1\nlabel: Demo\nenabled: false\ndescription: d\nrepo: https://github.com/acme/demo\nsource:\n  type: repo\n  ref: main\n  path: ~/src/demo\npre_install: echo pre\nsetup: npm install\npost_install: npm link\nexposes: [demo]\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        assert_eq!(
            d.source,
            Source::Repo {
                url: None,
                git_ref: Some("main".into()),
                path: Some("~/src/demo".into()),
            }
        );
        assert_eq!(d.pre_install.as_deref(), Some("echo pre"));
        assert_eq!(d.setup.as_deref(), Some("npm install"));
        assert_eq!(d.post_install.as_deref(), Some("npm link"));
        let t2 = "---\nschema: 1\nlabel: x\nenabled: false\ndescription: d\nsource: { type: repo, url: \"https://example.com/a.git\" }\n---\n";
        let (d2, _) = parse_app_text(t2).unwrap();
        assert!(matches!(d2.source, Source::Repo { url: Some(_), .. }));
    }

    #[test]
    fn cargo_locked_defaults_true() {
        let t = "---\nschema: 1\nlabel: rg\nenabled: true\ndescription: d\nsource:\n  type: cargo\n  package: ripgrep\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        assert_eq!(
            d.source,
            Source::Cargo {
                package: "ripgrep".into(),
                locked: true
            }
        );
    }

    #[test]
    fn github_release_variants() {
        let t = "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource:\n  type: github-release\n  repo: a/b\n  asset:\n    linux-x86_64: \"x-*-linux.tar.gz\"\n  bin: [x, z]\n---\n";
        let (d, _) = parse_app_text(t).unwrap();
        match d.source {
            Source::GithubRelease {
                asset: AssetSpec::PerPlatform(m),
                bin,
                ..
            } => {
                assert_eq!(m.len(), 1);
                assert_eq!(bin.names(), vec!["x", "z"]);
            }
            other => panic!("{other:?}"),
        }
        let t2 = "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: github-release, repo: a/b, asset: \"x-{arch}.tgz\", bin: x }\n---\n";
        let (d, _) = parse_app_text(t2).unwrap();
        assert!(matches!(
            d.source,
            Source::GithubRelease {
                asset: AssetSpec::One(_),
                bin: BinSpec::One(_),
                ..
            }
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
    }

    #[test]
    fn schema_generates() {
        let s = json_schema();
        assert!(s.to_string().contains("github-release"));
        assert!(s.to_string().contains("pre_install"));
        assert!(s.to_string().contains("\"repo\""));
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
        for id in ["docker", "ollama", "tailscale", "hermes"] {
            let d = core(id);
            for s in [d.install.as_deref(), d.update.as_deref()]
                .into_iter()
                .flatten()
            {
                if !s.contains("curl") {
                    continue;
                }
                assert!(!s.contains("| sh") && !s.contains("| bash"), "{id}: {s}");
                assert!(
                    s.contains("--proto '=https' --tlsv1.2 -fsSL -o \"$tmp/i.sh\""),
                    "{id}: {s}"
                );
            }
        }
    }
}
