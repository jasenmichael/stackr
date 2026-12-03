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
fn repo_dest_shell(path: &Option<String>) -> String {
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

fn repo_clone_script(url: &str, dest: &str, git_ref: &str, is_update: bool) -> String {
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

fn flatpak_ref(id: &str, branch: Option<&str>) -> String {
    match branch {
        Some(b) if !b.is_empty() => format!("{id}//{b}"),
        _ => id.to_string(),
    }
}

fn flatpak_shim_install(id: &str, bins: &[String]) -> String {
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

fn flatpak_shim_uninstall(bins: &[String]) -> String {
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
    let pin = def.pin.as_deref();
    let mut r = Resolved::default();
    match &def.source {
        Source::Script => {}
        Source::Npm { package } => {
            let p = sh_quote(package);
            // npm 11's install-script policy (`allow-scripts`, checked with npm 11.19.0):
            // by default unlisted install scripts still run with a warning, and with
            // `strict-allow-scripts` they fail the install. `--allow-scripts=<package>`
            // approves the named package's own scripts only, not its dependencies'.
            // Claude Code's native `claude` binary comes from an optionalDep + postinstall;
            // `--include=optional --foreground-scripts` keeps that reliable (a plain
            // `npm i -g` has been observed to land the stub only). Older npm ignores
            // unknown flags. See .agents/docs/verify-notes.md.
            let allow = sh_quote(&format!("--allow-scripts={package}"));
            let npm_i = format!("npm i -g --include=optional --foreground-scripts {allow}");
            r.install = Some(Cmd::shell(match pin {
                Some(v) => format!("{npm_i} {}", sh_quote(&format!("{package}@{v}"))),
                None => format!("{npm_i} {p}"),
            }));
            r.update = Some(Cmd::shell(format!(
                "{npm_i} {}",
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
        Source::Nix { package } => {
            let flake = sh_quote(&format!("nixpkgs#{package}"));
            let re = sh_quote(package);
            let install = format!("{NIX} profile install {flake}");
            // pin skips update when current == pin; install always takes current nixpkgs#attr.
            let _ = pin;
            r.install = Some(Cmd::shell(install.clone()));
            // Remove matching profile entries then reinstall (upgrade-by-name varies by Nix).
            r.update = Some(Cmd::shell(format!(
                "{NIX} profile remove --regex {re} || true\n{install}"
            )));
            r.uninstall = Some(Cmd::shell(format!("{NIX} profile remove --regex {re}")));
            if let Some(b) = def.path_commands().first() {
                r.version = Some(VersionProbe::Shell {
                    script: format!("{} --version", sh_quote(b)),
                });
            }
            r.check = Some(CheckSpec::Nixhub(package.clone()));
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
        Source::Appimage { url, bin, checksum } => {
            let bins = bin.names();
            r.install = Some(Cmd::AppImageInstall {
                url: url.clone(),
                bins: bins.clone(),
                force: false,
                checksum: checksum.clone(),
            });
            r.update = Some(Cmd::AppImageInstall {
                url: url.clone(),
                bins: bins.clone(),
                force: true,
                checksum: checksum.clone(),
            });
            r.uninstall = Some(Cmd::AppImageUninstall { bins: bins.clone() });
            if let Some(b) = bins.first() {
                r.version = Some(VersionProbe::Shell {
                    script: format!("{} --version", sh_quote(b)),
                });
            }
            let _ = pin;
        }
        Source::Deb { url, bin, checksum } => {
            let bins = bin.names();
            r.install = Some(Cmd::DebInstall {
                url: url.clone(),
                bins: bins.clone(),
                force: false,
                checksum: checksum.clone(),
            });
            r.update = Some(Cmd::DebInstall {
                url: url.clone(),
                bins: bins.clone(),
                force: true,
                checksum: checksum.clone(),
            });
            r.uninstall = Some(Cmd::DebUninstall { bins: bins.clone() });
            if let Some(b) = bins.first() {
                r.version = Some(VersionProbe::Shell {
                    script: format!("{} --version", sh_quote(b)),
                });
            }
            let _ = pin;
        }
        Source::Repo { url, git_ref, path } => {
            if let Some(u) = repo_clone_url(def, url) {
                let dest = repo_dest_shell(path);
                let prefer = git_ref
                    .as_deref()
                    .or(pin)
                    .map(str::to_string)
                    .unwrap_or_default();
                r.install = Some(Cmd::shell(repo_clone_script(&u, &dest, &prefer, false)));
                r.update = Some(Cmd::shell(repo_clone_script(&u, &dest, &prefer, true)));
                r.uninstall = Some(Cmd::shell(format!("rm -rf {dest}")));
                r.version = Some(VersionProbe::Shell {
                    script: format!("git -C {dest} describe --tags --always"),
                });
                if let Some(gh) = github_owner_repo_from_url(&u) {
                    r.check = Some(CheckSpec::Github(gh));
                }
            }
        }
        Source::Flatpak {
            id,
            remote,
            branch,
            bin,
        } => {
            let remote = remote.as_deref().unwrap_or("flathub");
            let remote_q = sh_quote(remote);
            let id_q = sh_quote(id);
            let pref = flatpak_ref(id, branch.as_deref());
            let pref_q = sh_quote(&pref);
            let bins = match bin {
                Some(b) => b.names(),
                None => vec![flatpak_default_bin(id)],
            };
            let ensure_remote = format!(
                r#"flatpak remote-add --user --if-not-exists {remote_q} https://dl.flathub.org/repo/flathub.flatpakrepo"#
            );
            let shim_i = flatpak_shim_install(id, &bins);
            let shim_u = flatpak_shim_uninstall(&bins);
            r.install = Some(Cmd::shell(format!(
                "{ensure_remote}\nflatpak install -y --user {remote_q} {pref_q}\n{shim_i}"
            )));
            r.update = Some(Cmd::shell(format!(
                "flatpak update -y --user {id_q}\n{shim_i}"
            )));
            r.uninstall = Some(Cmd::shell(format!(
                "flatpak uninstall -y --user {id_q}\n{shim_u}"
            )));
            r.version = Some(VersionProbe::Shell {
                script: format!(
                    r#"flatpak info --user {id_q} 2>/dev/null | sed -n 's/^Version: //p' | head -n1"#
                ),
            });
            let _ = pin;
        }
        Source::Apt { package } => {
            let p = sh_quote(package);
            r.install = Some(Cmd::shell(format!("sudo apt-get install -y {p}")));
            r.update = Some(Cmd::shell(format!(
                "sudo apt-get install -y --only-upgrade {p}"
            )));
            r.uninstall = Some(Cmd::shell(format!("sudo apt-get remove -y {p}")));
            r.version = Some(VersionProbe::Shell {
                script: format!(r#"dpkg-query -W -f='${{Version}}\n' {p} 2>/dev/null | head -n1"#),
            });
            let _ = pin;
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
            Some(Cmd::shell("sudo apt-get install -y docker.io"))
        );
        assert_eq!(
            r.uninstall,
            Some(Cmd::shell("sudo apt-get remove -y docker.io"))
        );
    }

    #[test]
    fn npm_defaults() {
        let r = resolve(&def("{ type: npm, package: \"@a/b\" }", ""));
        assert_eq!(
            r.install,
            Some(Cmd::shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=@a/b @a/b"
            ))
        );
        assert_eq!(
            r.update,
            Some(Cmd::shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=@a/b @a/b@latest"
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
            Some(Cmd::shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=@a/b @a/b@1.2.3"
            ))
        );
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
        assert_eq!(
            r.install,
            Some(Cmd::shell(
                "npm i -g --include=optional --foreground-scripts --allow-scripts=p p"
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
        let Some(Cmd::Shell { script }) = &r.install else {
            panic!("{:?}", r.install)
        };
        assert_eq!(
            script,
            &format!("{NIX} profile install 'nixpkgs#yq-go'"),
            "{script}"
        );
        assert!(r.env.is_empty(), "{:?}", r.env);
        assert_eq!(
            r.update,
            Some(Cmd::shell(format!(
                "{NIX} profile remove --regex yq-go || true\n{NIX} profile install 'nixpkgs#yq-go'"
            )))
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
            Some(Cmd::shell(format!(
                "{NIX} profile install 'nixpkgs#nodejs'"
            )))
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
        let Some(Cmd::Shell { script }) = &r.install else {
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
        let Some(Cmd::Shell { script }) = &r.install else {
            panic!()
        };
        assert!(script.contains("$HOME/src/y"), "{script}");
        assert!(script.contains("develop"), "{script}");
        assert_eq!(r.check, Some(CheckSpec::Github("x/y".into())));
    }
}
