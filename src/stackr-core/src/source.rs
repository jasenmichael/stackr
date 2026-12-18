//! Resolution of source defaults into concrete commands (§4.3).

use crate::app::{AppDef, AssetSpec};
use serde::Serialize;

/// Package-manager cache environment attached to an install command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstallCache {
    Npm,
    Cargo,
    Nix,
}

/// A command stackr runs for a step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Cmd {
    /// Run through the configured shell.
    Shell {
        script: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        cache: Option<InstallCache>,
    },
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
    /// Built-in AppImage download + link into ~/.local/bin.
    AppImageInstall {
        url: AssetSpec,
        bins: Vec<String>,
        force: bool,
        checksum: Option<String>,
    },
    /// Remove AppImage links from ~/.local/bin.
    AppImageUninstall { bins: Vec<String> },
    /// Built-in .deb download + `dpkg-deb -x` + link bins.
    DebInstall {
        url: AssetSpec,
        bins: Vec<String>,
        force: bool,
        checksum: Option<String>,
    },
    /// Remove deb-placed bins and extract tree.
    DebUninstall { bins: Vec<String> },
}

impl Cmd {
    pub fn shell(s: impl Into<String>) -> Cmd {
        Cmd::Shell {
            script: s.into(),
            cache: None,
        }
    }

    pub fn cached_shell(s: impl Into<String>, cache: InstallCache) -> Cmd {
        Cmd::Shell {
            script: s.into(),
            cache: Some(cache),
        }
    }

    pub fn cache_adapter(&self) -> Option<InstallCache> {
        match self {
            Cmd::Shell { cache, .. } => *cache,
            _ => None,
        }
    }

    /// Human-readable one-line-ish rendering.
    pub fn display(&self) -> String {
        match self {
            Cmd::Shell { script, .. } => script.trim_end().to_string(),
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
            Cmd::AppImageInstall { bins, .. } => format!(
                "(built-in) download AppImage, link {} in ~/.local/bin",
                bins.join(", ")
            ),
            Cmd::AppImageUninstall { bins } => {
                format!(
                    "(built-in) remove AppImage link {} from ~/.local/bin",
                    bins.join(", ")
                )
            }
            Cmd::DebInstall { bins, .. } => format!(
                "(built-in) download .deb, extract and link {} in ~/.local/bin",
                bins.join(", ")
            ),
            Cmd::DebUninstall { bins } => {
                format!(
                    "(built-in) remove deb bins {} from ~/.local/bin",
                    bins.join(", ")
                )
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
    /// nixhub.io (`nixhub:pkg`), index of nixpkgs package versions.
    Nixhub(String),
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
            if let Some(r) = t.strip_prefix("nixhub:") {
                return CheckSpec::Nixhub(r.to_string());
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
            CheckSpec::Nixhub(r) => format!("nixhub:{r}"),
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
    /// Lines for `env.sh`: implicit source lines, then the app's `env:`.
    pub env: Vec<String>,
}

/// Clone URL for `source: repo` — `source.url`, else frontmatter `repo:`.
pub fn repo_clone_url(def: &AppDef, url: &Option<String>) -> Option<String> {
    url.as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            def.repo
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
}

/// Shell expression for the clone destination.
pub(crate) fn repo_dest_shell(path: &Option<String>) -> String {
    match path {
        Some(p) if !p.trim().is_empty() => {
            let p = p.trim();
            // Expand a leading ~/ in the shell; other paths are quoted literally.
            if let Some(rest) = p.strip_prefix("~/") {
                format!("\"$HOME/{}\"", rest.replace('\"', "\\\""))
            } else if p.starts_with('$') {
                p.to_string()
            } else {
                sh_quote(p)
            }
        }
        _ => "\"$STACKR_DIR/repos/$STACKR_APP_ID\"".to_string(),
    }
}

/// `owner/repo` when URL looks like GitHub; used for default `check:`.
pub fn github_owner_repo_from_url(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches(".git");
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ] {
        if let Some(rest) = u.strip_prefix(prefix) {
            let mut parts = rest.split('/').filter(|p| !p.is_empty());
            let owner = parts.next()?;
            let repo = parts.next()?;
            if owner.is_empty() || repo.is_empty() {
                return None;
            }
            return Some(format!("{owner}/{repo}"));
        }
    }
    None
}

pub(crate) fn repo_clone_script(url: &str, dest: &str, git_ref: &str, is_update: bool) -> String {
    let url_q = sh_quote(url);
    let ref_q = sh_quote(git_ref);
    let checkout = if git_ref.is_empty() {
        "true".into()
    } else {
        format!("git -C \"$dest\" checkout --force {ref_q}")
    };
    if is_update {
        format!(
            r#"dest={dest}
url={url_q}
mkdir -p "$(dirname "$dest")"
if [ ! -d "$dest/.git" ]; then
  git clone -- "$url" "$dest"
fi
git -C "$dest" remote set-url origin "$url"
git -C "$dest" fetch --tags --force --prune
{checkout}
git -C "$dest" pull --ff-only 2>/dev/null || true"#
        )
    } else {
        format!(
            r#"dest={dest}
url={url_q}
mkdir -p "$(dirname "$dest")"
if [ ! -d "$dest/.git" ]; then
  git clone -- "$url" "$dest"
fi
{checkout}"#
        )
    }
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

/// Default PATH shim name for a Flatpak id (`org.gimp.GIMP` → `gimp`).
pub fn flatpak_default_bin(id: &str) -> String {
    id.rsplit('.').next().unwrap_or(id).to_ascii_lowercase()
}

pub(crate) fn flatpak_ref(id: &str, branch: Option<&str>) -> String {
    match branch {
        Some(b) if !b.is_empty() => format!("{id}//{b}"),
        _ => id.to_string(),
    }
}

pub(crate) fn flatpak_shim_install(id: &str, bins: &[String]) -> String {
    let idq = sh_quote(id);
    let mut s = String::from(
        r#"bin_dir="${HOME}/.local/bin"
mkdir -p "$bin_dir"
"#,
    );
    for b in bins {
        let bq = sh_quote(b);
        s.push_str(&format!(
            r#"cat >"$bin_dir"/{bq} <<'EOF'
#!/bin/sh
exec flatpak run {idq} "$@"
EOF
chmod 755 "$bin_dir"/{bq}
"#
        ));
    }
    s
}

pub(crate) fn flatpak_shim_uninstall(bins: &[String]) -> String {
    let mut s = String::from(
        r#"bin_dir="${HOME}/.local/bin"
"#,
    );
    for b in bins {
        let bq = sh_quote(b);
        s.push_str(&format!("rm -f \"$bin_dir\"/{bq}\n"));
    }
    s
}

/// `nix` with flakes + nix-command enabled (needed for `nix profile`).
pub const NIX: &str = r#"nix --extra-experimental-features "nix-command flakes""#;

/// Resolve commands for an app definition.
pub fn resolve(def: &AppDef) -> Resolved {
    def.first_source()
        .map(|source| resolve_for(def, source))
        .unwrap_or_default()
}

/// Resolve one explicit provider coordinate for an app.
pub fn resolve_for(def: &AppDef, source: &crate::app::Source) -> Resolved {
    crate::provider::for_source(source).resolve(source, def)
}

pub(crate) fn apply_overrides(def: &AppDef, mut r: Resolved) -> Resolved {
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
    r.env.extend(def.env.iter().cloned());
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
    fn flatpak_defaults_and_shim() {
        let r = resolve(&def(
            "{ type: flatpak, id: org.gimp.GIMP }",
            "exposes: [gimp]\n",
        ));
        let install = r.install.unwrap().display();
        assert!(install.contains("flatpak remote-add --user"), "{install}");
        assert!(
            install.contains("flatpak install -y --user flathub org.gimp.GIMP"),
            "{install}"
        );
        assert!(install.contains("flatpak run org.gimp.GIMP"), "{install}");
        assert!(install.contains("/.local/bin"), "{install}");
        let uninstall = r.uninstall.unwrap().display();
        assert!(
            uninstall.contains("flatpak uninstall -y --user org.gimp.GIMP"),
            "{uninstall}"
        );
        assert_eq!(super::flatpak_default_bin("org.gimp.GIMP"), "gimp");
    }

    #[test]
    fn apt_defaults_need_sudo_flag_on_recipe() {
        let r = resolve(&def(
            "{ type: apt, package: docker.io }",
            "exposes: [docker]\nsudo: true\n",
        ));
        assert_eq!(
            r.install,
            Some(Cmd::shell("sudo /usr/bin/apt-get install -y docker.io"))
        );
        assert_eq!(
            r.uninstall,
            Some(Cmd::shell("sudo /usr/bin/apt-get remove -y docker.io"))
        );
    }

    #[test]
    fn npm_defaults() {
        let r = resolve(&def("{ type: npm, package: \"@a/b\" }", ""));
        assert_eq!(
            r.install.as_ref().and_then(Cmd::cache_adapter),
            Some(InstallCache::Npm)
        );
        assert_eq!(
            r.update.as_ref().and_then(Cmd::cache_adapter),
            Some(InstallCache::Npm)
        );
        assert_eq!(
            r.install,
            Some(Cmd::cached_shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=@a/b @a/b",
                InstallCache::Npm
            ))
        );
        assert_eq!(
            r.update,
            Some(Cmd::cached_shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=@a/b @a/b@latest",
                InstallCache::Npm
            ))
        );
        assert_eq!(r.uninstall, Some(Cmd::shell("npm rm -g @a/b")));
        assert_eq!(r.check, Some(CheckSpec::Npm("@a/b".into())));
        assert_eq!(
            r.version,
            Some(VersionProbe::NpmGlobal {
                package: "@a/b".into()
            })
        );
        let r = resolve(&def("{ type: npm, package: \"@a/b\" }", "pin: \"1.2.3\"\n"));
        assert_eq!(
            r.install,
            Some(Cmd::cached_shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=@a/b @a/b@1.2.3",
                InstallCache::Npm
            ))
        );
    }

    #[test]
    fn cargo_defaults() {
        let r = resolve(&def("{ type: cargo, package: ripgrep }", ""));
        assert_eq!(
            r.install.as_ref().and_then(Cmd::cache_adapter),
            Some(InstallCache::Cargo)
        );
        assert_eq!(
            r.install,
            Some(Cmd::cached_shell(
                "cargo install --locked ripgrep",
                InstallCache::Cargo
            ))
        );
        assert_eq!(
            r.update,
            Some(Cmd::cached_shell(
                "cargo install --locked ripgrep --force",
                InstallCache::Cargo
            ))
        );
        assert_eq!(r.uninstall, Some(Cmd::shell("cargo uninstall ripgrep")));
        let r = resolve(&def(
            "{ type: cargo, package: ripgrep, locked: false }",
            "pin: \"14.1.0\"\n",
        ));
        assert_eq!(
            r.install,
            Some(Cmd::cached_shell(
                "cargo install ripgrep --version 14.1.0",
                InstallCache::Cargo
            ))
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
        assert_eq!(
            r.install,
            Some(Cmd::cached_shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=p p",
                InstallCache::Npm
            ))
        );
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
    fn nix_profile_defaults() {
        let r = resolve(&def("{ type: nix, package: yq-go }", "exposes: [yq]\n"));
        let Some(Cmd::Shell { script, cache }) = &r.install else {
            panic!("{:?}", r.install)
        };
        assert_eq!(*cache, Some(InstallCache::Nix));
        assert_eq!(
            script,
            &format!("{NIX} profile add 'nixpkgs#yq-go'"),
            "{script}"
        );
        assert!(r.env.is_empty(), "{:?}", r.env);
        assert_eq!(
            r.update,
            Some(Cmd::cached_shell(
                format!(
                    "{NIX} profile remove --regex yq-go || true\n{NIX} profile add 'nixpkgs#yq-go'"
                ),
                InstallCache::Nix
            ))
        );
        assert_eq!(
            r.uninstall,
            Some(Cmd::shell(format!("{NIX} profile remove --regex yq-go")))
        );
        assert_eq!(r.check, Some(CheckSpec::Nixhub("yq-go".into())));
        assert_eq!(
            r.version,
            Some(VersionProbe::Shell {
                script: "yq --version".into()
            })
        );
        // pin does not change install command (update-skip only); node uses custom install
        let r = resolve(&def(
            "{ type: nix, package: nodejs }",
            "exposes: [node]\npin: \"24\"\n",
        ));
        assert_eq!(
            r.install,
            Some(Cmd::cached_shell(
                format!("{NIX} profile add 'nixpkgs#nodejs'"),
                InstallCache::Nix
            ))
        );
        let r = resolve(&def("{ type: nix, package: x }", ""));
        assert_eq!(r.version, None);
    }

    #[test]
    fn check_parse() {
        assert_eq!(CheckSpec::parse("npm:x"), CheckSpec::Npm("x".into()));
        assert_eq!(CheckSpec::parse("crates:x"), CheckSpec::Crates("x".into()));
        assert_eq!(CheckSpec::parse("nixhub:x"), CheckSpec::Nixhub("x".into()));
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

    #[test]
    fn repo_defaults_use_frontmatter_repo_and_pin() {
        let d = def(
            "{ type: repo }",
            "repo: https://github.com/acme/demo.git\npin: \"v1.2.3\"\n",
        );
        let r = resolve(&d);
        let Some(Cmd::Shell { script, .. }) = &r.install else {
            panic!("{:?}", r.install)
        };
        assert!(script.contains("git clone"), "{script}");
        assert!(script.contains("github.com/acme/demo"), "{script}");
        assert!(script.contains("v1.2.3"), "{script}");
        assert!(
            script.contains("$STACKR_DIR/repos/$STACKR_APP_ID"),
            "{script}"
        );
        assert_eq!(r.check, Some(CheckSpec::Github("acme/demo".into())));
        assert!(matches!(r.version, Some(VersionProbe::Shell { .. })));
        assert!(matches!(r.uninstall, Some(Cmd::Shell { .. })));
    }

    #[test]
    fn repo_url_override_and_github_parse() {
        assert_eq!(
            github_owner_repo_from_url("https://github.com/o/r.git"),
            Some("o/r".into())
        );
        assert_eq!(
            github_owner_repo_from_url("git@github.com:o/r"),
            Some("o/r".into())
        );
        let r = resolve(&def(
            "{ type: repo, url: \"https://github.com/x/y\", ref: develop, path: \"~/src/y\" }",
            "",
        ));
        let Some(Cmd::Shell { script, .. }) = &r.install else {
            panic!()
        };
        assert!(script.contains("$HOME/src/y"), "{script}");
        assert!(script.contains("develop"), "{script}");
        assert_eq!(r.check, Some(CheckSpec::Github("x/y".into())));
    }
}
