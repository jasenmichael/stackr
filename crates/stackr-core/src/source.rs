//! Resolution of source defaults into concrete commands (§4.3).

use crate::app::{AppDef, AssetSpec, Source};
use serde::Serialize;

/// A command stackr runs for a step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Cmd {
    /// Run through the configured shell.
    Shell { script: String },
    /// Built-in GitHub release install (download, extract, place bins).
    GithubInstall {
        repo: String,
        asset: AssetSpec,
        bins: Vec<String>,
        /// Tag/version to install; `None` = latest.
        version: Option<String>,
    },
    /// Remove files placed by a GitHub release install.
    GithubUninstall { bins: Vec<String> },
}

impl Cmd {
    pub fn shell(s: impl Into<String>) -> Cmd {
        Cmd::Shell { script: s.into() }
    }

    /// Human-readable one-line-ish rendering.
    pub fn display(&self) -> String {
        match self {
            Cmd::Shell { script } => script.trim_end().to_string(),
            Cmd::GithubInstall {
                repo,
                bins,
                version,
                ..
            } => format!(
                "(built-in) download {} release of {repo}, place {} in ~/.local/bin",
                version.as_deref().unwrap_or("latest"),
                bins.join(", ")
            ),
            Cmd::GithubUninstall { bins } => {
                format!("(built-in) remove {} from ~/.local/bin", bins.join(", "))
            }
        }
    }
}

/// How the installed version is read.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum VersionProbe {
    /// Shell command whose output contains the version.
    Shell { script: String },
    /// `npm ls -g <pkg> --depth=0 --json`.
    NpmGlobal { package: String },
    /// Parse `cargo install --list`.
    CargoList { package: String },
}

impl VersionProbe {
    pub fn display(&self) -> String {
        match self {
            VersionProbe::Shell { script } => script.trim_end().to_string(),
            VersionProbe::NpmGlobal { package } => {
                format!("npm ls -g {} --depth=0 --json", sh_quote(package))
            }
            VersionProbe::CargoList { package } => format!("cargo install --list ({package})"),
        }
    }
}

/// How the latest version is looked up.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum CheckSpec {
    Github(String),
    Npm(String),
    Crates(String),
    Shell(String),
}

impl CheckSpec {
    /// Parse a `check:` value: shorthand or shell.
    pub fn parse(s: &str) -> CheckSpec {
        let t = s.trim();
        let single = !t.contains(char::is_whitespace);
        if single {
            if let Some(r) = t.strip_prefix("github:") {
                return CheckSpec::Github(r.to_string());
            }
            if let Some(r) = t.strip_prefix("npm:") {
                return CheckSpec::Npm(r.to_string());
            }
            if let Some(r) = t.strip_prefix("crates:") {
                return CheckSpec::Crates(r.to_string());
            }
        }
        CheckSpec::Shell(s.to_string())
    }

    /// Stable key for caching.
    pub fn key(&self) -> String {
        match self {
            CheckSpec::Github(r) => format!("github:{r}"),
            CheckSpec::Npm(r) => format!("npm:{r}"),
            CheckSpec::Crates(r) => format!("crates:{r}"),
            CheckSpec::Shell(s) => format!("shell:{s}"),
        }
    }
}

/// All commands for an app, after applying source defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Resolved {
    pub install: Option<Cmd>,
    pub update: Option<Cmd>,
    pub uninstall: Option<Cmd>,
    pub purge: Option<Cmd>,
    pub version: Option<VersionProbe>,
    pub check: Option<CheckSpec>,
}

/// Quote a string for POSIX shells.
pub fn sh_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "@/._-+=:,".contains(c))
    {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Resolve commands for an app definition.
pub fn resolve(def: &AppDef) -> Resolved {
    let pin = def.pin.as_deref();
    let mut r = Resolved::default();
    match &def.source {
        Source::Script => {}
        Source::Npm { package } => {
            let p = sh_quote(package);
            r.install = Some(Cmd::shell(match pin {
                Some(v) => format!("npm i -g {}", sh_quote(&format!("{package}@{v}"))),
                None => format!("npm i -g {p}"),
            }));
            r.update = Some(Cmd::shell(format!(
                "npm i -g {}",
                sh_quote(&format!("{package}@latest"))
            )));
            r.uninstall = Some(Cmd::shell(format!("npm rm -g {p}")));
            r.version = Some(VersionProbe::NpmGlobal {
                package: package.clone(),
            });
            r.check = Some(CheckSpec::Npm(package.clone()));
        }
        Source::Cargo { package, locked } => {
            let p = sh_quote(package);
            let l = if *locked { " --locked" } else { "" };
            let ver = pin
                .map(|v| format!(" --version {}", sh_quote(v)))
                .unwrap_or_default();
            r.install = Some(Cmd::shell(format!("cargo install{l} {p}{ver}")));
            r.update = Some(Cmd::shell(format!("cargo install{l} {p} --force")));
            r.uninstall = Some(Cmd::shell(format!("cargo uninstall {p}")));
            r.version = Some(VersionProbe::CargoList {
                package: package.clone(),
            });
            r.check = Some(CheckSpec::Crates(package.clone()));
        }
        Source::GithubRelease { repo, asset, bin } => {
            let bins = bin.names();
            r.install = Some(Cmd::GithubInstall {
                repo: repo.clone(),
                asset: asset.clone(),
                bins: bins.clone(),
                version: pin.map(str::to_string),
            });
            r.update = Some(Cmd::GithubInstall {
                repo: repo.clone(),
                asset: asset.clone(),
                bins: bins.clone(),
                version: None,
            });
            r.uninstall = Some(Cmd::GithubUninstall { bins: bins.clone() });
            if let Some(b) = bins.first() {
                r.version = Some(VersionProbe::Shell {
                    script: format!("{} --version", sh_quote(b)),
                });
            }
            r.check = Some(CheckSpec::Github(repo.clone()));
        }
    }
    // Explicit fields override defaults.
    if let Some(s) = &def.install {
        r.install = Some(Cmd::shell(s));
    }
    if let Some(s) = &def.update {
        r.update = Some(Cmd::shell(s));
    }
    if let Some(s) = &def.uninstall {
        r.uninstall = Some(Cmd::shell(s));
    }
    if let Some(s) = &def.purge {
        r.purge = Some(Cmd::shell(s));
    }
    if let Some(s) = &def.version {
        r.version = Some(VersionProbe::Shell { script: s.clone() });
    }
    if let Some(s) = &def.check {
        r.check = Some(CheckSpec::parse(s));
    }
    // update falls back to install
    if r.update.is_none() {
        r.update = r.install.clone();
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::parse_app_text;

    fn def(src: &str, extra: &str) -> AppDef {
        let t = format!(
            "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: {src}\n{extra}---\n"
        );
        parse_app_text(&t).unwrap().0
    }

    #[test]
    fn npm_defaults() {
        let r = resolve(&def("{ type: npm, package: \"@a/b\" }", ""));
        assert_eq!(r.install, Some(Cmd::shell("npm i -g @a/b")));
        assert_eq!(r.update, Some(Cmd::shell("npm i -g @a/b@latest")));
        assert_eq!(r.uninstall, Some(Cmd::shell("npm rm -g @a/b")));
        assert_eq!(r.check, Some(CheckSpec::Npm("@a/b".into())));
        assert_eq!(
            r.version,
            Some(VersionProbe::NpmGlobal {
                package: "@a/b".into()
            })
        );
        let r = resolve(&def("{ type: npm, package: \"@a/b\" }", "pin: \"1.2.3\"\n"));
        assert_eq!(r.install, Some(Cmd::shell("npm i -g @a/b@1.2.3")));
    }

    #[test]
    fn cargo_defaults() {
        let r = resolve(&def("{ type: cargo, package: ripgrep }", ""));
        assert_eq!(
            r.install,
            Some(Cmd::shell("cargo install --locked ripgrep"))
        );
        assert_eq!(
            r.update,
            Some(Cmd::shell("cargo install --locked ripgrep --force"))
        );
        assert_eq!(r.uninstall, Some(Cmd::shell("cargo uninstall ripgrep")));
        let r = resolve(&def(
            "{ type: cargo, package: ripgrep, locked: false }",
            "pin: \"14.1.0\"\n",
        ));
        assert_eq!(
            r.install,
            Some(Cmd::shell("cargo install ripgrep --version 14.1.0"))
        );
    }

    #[test]
    fn explicit_overrides_and_update_fallback() {
        let r = resolve(&def(
            "{ type: script }",
            "install: a\nuninstall: b\nversion: c\ncheck: github:o/r\n",
        ));
        assert_eq!(r.install, Some(Cmd::shell("a")));
        assert_eq!(r.update, Some(Cmd::shell("a")));
        assert_eq!(r.check, Some(CheckSpec::Github("o/r".into())));
        let r = resolve(&def("{ type: npm, package: p }", "uninstall: custom\n"));
        assert_eq!(r.uninstall, Some(Cmd::shell("custom")));
        assert_eq!(r.install, Some(Cmd::shell("npm i -g p")));
    }

    #[test]
    fn github_release_defaults() {
        let r = resolve(&def(
            "{ type: github-release, repo: o/r, asset: \"*.tgz\", bin: tool }",
            "",
        ));
        assert!(matches!(r.install, Some(Cmd::GithubInstall { .. })));
        assert_eq!(r.check, Some(CheckSpec::Github("o/r".into())));
        assert_eq!(
            r.version,
            Some(VersionProbe::Shell {
                script: "tool --version".into()
            })
        );
    }

    #[test]
    fn check_parse() {
        assert_eq!(CheckSpec::parse("npm:x"), CheckSpec::Npm("x".into()));
        assert_eq!(CheckSpec::parse("crates:x"), CheckSpec::Crates("x".into()));
        assert!(matches!(
            CheckSpec::parse("curl x | jq"),
            CheckSpec::Shell(_)
        ));
    }

    #[test]
    fn quoting() {
        assert_eq!(sh_quote("a b"), "'a b'");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
        assert_eq!(sh_quote("@scope/pkg"), "@scope/pkg");
    }
}
