use super::{Detection, Provider, TrustTier};
use crate::app::{AppDef, AssetSpec, Source};
use crate::host::HostProfile;
use crate::source::{self, CheckSpec, Cmd, InstallCache, Resolved, VersionProbe};

pub(super) struct BuiltinProvider {
    id: &'static str,
    validate: fn(&Source, &AppDef) -> Vec<String>,
    resolve_defaults: fn(&Source, &AppDef) -> Resolved,
}

impl BuiltinProvider {
    const fn new(
        id: &'static str,
        validate: fn(&Source, &AppDef) -> Vec<String>,
        resolve_defaults: fn(&Source, &AppDef) -> Resolved,
    ) -> Self {
        Self {
            id,
            validate,
            resolve_defaults,
        }
    }
}

impl Provider for BuiltinProvider {
    fn id(&self) -> &'static str {
        self.id
    }

    fn trust_tier(&self) -> TrustTier {
        match self.id {
            "script" => TrustTier::Untrusted,
            "apt" => TrustTier::System,
            _ => TrustTier::Community,
        }
    }

    fn supports_host(&self, host: &HostProfile) -> bool {
        match self.id {
            "appimage" | "deb" | "flatpak" | "apt" => {
                if host.os != "linux" {
                    return false;
                }
                if matches!(self.id, "deb" | "apt") {
                    host.distro.id == "debian"
                        || host.distro.id == "ubuntu"
                        || host.distro.id_like.iter().any(|id| id == "debian")
                } else {
                    true
                }
            }
            _ => true,
        }
    }

    fn detect(&self, host: &HostProfile) -> Detection {
        let manager = match self.id {
            "npm" => Some("npm"),
            "cargo" => Some("cargo"),
            "nix" => Some("nix"),
            "repo" => Some("git"),
            "deb" => Some("dpkg-deb"),
            "flatpak" => Some("flatpak"),
            "apt" => Some("apt"),
            _ => None,
        };
        match manager {
            Some(id) if host.manager_available(id) => Detection::Available,
            Some(_) => Detection::Unavailable,
            None => Detection::Available,
        }
    }

    fn validate(&self, source: &Source, def: &AppDef) -> Vec<String> {
        (self.validate)(source, def)
    }

    fn resolve_defaults(&self, source: &Source, def: &AppDef) -> Resolved {
        (self.resolve_defaults)(source, def)
    }
}

pub(super) static SCRIPT: BuiltinProvider =
    BuiltinProvider::new("script", no_validation, empty_defaults);
pub(super) static NPM: BuiltinProvider = BuiltinProvider::new("npm", validate_package, resolve_npm);
pub(super) static CARGO: BuiltinProvider =
    BuiltinProvider::new("cargo", validate_package, resolve_cargo);
pub(super) static GITHUB_RELEASE: BuiltinProvider = BuiltinProvider::new(
    "github-release",
    validate_github_release,
    resolve_github_release,
);
pub(super) static NIX: BuiltinProvider = BuiltinProvider::new("nix", validate_package, resolve_nix);
pub(super) static REPO: BuiltinProvider = BuiltinProvider::new("repo", validate_repo, resolve_repo);
pub(super) static APPIMAGE: BuiltinProvider =
    BuiltinProvider::new("appimage", validate_download, resolve_appimage);
pub(super) static DEB: BuiltinProvider =
    BuiltinProvider::new("deb", validate_download, resolve_deb);
pub(super) static FLATPAK: BuiltinProvider =
    BuiltinProvider::new("flatpak", validate_flatpak, resolve_flatpak);
pub(super) static APT: BuiltinProvider = BuiltinProvider::new("apt", validate_apt, resolve_apt);

pub(super) static ALL: [&'static dyn Provider; 10] = [
    &SCRIPT,
    &NPM,
    &CARGO,
    &GITHUB_RELEASE,
    &NIX,
    &REPO,
    &APPIMAGE,
    &DEB,
    &FLATPAK,
    &APT,
];

fn no_validation(_: &Source, _: &AppDef) -> Vec<String> {
    Vec::new()
}

fn empty_defaults(_: &Source, _: &AppDef) -> Resolved {
    Resolved::default()
}

fn validate_package(source: &Source, _def: &AppDef) -> Vec<String> {
    let package = match source {
        Source::Npm { package } | Source::Cargo { package, .. } | Source::Nix { package } => {
            package
        }
        _ => return Vec::new(),
    };
    if package.trim().is_empty() {
        return vec!["source.package must not be empty".into()];
    }
    if !crate::registry::valid_package(source, package) {
        return vec![format!(
            "source.package '{package}' is not a valid {} package name (and must not start with '-')",
            source.kind()
        )];
    }
    Vec::new()
}

fn validate_bins(bins: Vec<String>, empty_message: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if bins.is_empty() {
        errors.push(empty_message.into());
    }
    for bin in bins {
        if !crate::github::valid_bin_name(&bin) {
            errors.push(format!(
                "source.bin '{bin}' must be a plain file name (no '/', '\\', '..' or leading '.'), and not sudo/su/doas"
            ));
        }
    }
    errors
}

fn validate_github_release(source: &Source, _def: &AppDef) -> Vec<String> {
    let Source::GithubRelease { repo, bin, .. } = source else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    if !crate::registry::valid_repo(repo) {
        errors.push(format!(
            "source.repo '{repo}' must be owner/repo (letters, digits, '_', '.', '-')"
        ));
    }
    errors.extend(validate_bins(
        bin.names(),
        "source.bin must name at least one binary",
    ));
    errors
}

fn validate_download(source: &Source, _def: &AppDef) -> Vec<String> {
    let (url, bin, checksum) = match source {
        Source::Appimage { url, bin, checksum } | Source::Deb { url, bin, checksum } => {
            (url, bin, checksum)
        }
        _ => return Vec::new(),
    };
    let mut errors = Vec::new();
    let empty_url = match url {
        AssetSpec::One(url) => url.trim().is_empty(),
        AssetSpec::PerPlatform(urls) => {
            urls.is_empty() || urls.values().all(|url| url.trim().is_empty())
        }
    };
    if empty_url {
        errors.push("source.url must not be empty".into());
    }
    if let Some(checksum) = checksum
        && let Err(error) = crate::github::parse_checksum(checksum)
    {
        errors.push(format!("source.checksum: {error}"));
    }
    errors.extend(validate_bins(
        bin.names(),
        "source.bin must name at least one binary",
    ));
    errors
}

fn validate_flatpak(source: &Source, _def: &AppDef) -> Vec<String> {
    let Source::Flatpak {
        id,
        remote,
        branch,
        bin,
    } = source
    else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    if !crate::registry::valid_flatpak_id(id) {
        errors.push(format!(
            "source.id '{id}' must look like a Flatpak id (e.g. org.gimp.GIMP)"
        ));
    }
    if remote
        .as_ref()
        .is_some_and(|remote| remote.trim().is_empty())
    {
        errors.push("source.remote must not be empty when set".into());
    }
    if branch
        .as_ref()
        .is_some_and(|branch| branch.trim().is_empty())
    {
        errors.push("source.branch must not be empty when set".into());
    }
    let bins = bin
        .as_ref()
        .map(|bin| bin.names())
        .unwrap_or_else(|| vec![source::flatpak_default_bin(id)]);
    errors.extend(validate_bins(
        bins,
        "source.bin must name at least one binary when set",
    ));
    errors
}

fn validate_apt(source: &Source, def: &AppDef) -> Vec<String> {
    let Source::Apt { package } = source else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    if package.trim().is_empty() || !crate::registry::valid_apt_package(package) {
        errors.push(format!(
            "source.package '{package}' is not a valid apt package name"
        ));
    }
    if !def.sudo {
        errors.push("source type 'apt' requires sudo: true (system package)".into());
    }
    errors
}

fn validate_repo(source: &Source, def: &AppDef) -> Vec<String> {
    let Source::Repo { url, path, .. } = source else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    if source::repo_clone_url(def, url).is_none() {
        errors.push(
            "source type 'repo' needs source.url or frontmatter repo: (git clone URL)".into(),
        );
    }
    if path.as_ref().is_some_and(|path| path.trim().is_empty()) {
        errors.push("source.path must not be empty when set".into());
    }
    errors
}

fn resolve_npm(source: &Source, def: &AppDef) -> Resolved {
    let Source::Npm { package } = source else {
        return Resolved::default();
    };
    let package_q = source::sh_quote(package);
    // npm 11's install-script policy (`allow-scripts`, checked with npm 11.19.0):
    // by default unlisted install scripts still run with a warning, and with
    // `strict-allow-scripts` they fail the install. `--allow-scripts=<package>`
    // approves the named package's own scripts only, not its dependencies'.
    // Claude Code's native `claude` binary comes from an optionalDep + postinstall;
    // `--include=optional --foreground-scripts` keeps that reliable (a plain
    // `npm i -g` has been observed to land the stub only). Older npm ignores
    // unknown flags. See .agents/docs/verify-notes.md.
    let allow = source::sh_quote(&format!("--allow-scripts={package}"));
    let install = format!("npm i -g --include=optional --foreground-scripts {allow}");
    Resolved {
        install: Some(Cmd::cached_shell(
            match def.pin.as_deref() {
                Some(version) => format!(
                    "{install} {}",
                    source::sh_quote(&format!("{package}@{version}"))
                ),
                None => format!("{install} {package_q}"),
            },
            InstallCache::Npm,
        )),
        update: Some(Cmd::cached_shell(
            format!(
                "{install} {}",
                source::sh_quote(&format!("{package}@latest"))
            ),
            InstallCache::Npm,
        )),
        uninstall: Some(Cmd::shell(format!("npm rm -g {package_q}"))),
        version: Some(VersionProbe::NpmGlobal {
            package: package.clone(),
        }),
        check: Some(CheckSpec::Npm(package.clone())),
        ..Resolved::default()
    }
}

fn resolve_cargo(source: &Source, def: &AppDef) -> Resolved {
    let Source::Cargo { package, locked } = source else {
        return Resolved::default();
    };
    let package_q = source::sh_quote(package);
    let locked = if *locked { " --locked" } else { "" };
    let version = def
        .pin
        .as_deref()
        .map(|version| format!(" --version {}", source::sh_quote(version)))
        .unwrap_or_default();
    Resolved {
        install: Some(Cmd::cached_shell(
            format!("cargo install{locked} {package_q}{version}"),
            InstallCache::Cargo,
        )),
        update: Some(Cmd::cached_shell(
            format!("cargo install{locked} {package_q} --force"),
            InstallCache::Cargo,
        )),
        uninstall: Some(Cmd::shell(format!("cargo uninstall {package_q}"))),
        version: Some(VersionProbe::CargoList {
            package: package.clone(),
        }),
        check: Some(CheckSpec::Crates(package.clone())),
        ..Resolved::default()
    }
}

fn resolve_nix(source: &Source, def: &AppDef) -> Resolved {
    let Source::Nix { package } = source else {
        return Resolved::default();
    };
    let flake = source::sh_quote(&format!("nixpkgs#{package}"));
    let package_q = source::sh_quote(package);
    let install = format!("{} profile add {flake}", source::NIX);
    Resolved {
        install: Some(Cmd::cached_shell(install.clone(), InstallCache::Nix)),
        update: Some(Cmd::cached_shell(
            format!(
                "{} profile remove --regex {package_q} || true\n{install}",
                source::NIX
            ),
            InstallCache::Nix,
        )),
        uninstall: Some(Cmd::shell(format!(
            "{} profile remove --regex {package_q}",
            source::NIX
        ))),
        version: def.path_commands().first().map(|bin| VersionProbe::Shell {
            script: format!("{} --version", source::sh_quote(bin)),
        }),
        check: Some(CheckSpec::Nixhub(package.clone())),
        ..Resolved::default()
    }
}

fn resolve_github_release(source: &Source, def: &AppDef) -> Resolved {
    let Source::GithubRelease { repo, asset, bin } = source else {
        return Resolved::default();
    };
    let bins = bin.names();
    Resolved {
        install: Some(Cmd::GithubInstall {
            repo: repo.clone(),
            asset: asset.clone(),
            bins: bins.clone(),
            version: def.pin.clone(),
        }),
        update: Some(Cmd::GithubInstall {
            repo: repo.clone(),
            asset: asset.clone(),
            bins: bins.clone(),
            version: None,
        }),
        uninstall: Some(Cmd::GithubUninstall { bins: bins.clone() }),
        version: bins.first().map(|bin| VersionProbe::Shell {
            script: format!("{} --version", source::sh_quote(bin)),
        }),
        check: Some(CheckSpec::Github(repo.clone())),
        ..Resolved::default()
    }
}

fn resolve_appimage(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Appimage { url, bin, checksum } = source else {
        return Resolved::default();
    };
    let bins = bin.names();
    Resolved {
        install: Some(Cmd::AppImageInstall {
            url: url.clone(),
            bins: bins.clone(),
            force: false,
            checksum: checksum.clone(),
        }),
        update: Some(Cmd::AppImageInstall {
            url: url.clone(),
            bins: bins.clone(),
            force: true,
            checksum: checksum.clone(),
        }),
        uninstall: Some(Cmd::AppImageUninstall { bins: bins.clone() }),
        version: bins.first().map(|bin| VersionProbe::Shell {
            script: format!("{} --version", source::sh_quote(bin)),
        }),
        ..Resolved::default()
    }
}

fn resolve_deb(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Deb { url, bin, checksum } = source else {
        return Resolved::default();
    };
    let bins = bin.names();
    Resolved {
        install: Some(Cmd::DebInstall {
            url: url.clone(),
            bins: bins.clone(),
            force: false,
            checksum: checksum.clone(),
        }),
        update: Some(Cmd::DebInstall {
            url: url.clone(),
            bins: bins.clone(),
            force: true,
            checksum: checksum.clone(),
        }),
        uninstall: Some(Cmd::DebUninstall { bins: bins.clone() }),
        version: bins.first().map(|bin| VersionProbe::Shell {
            script: format!("{} --version", source::sh_quote(bin)),
        }),
        ..Resolved::default()
    }
}

fn resolve_repo(source: &Source, def: &AppDef) -> Resolved {
    let Source::Repo { url, git_ref, path } = source else {
        return Resolved::default();
    };
    let Some(url) = source::repo_clone_url(def, url) else {
        return Resolved::default();
    };
    let dest = source::repo_dest_shell(path);
    let git_ref = git_ref
        .as_deref()
        .or(def.pin.as_deref())
        .unwrap_or_default();
    Resolved {
        install: Some(Cmd::shell(source::repo_clone_script(
            &url, &dest, git_ref, false,
        ))),
        update: Some(Cmd::shell(source::repo_clone_script(
            &url, &dest, git_ref, true,
        ))),
        uninstall: Some(Cmd::shell(format!("rm -rf {dest}"))),
        version: Some(VersionProbe::Shell {
            script: format!("git -C {dest} describe --tags --always"),
        }),
        check: source::github_owner_repo_from_url(&url).map(CheckSpec::Github),
        ..Resolved::default()
    }
}

fn resolve_flatpak(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Flatpak {
        id,
        remote,
        branch,
        bin,
    } = source
    else {
        return Resolved::default();
    };
    let remote = remote.as_deref().unwrap_or("flathub");
    let remote_q = source::sh_quote(remote);
    let id_q = source::sh_quote(id);
    let flatpak_ref = source::flatpak_ref(id, branch.as_deref());
    let flatpak_ref_q = source::sh_quote(&flatpak_ref);
    let bins = bin
        .as_ref()
        .map(|bin| bin.names())
        .unwrap_or_else(|| vec![source::flatpak_default_bin(id)]);
    let ensure_remote = format!(
        "flatpak remote-add --user --if-not-exists {remote_q} https://dl.flathub.org/repo/flathub.flatpakrepo"
    );
    let shim_install = source::flatpak_shim_install(id, &bins);
    let shim_uninstall = source::flatpak_shim_uninstall(&bins);
    Resolved {
        install: Some(Cmd::shell(format!(
            "{ensure_remote}\nflatpak install -y --user {remote_q} {flatpak_ref_q}\n{shim_install}"
        ))),
        update: Some(Cmd::shell(format!(
            "flatpak update -y --user {id_q}\n{shim_install}"
        ))),
        uninstall: Some(Cmd::shell(format!(
            "flatpak uninstall -y --user {id_q}\n{shim_uninstall}"
        ))),
        version: Some(VersionProbe::Shell {
            script: format!(
                "flatpak info --user {id_q} 2>/dev/null | sed -n 's/^Version: //p' | head -n1"
            ),
        }),
        ..Resolved::default()
    }
}

fn resolve_apt(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Apt { package } = source else {
        return Resolved::default();
    };
    let package = source::sh_quote(package);
    Resolved {
        install: Some(Cmd::shell(format!("sudo apt-get install -y {package}"))),
        update: Some(Cmd::shell(format!(
            "sudo apt-get install -y --only-upgrade {package}"
        ))),
        uninstall: Some(Cmd::shell(format!("sudo apt-get remove -y {package}"))),
        version: Some(VersionProbe::Shell {
            script: format!("dpkg-query -W -f='${{Version}}\\n' {package} 2>/dev/null | head -n1"),
        }),
        ..Resolved::default()
    }
}
