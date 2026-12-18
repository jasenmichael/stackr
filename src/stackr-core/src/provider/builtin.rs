use super::{Detection, Provider, TrustTier};
use crate::app::{AppDef, AssetSpec, Source};
use crate::check::RegistryClient;
use crate::host::HostProfile;
use crate::probe::{self, ProbeCtx};
use crate::runner::Env;
use crate::source::{self, CheckSpec, Cmd, InstallCache, Resolved, VersionProbe};
use crate::state::Owner;
use std::path::Path;
use std::time::Duration;

const OWNER_TIMEOUT: Duration = Duration::from_secs(10);
const DPKG_QUERY: &str = "/usr/bin/dpkg-query";
const DPKG: &str = "/usr/bin/dpkg";
const APT_CACHE: &str = "/usr/bin/apt-cache";
const APT_GET: &str = "/usr/bin/apt-get";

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
            "appimage" | "deb" | "flatpak" | "apt" | "dnf" | "pacman" | "apk" => {
                if host.os != "linux" {
                    return false;
                }
                match self.id {
                    "deb" | "apt" => {
                        host.distro.id == "debian"
                            || host.distro.id == "ubuntu"
                            || host.distro.id_like.iter().any(|id| id == "debian")
                    }
                    "dnf" => {
                        ["fedora", "rhel", "centos", "rocky", "almalinux", "nobara"]
                            .contains(&host.distro.id.as_str())
                            || host
                                .distro
                                .id_like
                                .iter()
                                .any(|id| matches!(id.as_str(), "fedora" | "rhel" | "centos"))
                    }
                    "pacman" => {
                        host.distro.id == "arch"
                            || host.distro.id == "manjaro"
                            || host.distro.id_like.iter().any(|id| id == "arch")
                    }
                    "apk" => {
                        host.distro.id == "alpine"
                            || host.distro.id_like.iter().any(|id| id == "alpine")
                    }
                    _ => true,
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
            "dnf" => Some("dnf"),
            "pacman" => Some("pacman"),
            "apk" => Some("apk"),
            "compose" => Some("docker"),
            _ => None,
        };
        match manager {
            Some(id) if host.manager_available(id) => Detection::Available,
            Some(_) => Detection::Unavailable,
            None => Detection::Available,
        }
    }

    fn detect_owner(&self, realpath: &Path, ctx: &ProbeCtx) -> Option<Owner> {
        match self.id {
            "apt" => detect_apt_owner(realpath, ctx),
            "nix" => detect_nix_owner(realpath, ctx),
            _ => None,
        }
    }

    fn validate_owner(&self, owner: &Owner) -> Result<(), String> {
        if owner.provider != self.id {
            return Err(format!(
                "owner provider '{}' does not match '{}'",
                owner.provider, self.id
            ));
        }
        let valid = match self.id {
            "apt" => crate::registry::valid_apt_package(&owner.package),
            "dnf" | "pacman" | "apk" => crate::registry::valid_linux_pm_package(&owner.package),
            "nix" => crate::registry::valid_nix_package(&owner.package),
            _ => true,
        };
        valid
            .then_some(())
            .ok_or_else(|| format!("invalid {} owner package '{}'", self.id, owner.package))
    }

    fn current_version(&self, owner: &Owner, ctx: &ProbeCtx) -> Result<Option<String>, String> {
        self.validate_owner(owner)?;
        Ok(match self.id {
            "apt" => apt_installed_version(&owner.package, ctx),
            _ => None,
        })
    }

    fn check_latest(
        &self,
        owner: &Owner,
        ctx: &ProbeCtx,
        client: &dyn RegistryClient,
    ) -> Result<Option<String>, String> {
        self.validate_owner(owner)?;
        match self.id {
            "apt" => {
                let output = capture(ctx, Path::new(APT_CACHE), &["policy", &owner.package])
                    .ok_or_else(|| format!("{APT_CACHE} policy failed for '{}'", owner.package))?;
                Ok(parse_apt_candidate(&output.stdout))
            }
            "nix" => client
                .nixhub_latest(&owner.package)
                .map(|latest| Some(crate::version::normalize(&latest))),
            _ => Ok(None),
        }
    }

    fn owner_update_needs_sudo(&self) -> bool {
        matches!(self.id, "apt" | "dnf" | "pacman" | "apk")
    }

    fn plan_owner_update(
        &self,
        owner: &Owner,
        allow_sudo: &[String],
    ) -> Result<Option<Cmd>, String> {
        self.validate_owner(owner)?;
        match self.id {
            "apt" => {
                if !allow_sudo.iter().any(|id| id == "apt") {
                    return Err("apt owner update needs 'apt' in providers.allow_sudo".into());
                }
                let package = source::sh_quote(&owner.package);
                Ok(Some(Cmd::shell(format!(
                    "sudo {APT_GET} install -y --only-upgrade {package}"
                ))))
            }
            "dnf" | "pacman" | "apk" => {
                if !allow_sudo.iter().any(|id| id == self.id) {
                    return Err(format!(
                        "{id} owner update needs '{id}' in providers.allow_sudo",
                        id = self.id
                    ));
                }
                let package = source::sh_quote(&owner.package);
                Ok(linux_pm_update_cmd(self.id, &package).map(Cmd::shell))
            }
            "nix" => {
                let flake = source::sh_quote(&format!("nixpkgs#{}", owner.package));
                let package_q = source::sh_quote(&owner.package);
                let install = format!("{} profile add {flake}", source::NIX);
                Ok(Some(Cmd::cached_shell(
                    format!(
                        "{} profile remove --regex {package_q} || true\n{install}",
                        source::NIX
                    ),
                    InstallCache::Nix,
                )))
            }
            _ => Ok(None),
        }
    }

    fn validate(&self, source: &Source, def: &AppDef) -> Vec<String> {
        (self.validate)(source, def)
    }

    fn resolve_defaults(&self, source: &Source, def: &AppDef) -> Resolved {
        (self.resolve_defaults)(source, def)
    }
}

fn capture(ctx: &ProbeCtx, program: &Path, args: &[&str]) -> Option<crate::runner::Captured> {
    let env = Env {
        path: ctx.path.clone(),
        vars: Vec::new(),
    };
    ctx.command_runner
        .capture(program, args, None, &env, Some(OWNER_TIMEOUT))
        .ok()
        .filter(crate::runner::Captured::success)
}

fn detect_apt_owner(realpath: &Path, ctx: &ProbeCtx) -> Option<Owner> {
    let path = realpath.to_str()?;
    let output = capture(ctx, Path::new(DPKG_QUERY), &["-S", path])
        .or_else(|| capture(ctx, Path::new(DPKG), &["-S", path]))?;
    let package = parse_dpkg_search(&output.stdout, path)?;
    let reference = apt_installed_version(&package, ctx);
    Some(Owner {
        provider: "apt".into(),
        package,
        reference,
    })
}

fn apt_installed_version(package: &str, ctx: &ProbeCtx) -> Option<String> {
    capture(
        ctx,
        Path::new(DPKG_QUERY),
        &["-W", "-f=${Version}\\n", package],
    )
    .and_then(|output| {
        output
            .stdout
            .lines()
            .map(str::trim)
            .find(|version| !version.is_empty())
            .map(str::to_string)
    })
}

fn parse_dpkg_search(output: &str, path: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let (package_with_arch, owned_path) = line.split_once(": ")?;
        if owned_path.trim() != path {
            return None;
        }
        let package = package_with_arch
            .split_once(':')
            .map_or(package_with_arch, |(package, _)| package);
        crate::registry::valid_apt_package(package).then(|| package.to_string())
    })
}

fn parse_apt_candidate(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let candidate = line.trim().strip_prefix("Candidate:")?.trim();
        (!candidate.is_empty() && candidate != "(none)").then(|| candidate.to_string())
    })
}

fn detect_nix_owner(realpath: &Path, ctx: &ProbeCtx) -> Option<Owner> {
    if !realpath.starts_with("/nix/store") {
        return None;
    }
    let nix = probe::which_in("nix", &ctx.path)?;
    if !nix.is_absolute() {
        return None;
    }
    let output = capture(
        ctx,
        &nix,
        &[
            "--extra-experimental-features",
            "nix-command flakes",
            "profile",
            "list",
            "--json",
        ],
    )?;
    let package = parse_nix_profile(&output.stdout, realpath)?;
    Some(Owner {
        provider: "nix".into(),
        package,
        reference: None,
    })
}

fn parse_nix_profile(output: &str, realpath: &Path) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(output).ok()?;
    let entries = json
        .get("elements")
        .and_then(serde_json::Value::as_object)
        .or_else(|| json.as_object())?;
    entries.iter().find_map(|(name, entry)| {
        let entry = entry.as_object()?;
        let owns_path = entry
            .get("storePaths")
            .and_then(serde_json::Value::as_array)?
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(Path::new)
            .any(|store_path| {
                store_path.starts_with("/nix/store") && realpath.starts_with(store_path)
            });
        if !owns_path {
            return None;
        }
        entry
            .get("attrPath")
            .and_then(serde_json::Value::as_str)
            .and_then(nix_package_from_attr)
            .or_else(|| crate::registry::valid_nix_package(name).then(|| name.to_string()))
    })
}

fn nix_package_from_attr(attr: &str) -> Option<String> {
    let parts = attr.split('.').collect::<Vec<_>>();
    let package = match parts.as_slice() {
        ["legacyPackages" | "packages", _system, package @ ..] if !package.is_empty() => {
            package.join(".")
        }
        _ => attr.to_string(),
    };
    crate::registry::valid_nix_package(&package).then_some(package)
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
pub(super) static DIR: BuiltinProvider = BuiltinProvider::new("dir", validate_dir, resolve_dir);
pub(super) static COMPOSE: BuiltinProvider =
    BuiltinProvider::new("compose", validate_compose, resolve_compose);
pub(super) static APPIMAGE: BuiltinProvider =
    BuiltinProvider::new("appimage", validate_download, resolve_appimage);
pub(super) static DEB: BuiltinProvider =
    BuiltinProvider::new("deb", validate_download, resolve_deb);
pub(super) static FLATPAK: BuiltinProvider =
    BuiltinProvider::new("flatpak", validate_flatpak, resolve_flatpak);
pub(super) static APT: BuiltinProvider = BuiltinProvider::new("apt", validate_apt, resolve_apt);
pub(super) static DNF: BuiltinProvider = BuiltinProvider::new("dnf", validate_dnf, resolve_dnf);
pub(super) static PACMAN: BuiltinProvider =
    BuiltinProvider::new("pacman", validate_pacman, resolve_pacman);
pub(super) static APK: BuiltinProvider = BuiltinProvider::new("apk", validate_apk, resolve_apk);

pub(super) static ALL: [&'static dyn Provider; 15] = [
    &SCRIPT,
    &NPM,
    &CARGO,
    &GITHUB_RELEASE,
    &NIX,
    &REPO,
    &DIR,
    &COMPOSE,
    &APPIMAGE,
    &DEB,
    &FLATPAK,
    &APT,
    &DNF,
    &PACMAN,
    &APK,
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
    let Source::Apt {
        package,
        repo,
        keyring,
    } = source
    else {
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
    errors.extend(validate_apt_repo_keyring(repo.as_ref(), keyring.as_ref()));
    errors
}

fn validate_apt_repo_keyring(
    repo: Option<&crate::app::AptRepo>,
    keyring: Option<&crate::app::AptKeyring>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(repo) = repo else {
        if let Some(keyring) = keyring {
            if normalize_fingerprint(&keyring.fingerprint).is_none() {
                errors.push(format!(
                    "source.keyring.fingerprint '{}' is not a valid hex fingerprint",
                    keyring.fingerprint
                ));
            }
            if let Some(url) = &keyring.url {
                errors.extend(reject_insecure_apt_url(url, "source.keyring.url"));
            }
        }
        return errors;
    };
    if repo.uris.is_empty() {
        errors.push("source.repo.uris must not be empty when repo is set".into());
    }
    if repo.suites.is_empty() {
        errors.push("source.repo.suites must not be empty when repo is set".into());
    }
    for uri in &repo.uris {
        errors.extend(reject_insecure_apt_url(uri, "source.repo.uris"));
        if uri.to_ascii_lowercase().contains("trusted=yes") {
            errors.push("source.repo must not use trusted=yes".into());
        }
    }
    let Some(keyring) = keyring else {
        errors.push("source.keyring.fingerprint is required when source.repo is set".into());
        return errors;
    };
    if normalize_fingerprint(&keyring.fingerprint).is_none() {
        errors.push(format!(
            "source.keyring.fingerprint '{}' is not a valid hex fingerprint",
            keyring.fingerprint
        ));
    }
    match &keyring.url {
        None => errors.push(
            "source.keyring.url is required when source.repo is set (signed-by keyring)".into(),
        ),
        Some(url) => {
            errors.extend(reject_insecure_apt_url(url, "source.keyring.url"));
            if url.to_ascii_lowercase().contains("trusted=yes") {
                errors.push("source.keyring.url must not use trusted=yes".into());
            }
        }
    }
    errors
}

fn reject_insecure_apt_url(url: &str, field: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let trimmed = url.trim();
    if trimmed.is_empty() {
        errors.push(format!("{field} must not be empty"));
        return errors;
    }
    if trimmed.to_ascii_lowercase().starts_with("http://") {
        errors.push(format!(
            "{field} must use https (http unsigned repos are refused)"
        ));
    }
    if trimmed.to_ascii_lowercase().contains("trusted=yes") {
        errors.push(format!("{field} must not use trusted=yes"));
    }
    errors
}

/// Normalize an apt key fingerprint to lowercase hex with no separators.
pub(crate) fn normalize_fingerprint(raw: &str) -> Option<String> {
    let hex: String = raw
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    matches!(hex.len(), 40 | 64).then_some(hex)
}

/// Refuse when an observed fingerprint does not match the recipe pin.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn apt_fingerprint_matches(expected: &str, observed: &str) -> bool {
    match (
        normalize_fingerprint(expected),
        normalize_fingerprint(observed),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn validate_repo(source: &Source, def: &AppDef) -> Vec<String> {
    let Source::Repo {
        url, path, runtime, ..
    } = source
    else {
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
    if let Some(runtime) = runtime {
        match runtime.as_str() {
            "npm" | "node" => {}
            other => errors.push(format!(
                "source.runtime '{other}' is unsupported (allowed: npm)"
            )),
        }
    }
    errors
}

fn validate_dir(source: &Source, _def: &AppDef) -> Vec<String> {
    let Source::Dir { path, link_bins } = source else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    if path.trim().is_empty() {
        errors.push("source.path must not be empty for type 'dir'".into());
    }
    if !link_bins.is_empty() {
        errors.extend(validate_bins(
            link_bins.clone(),
            "source.link_bins must name at least one binary when set",
        ));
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
    let Source::Repo {
        url,
        git_ref,
        path,
        runtime,
    } = source
    else {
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
    let runtime_setup = match runtime.as_deref() {
        Some("node" | "npm") => format!("\n(cd {dest} && npm ci --ignore-scripts)"),
        _ => String::new(),
    };
    let install = format!(
        "{}{runtime_setup}",
        source::repo_clone_script(&url, &dest, git_ref, false)
    );
    let update = format!(
        "{}{runtime_setup}",
        source::repo_clone_script(&url, &dest, git_ref, true)
    );
    Resolved {
        install: Some(Cmd::shell(install)),
        update: Some(Cmd::shell(update)),
        uninstall: Some(Cmd::shell(format!("rm -rf {dest}"))),
        version: Some(VersionProbe::Shell {
            script: format!("git -C {dest} describe --tags --always"),
        }),
        check: source::github_owner_repo_from_url(&url).map(CheckSpec::Github),
        ..Resolved::default()
    }
}

fn resolve_dir(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Dir { path, link_bins } = source else {
        return Resolved::default();
    };
    let path_q = source::sh_quote(path);
    let mut install = format!(
        "src={path_q}\ntest -d \"$src\"\nbin_dir=\"${{HOME}}/.local/bin\"\nmkdir -p \"$bin_dir\"\n"
    );
    for bin in link_bins {
        let bq = source::sh_quote(bin);
        install.push_str(&format!("ln -sfn \"$src\"/{bq} \"$bin_dir\"/{bq}\n"));
    }
    let uninstall = if link_bins.is_empty() {
        Some(Cmd::shell("true"))
    } else {
        let mut script = String::from("bin_dir=\"${HOME}/.local/bin\"\n");
        for bin in link_bins {
            let bq = source::sh_quote(bin);
            script.push_str(&format!("rm -f \"$bin_dir\"/{bq}\n"));
        }
        Some(Cmd::shell(script))
    };
    Resolved {
        install: Some(Cmd::shell(install)),
        update: Some(Cmd::shell(format!("test -d {path_q}"))),
        uninstall,
        version: Some(VersionProbe::Shell {
            script: format!("test -d {path_q} && printf present\\n"),
        }),
        ..Resolved::default()
    }
}

fn validate_compose(source: &Source, _def: &AppDef) -> Vec<String> {
    let Source::Compose { file, project } = source else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    if file.trim().is_empty() {
        errors.push("source.file must not be empty for type 'compose'".into());
    }
    if project.trim().is_empty() {
        errors.push("source.project must not be empty for type 'compose'".into());
    }
    if !file.trim().is_empty() {
        match std::fs::read_to_string(file) {
            Ok(text) => errors.extend(compose_security_lint(&text)),
            Err(error) => errors.push(format!(
                "source.file '{file}' could not be read for compose lint: {error}"
            )),
        }
    }
    errors
}

/// Hard-fail patterns for root-equivalent Compose configs (simple string scan).
pub(crate) fn compose_security_lint(text: &str) -> Vec<String> {
    const FORBIDDEN: &[(&str, &str)] = &[
        ("privileged: true", "privileged: true"),
        ("/var/run/docker.sock", "/var/run/docker.sock"),
        ("network_mode: host", "network_mode: host"),
        ("pid: host", "pid: host"),
        ("ipc: host", "ipc: host"),
    ];
    let mut errors = Vec::new();
    for (needle, label) in FORBIDDEN {
        if text.contains(needle) {
            errors.push(format!(
                "compose file hard-fails security lint: contains '{label}'"
            ));
        }
    }
    errors
}

fn resolve_compose(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Compose { file, project } = source else {
        return Resolved::default();
    };
    let file_q = source::sh_quote(file);
    let project_q = source::sh_quote(project);
    let base = format!("docker compose -f {file_q} -p {project_q}");
    Resolved {
        install: Some(Cmd::shell(format!("{base} up -d"))),
        update: Some(Cmd::shell(format!("{base} up -d --pull always"))),
        uninstall: Some(Cmd::shell(format!("{base} down"))),
        version: Some(VersionProbe::Shell {
            script: format!("{base} config --quiet && printf present\\n"),
        }),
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
    let Source::Apt {
        package,
        repo,
        keyring,
    } = source
    else {
        return Resolved::default();
    };
    let package_q = source::sh_quote(package);
    let mut prelude = String::new();
    if let (Some(repo), Some(keyring)) = (repo, keyring)
        && let Some(url) = &keyring.url
    {
        let url_q = source::sh_quote(url);
        let fp = normalize_fingerprint(&keyring.fingerprint).unwrap_or_default();
        let fp_q = source::sh_quote(&fp);
        let list_name = source::sh_quote(&format!("stackr-{package}.sources"));
        let key_name = source::sh_quote(&format!("stackr-{package}.gpg"));
        let suites = repo.suites.join(" ");
        let components = if repo.components.is_empty() {
            "main".into()
        } else {
            repo.components.join(" ")
        };
        let uri = repo.uris.first().map(String::as_str).unwrap_or_default();
        let uri_q = source::sh_quote(uri);
        let suites_q = source::sh_quote(&suites);
        let components_q = source::sh_quote(&components);
        prelude = format!(
            r#"keyring=/etc/apt/keyrings/{key_name}
sources=/etc/apt/sources.list.d/{list_name}
sudo mkdir -p /etc/apt/keyrings
tmp=$(mktemp)
curl -fsSL {url_q} -o "$tmp"
obs=$(gpg --with-colons --show-keys "$tmp" 2>/dev/null | awk -F: '/^fpr:/ {{print $10; exit}}')
expected={fp_q}
if [ -z "$obs" ] || [ "$obs" != "$expected" ]; then
  echo "apt keyring fingerprint mismatch (expected $expected)" >&2
  rm -f "$tmp"
  exit 1
fi
sudo gpg --dearmor <"$tmp" | sudo tee "$keyring" >/dev/null
rm -f "$tmp"
sudo chmod 0644 "$keyring"
printf 'Types: deb\nURIs: %s\nSuites: %s\nComponents: %s\nSigned-By: %s\n' {uri_q} {suites_q} {components_q} "$keyring" | sudo tee "$sources" >/dev/null
sudo /usr/bin/apt-get update -y
"#
        );
    }
    Resolved {
        install: Some(Cmd::shell(format!(
            "{prelude}sudo /usr/bin/apt-get install -y {package_q}"
        ))),
        update: Some(Cmd::shell(format!(
            "sudo /usr/bin/apt-get install -y --only-upgrade {package_q}"
        ))),
        uninstall: Some(Cmd::shell(format!(
            "sudo /usr/bin/apt-get remove -y {package_q}"
        ))),
        version: Some(VersionProbe::Shell {
            script: format!(
                "/usr/bin/dpkg-query -W -f='${{Version}}\\n' {package_q} 2>/dev/null | head -n1"
            ),
        }),
        ..Resolved::default()
    }
}

fn validate_linux_pm(source: &Source, def: &AppDef, kind: &str) -> Vec<String> {
    let package = match source {
        Source::Dnf { package } | Source::Pacman { package } | Source::Apk { package } => package,
        _ => return Vec::new(),
    };
    let mut errors = Vec::new();
    if package.trim().is_empty() || !crate::registry::valid_linux_pm_package(package) {
        errors.push(format!(
            "source.package '{package}' is not a valid {kind} package name"
        ));
    }
    if !def.sudo {
        errors.push(format!(
            "source type '{kind}' requires sudo: true (system package)"
        ));
    }
    errors
}

fn validate_dnf(source: &Source, def: &AppDef) -> Vec<String> {
    validate_linux_pm(source, def, "dnf")
}
fn validate_pacman(source: &Source, def: &AppDef) -> Vec<String> {
    validate_linux_pm(source, def, "pacman")
}
fn validate_apk(source: &Source, def: &AppDef) -> Vec<String> {
    validate_linux_pm(source, def, "apk")
}

/// Single-package update for system package managers. `package` must already be
/// shell-quoted. Never a full-system upgrade: pacman uses `-S --needed` (no `-y`/`-u`),
/// apk upgrades only the named package, dnf upgrades only the named package.
fn linux_pm_update_cmd(pm: &str, package: &str) -> Option<String> {
    match pm {
        "dnf" => Some(format!("sudo /usr/bin/dnf upgrade -y {package}")),
        "pacman" => Some(format!(
            "sudo /usr/bin/pacman -S --noconfirm --needed {package}"
        )),
        "apk" => Some(format!("sudo /sbin/apk upgrade {package}")),
        _ => None,
    }
}

fn resolve_dnf(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Dnf { package } = source else {
        return Resolved::default();
    };
    let package = source::sh_quote(package);
    Resolved {
        install: Some(Cmd::shell(format!(
            "sudo /usr/bin/dnf install -y {package}"
        ))),
        update: linux_pm_update_cmd("dnf", &package).map(Cmd::shell),
        uninstall: Some(Cmd::shell(format!("sudo /usr/bin/dnf remove -y {package}"))),
        version: Some(VersionProbe::Shell {
            script: format!(
                "/usr/bin/rpm -q --qf '%{{VERSION}}\\n' {package} 2>/dev/null | head -n1"
            ),
        }),
        ..Resolved::default()
    }
}

fn resolve_pacman(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Pacman { package } = source else {
        return Resolved::default();
    };
    let package = source::sh_quote(package);
    Resolved {
        install: Some(Cmd::shell(format!(
            "sudo /usr/bin/pacman -S --noconfirm --needed {package}"
        ))),
        update: linux_pm_update_cmd("pacman", &package).map(Cmd::shell),
        uninstall: Some(Cmd::shell(format!(
            "sudo /usr/bin/pacman -R --noconfirm {package}"
        ))),
        version: Some(VersionProbe::Shell {
            script: format!(
                "/usr/bin/pacman -Q {package} 2>/dev/null | awk '{{print $2}}' | head -n1"
            ),
        }),
        ..Resolved::default()
    }
}

fn resolve_apk(source: &Source, _def: &AppDef) -> Resolved {
    let Source::Apk { package } = source else {
        return Resolved::default();
    };
    let package = source::sh_quote(package);
    Resolved {
        install: Some(Cmd::shell(format!("sudo /sbin/apk add {package}"))),
        update: linux_pm_update_cmd("apk", &package).map(Cmd::shell),
        uninstall: Some(Cmd::shell(format!("sudo /sbin/apk del {package}"))),
        version: Some(VersionProbe::Shell {
            script: format!(
                "/sbin/apk version -q {package} 2>/dev/null | awk -F- '{{print $NF}}' | head -n1"
            ),
        }),
        ..Resolved::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{RegistryClient, Release};
    use crate::probe::ProbeCtx;
    use crate::runner::{Captured, CommandRunner, Env};
    use crate::state::Owner;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    #[derive(Debug)]
    struct FakeCommands;

    impl CommandRunner for FakeCommands {
        fn capture(
            &self,
            program: &Path,
            args: &[&str],
            _cwd: Option<&Path>,
            _env: &Env,
            _timeout: Option<Duration>,
        ) -> std::io::Result<Captured> {
            assert!(program.is_absolute(), "package manager path: {program:?}");
            let output = match (program.to_str().unwrap_or_default(), args) {
                ("/usr/bin/dpkg-query", ["-S", "/usr/bin/jq"]) => (0, "jq: /usr/bin/jq\n"),
                ("/usr/bin/dpkg-query", ["-W", "-f=${Version}\\n", "jq"]) => {
                    (0, "1.7.1-3ubuntu0.24.04.1\n")
                }
                ("/usr/bin/dpkg-query", ["-S", "/usr/bin/ldd"]) => (1, ""),
                ("/usr/bin/dpkg", ["-S", "/usr/bin/ldd"]) => (0, "libc6:amd64: /usr/bin/ldd\n"),
                ("/usr/bin/dpkg-query", ["-W", "-f=${Version}\\n", "libc6"]) => {
                    (0, "2.39-0ubuntu8.6\n")
                }
                ("/usr/bin/apt-cache", ["policy", "jq"]) => {
                    (0, "jq:\n  Installed: 1.7.1-3\n  Candidate: 1.7.1-4\n")
                }
                (
                    _,
                    [
                        "--extra-experimental-features",
                        "nix-command flakes",
                        "profile",
                        "list",
                        "--json",
                    ],
                ) if program.ends_with("nix") => (
                    0,
                    r#"{
  "elements": {
    "jq": {
      "active": true,
      "attrPath": "legacyPackages.x86_64-linux.jq",
      "originalUrl": "flake:nixpkgs",
      "storePaths": ["/nix/store/aaaaaaaa-jq-1.7.1"]
    },
    "ripgrep": {
      "active": true,
      "attrPath": "legacyPackages.x86_64-linux.ripgrep",
      "originalUrl": "flake:nixpkgs",
      "storePaths": ["/nix/store/bbbbbbbb-ripgrep-14.1.1"]
    }
  },
  "version": 3
}"#,
                ),
                other => panic!("unexpected command: {other:?}"),
            };
            Ok(Captured {
                stdout: output.1.into(),
                code: Some(output.0),
                ..Captured::default()
            })
        }
    }

    #[derive(Debug)]
    struct FakeRegistry;

    impl RegistryClient for FakeRegistry {
        fn github_release(&self, _repo: &str, _tag: Option<&str>) -> Result<Release, String> {
            Err("unused".into())
        }

        fn npm_latest(&self, _package: &str) -> Result<String, String> {
            Err("unused".into())
        }

        fn crates_latest(&self, _package: &str) -> Result<String, String> {
            Err("unused".into())
        }

        fn nixhub_latest(&self, package: &str) -> Result<String, String> {
            assert_eq!(package, "jq");
            Ok("1.7.2".into())
        }

        fn download(&self, _url: &str) -> Result<Vec<u8>, String> {
            Err("unused".into())
        }
    }

    fn ctx(path: String) -> ProbeCtx {
        ProbeCtx {
            path,
            shell: "/bin/sh".into(),
            stackr_dir: Path::new("/tmp/stackr").into(),
            command_runner: Arc::new(FakeCommands),
        }
    }

    #[test]
    fn apt_detects_package_and_version_with_dpkg_query() {
        let owner = APT
            .detect_owner(Path::new("/usr/bin/jq"), &ctx("/usr/bin".into()))
            .unwrap();

        assert_eq!(
            owner,
            Owner {
                provider: "apt".into(),
                package: "jq".into(),
                reference: Some("1.7.1-3ubuntu0.24.04.1".into()),
            }
        );
    }

    #[test]
    fn apt_falls_back_to_dpkg_and_strips_architecture() {
        let owner = APT
            .detect_owner(Path::new("/usr/bin/ldd"), &ctx("/usr/bin".into()))
            .unwrap();

        assert_eq!(owner.package, "libc6");
        assert_eq!(owner.reference.as_deref(), Some("2.39-0ubuntu8.6"));
    }

    #[test]
    fn apt_check_reads_candidate_with_absolute_apt_cache() {
        let latest = APT
            .check_latest(
                &Owner {
                    provider: "apt".into(),
                    package: "jq".into(),
                    reference: Some("1.7.1-3".into()),
                },
                &ctx("/usr/bin".into()),
                &FakeRegistry,
            )
            .unwrap();

        assert_eq!(latest.as_deref(), Some("1.7.1-4"));
    }

    #[test]
    fn nix_requires_store_path_to_belong_to_profile() {
        let temp = tempfile::tempdir().unwrap();
        let nix = temp.path().join("nix");
        std::fs::write(&nix, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let ctx = ctx(temp.path().display().to_string());

        let owner = NIX
            .detect_owner(Path::new("/nix/store/aaaaaaaa-jq-1.7.1/bin/jq"), &ctx)
            .unwrap();
        assert_eq!(
            owner,
            Owner {
                provider: "nix".into(),
                package: "jq".into(),
                reference: None,
            }
        );
        assert!(
            NIX.detect_owner(
                Path::new("/nix/store/cccccccc-unprofiled-1.0/bin/tool"),
                &ctx,
            )
            .is_none()
        );
    }

    #[test]
    fn nix_owner_check_uses_detected_package() {
        let latest = NIX
            .check_latest(
                &Owner {
                    provider: "nix".into(),
                    package: "jq".into(),
                    reference: None,
                },
                &ctx("/usr/bin".into()),
                &FakeRegistry,
            )
            .unwrap();

        assert_eq!(latest.as_deref(), Some("1.7.2"));
    }

    #[test]
    fn package_manager_output_is_validated_before_use() {
        assert_eq!(
            parse_dpkg_search("libc6:amd64: /usr/bin/ldd\n", "/usr/bin/ldd").as_deref(),
            Some("libc6")
        );
        assert_eq!(
            parse_dpkg_search("--option: /usr/bin/tool\n", "/usr/bin/tool"),
            None
        );
        assert_eq!(parse_dpkg_search("jq: /other/path\n", "/usr/bin/jq"), None);
        assert_eq!(parse_apt_candidate("Candidate: (none)\n"), None);
        assert_eq!(
            nix_package_from_attr("legacyPackages.x86_64-linux.python313Packages.pip").as_deref(),
            Some("python313Packages.pip")
        );
        assert!(
            APT.validate_owner(&Owner {
                provider: "apt".into(),
                package: "--option".into(),
                reference: None,
            })
            .is_err()
        );
    }

    #[test]
    fn dir_source_probes_path_and_noop_uninstall() {
        let def = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: demo\nenabled: true\ndescription: d\nsource: { type: dir, path: /opt/demo }\nexposes: [demo]\n---\n",
        )
        .unwrap()
        .0;
        let resolved = DIR.resolve_defaults(def.source.as_ref().unwrap(), &def);
        let install = resolved.install.as_ref().unwrap().display();
        assert!(install.contains("test -d"), "{install}");
        assert!(install.contains("/opt/demo"), "{install}");
        assert_eq!(
            resolved.uninstall.as_ref().map(Cmd::display).as_deref(),
            Some("true")
        );
        assert!(
            resolved
                .version
                .as_ref()
                .is_some_and(|v| v.display().contains("/opt/demo"))
        );
        assert!(
            DIR.validate(
                &Source::Dir {
                    path: String::new(),
                    link_bins: Vec::new(),
                },
                &def
            )
            .iter()
            .any(|e| e.contains("path"))
        );
    }

    #[test]
    fn compose_security_lint_hard_fails_forbidden_patterns() {
        let bad = compose_security_lint(
            "services:\n  app:\n    privileged: true\n    volumes:\n      - /var/run/docker.sock:/var/run/docker.sock\n    network_mode: host\n    pid: host\n    ipc: host\n",
        );
        assert!(
            bad.iter().any(|e| e.contains("privileged: true")),
            "{bad:?}"
        );
        assert!(
            bad.iter().any(|e| e.contains("/var/run/docker.sock")),
            "{bad:?}"
        );
        assert!(
            bad.iter().any(|e| e.contains("network_mode: host")),
            "{bad:?}"
        );
        assert!(bad.iter().any(|e| e.contains("pid: host")), "{bad:?}");
        assert!(bad.iter().any(|e| e.contains("ipc: host")), "{bad:?}");
        assert!(compose_security_lint("services:\n  app:\n    image: alpine\n").is_empty());
    }

    #[test]
    fn dir_source_symlinks_link_bins_into_local_bin() {
        let def = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: demo\nenabled: true\ndescription: d\nsource: { type: dir, path: /opt/demo, link_bins: [demo, helper] }\nexposes: [demo]\n---\n",
        )
        .unwrap()
        .0;
        let resolved = DIR.resolve_defaults(def.source.as_ref().unwrap(), &def);
        let install = resolved.install.as_ref().unwrap().display();
        assert!(install.contains("ln -sfn"), "{install}");
        assert!(install.contains("\"$src\"/demo"), "{install}");
        assert!(install.contains(".local/bin"), "{install}");
        let uninstall = resolved.uninstall.as_ref().unwrap().display();
        assert!(uninstall.contains("rm -f"), "{uninstall}");
        assert!(uninstall.contains("demo"), "{uninstall}");
        assert!(!uninstall.contains("rm -rf /opt/demo"), "{uninstall}");
    }

    #[test]
    fn repo_runtime_node_appends_ci_ignore_scripts() {
        let def = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: demo\nenabled: true\ndescription: d\nsource:\n  type: repo\n  url: https://github.com/acme/demo\n  runtime: node\n---\n",
        )
        .unwrap()
        .0;
        let resolved = REPO.resolve_defaults(def.source.as_ref().unwrap(), &def);
        let install = resolved.install.as_ref().unwrap().display();
        assert!(install.contains("git clone"), "{install}");
        assert!(install.contains("npm ci --ignore-scripts"), "{install}");
        assert!(
            REPO.validate(
                &Source::Repo {
                    url: Some("https://example.com/a.git".into()),
                    git_ref: None,
                    path: None,
                    runtime: Some("python".into()),
                },
                &def
            )
            .iter()
            .any(|e| e.contains("unsupported"))
        );
    }

    #[test]
    fn linux_pm_sources_resolve_absolute_pm_paths() {
        let def = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nsudo: true\nsource: { type: dnf, package: jq }\n---\n",
        )
        .unwrap()
        .0;
        let dnf = DNF.resolve_defaults(def.source.as_ref().unwrap(), &def);
        assert!(
            dnf.install
                .as_ref()
                .unwrap()
                .display()
                .contains("/usr/bin/dnf")
        );
        let pac = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nsudo: true\nsource: { type: pacman, package: jq }\n---\n",
        )
        .unwrap()
        .0;
        let p = PACMAN.resolve_defaults(pac.source.as_ref().unwrap(), &pac);
        assert!(
            p.install
                .as_ref()
                .unwrap()
                .display()
                .contains("/usr/bin/pacman")
        );
        let apk = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nsudo: true\nsource: { type: apk, package: jq }\n---\n",
        )
        .unwrap()
        .0;
        let a = APK.resolve_defaults(apk.source.as_ref().unwrap(), &apk);
        assert!(a.install.as_ref().unwrap().display().contains("/sbin/apk"));
        assert!(DNF
            .validate(
                &Source::Dnf {
                    package: "jq".into()
                },
                &crate::app::parse_app_text(
                    "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nsource: { type: dnf, package: jq }\n---\n",
                )
                .unwrap()
                .0
            )
            .iter()
            .any(|e| e.contains("sudo")));
    }

    #[test]
    fn pacman_update_never_full_system_upgrade() {
        let pac = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: jq\nenabled: true\ndescription: d\nsudo: true\nsource: { type: pacman, package: jq }\n---\n",
        )
        .unwrap()
        .0;
        let p = PACMAN.resolve_defaults(pac.source.as_ref().unwrap(), &pac);
        for cmd in [p.install.as_ref().unwrap(), p.update.as_ref().unwrap()] {
            let text = cmd.display();
            assert!(!text.contains("-Syu"), "{text}");
            assert!(!text.contains("-Sy "), "{text}");
            assert!(!text.contains("-Su"), "{text}");
            assert!(text.contains("pacman -S --noconfirm --needed"), "{text}");
            assert!(text.contains("jq"), "{text}");
        }
        let owner = Owner {
            provider: "pacman".into(),
            package: "jq".into(),
            reference: None,
        };
        let cmd = PACMAN
            .plan_owner_update(&owner, &["pacman".into()])
            .unwrap()
            .unwrap();
        assert!(!cmd.display().contains("-Syu"), "{}", cmd.display());
    }

    #[test]
    fn linux_pm_owner_update_requires_allow_sudo_and_is_single_package() {
        for (provider, needle) in [
            (&DNF, "/usr/bin/dnf upgrade -y jq"),
            (&PACMAN, "/usr/bin/pacman -S --noconfirm --needed jq"),
            (&APK, "/sbin/apk upgrade jq"),
        ] {
            let owner = Owner {
                provider: provider.id.into(),
                package: "jq".into(),
                reference: None,
            };
            let err = provider.plan_owner_update(&owner, &[]).unwrap_err();
            assert!(err.contains("allow_sudo"), "{err}");
            assert!(provider.plan_owner_update(&owner, &["apt".into()]).is_err());
            let cmd = provider
                .plan_owner_update(&owner, &[provider.id.into()])
                .unwrap()
                .unwrap();
            assert!(cmd.display().contains(needle), "{}", cmd.display());
            assert!(provider.owner_update_needs_sudo());
            let bad = Owner {
                package: "--all".into(),
                ..owner
            };
            assert!(
                provider
                    .plan_owner_update(&bad, &[provider.id.into()])
                    .is_err()
            );
        }
    }

    #[test]
    fn apt_repo_requires_https_fingerprint_keyring() {
        let base = crate::app::parse_app_text(
            "---\nschema: 1\nlabel: x\nenabled: true\ndescription: d\nsudo: true\nsource: { type: apt, package: x }\n---\n",
        )
        .unwrap()
        .0;
        let bad_http = Source::Apt {
            package: "x".into(),
            repo: Some(crate::app::AptRepo {
                uris: vec!["http://packages.example.com/apt".into()],
                suites: vec!["stable".into()],
                components: vec!["main".into()],
            }),
            keyring: Some(crate::app::AptKeyring {
                fingerprint: "A".repeat(40),
                url: Some("https://packages.example.com/key.gpg".into()),
            }),
        };
        let errs = APT.validate(&bad_http, &base);
        assert!(errs.iter().any(|e| e.contains("https")), "{errs:?}");

        let missing_fp = Source::Apt {
            package: "x".into(),
            repo: Some(crate::app::AptRepo {
                uris: vec!["https://packages.example.com/apt".into()],
                suites: vec!["stable".into()],
                components: vec!["main".into()],
            }),
            keyring: None,
        };
        let errs = APT.validate(&missing_fp, &base);
        assert!(errs.iter().any(|e| e.contains("fingerprint")), "{errs:?}");

        let trusted = Source::Apt {
            package: "x".into(),
            repo: Some(crate::app::AptRepo {
                uris: vec!["https://packages.example.com/apt trusted=yes".into()],
                suites: vec!["stable".into()],
                components: vec![],
            }),
            keyring: Some(crate::app::AptKeyring {
                fingerprint: "A".repeat(40),
                url: Some("https://packages.example.com/key.gpg".into()),
            }),
        };
        let errs = APT.validate(&trusted, &base);
        assert!(errs.iter().any(|e| e.contains("trusted=yes")), "{errs:?}");
    }

    #[test]
    fn apt_fingerprint_mismatch_refuses() {
        assert!(apt_fingerprint_matches(
            "AAAA BBBB CCCC DDDD EEEE FFFF 0000 1111 2222 3333",
            "aaaabbbbccccddddeeeeffff0000111122223333"
        ));
        assert!(!apt_fingerprint_matches(
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB"
        ));
    }
}
