//! Self-update for the reserved id `stackr` (§9.1).

use crate::check::{RegistryClient, STACKR_REPO};
use crate::error::{Error, IoContext, Result};
use crate::github;
use crate::platform::Platform;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

/// npm package that installs the `stackr` binary (`stackr` itself is taken on npm).
/// Must match the name in `src/npm/package.json` (a test checks it).
pub const NPM_PACKAGE: &str = "@jasenmichael/stackr";
/// crates.io crate of the `stackr` binary (`stackr` on crates.io is a different crate).
pub const CLI_CRATE: &str = "stackr-cli";
/// crates.io crate of the `stackr-gui` binary.
pub const GUI_CRATE: &str = "stackr-gui";
/// Shown in a dry-run plan in place of the version, which is only known after verifying.
pub const VERSION_PLACEHOLDER: &str = "<latest signed release version>";

/// `cargo install <krate>` of exactly the version of release `tag` (`v1.2.3` or `1.2.3`).
/// The tag comes from a verified release and still goes to `sh -c`, so it is validated.
pub fn cargo_command(krate: &str, tag: &str) -> Result<String> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if semver::Version::parse(version).is_err() {
        return Err(Error::Other(format!(
            "refusing to install: release tag '{tag}' is not a plain version tag"
        )));
    }
    Ok(format!(
        "cargo install {krate} --locked --force --version {version}"
    ))
}
/// Prefix for published CLI GitHub assets (`stackr-<arch>-linux|darwin.tar.gz`).
/// Prefer [`crate::platform::Platform::cli_archive_name`]. Linux builds are still musl;
/// the Cargo package is `stackr-cli`. `install.sh` / npm use the same short names —
/// see `scripts/rename-cli-archives.sh` and `scripts/check-cli-archive-contract.sh`.
pub const ARCHIVE_PREFIX: &str = "stackr";
/// Release asset listing the sha256 of every archive (`<hex>  <name>` lines).
pub const CHECKSUMS_ASSET: &str = "SHA256SUMS";
/// Minisign signature over [`CHECKSUMS_ASSET`].
pub const SIGNATURE_ASSET: &str = "SHA256SUMS.minisig";

/// The minisign public key that signs stackr releases, embedded at build time from
/// `src/stackr-core/minisign.pub` (the one place the key lives; the release
/// workflow also stamps it into the published `install.sh`).
///
/// Key rotation: generate a new keypair, replace `minisign.pub` and the
/// `STACKR_SIGNING_KEY`/`STACKR_SIGNING_PASSWORD` secrets together, and release. Binaries
/// built with the old key can't verify releases signed by the new one, so their users
/// update once by re-running `install.sh` (or npm/cargo). To make a rotation seamless,
/// sign one transition release with the OLD key whose binary embeds the NEW key.
/// See docs/release.md.
pub const RELEASE_PUBLIC_KEY: &str = include_str!("../minisign.pub");

/// Marker in the placeholder key file; self-update refuses while it is there.
const PLACEHOLDER_MARKER: &str = "PLACEHOLDER";

/// How the running binary was installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstallMethod {
    Npm,
    Cargo,
    Release,
}

/// Detect the install method from the canonicalized executable path.
pub fn detect(exe: &Path, cargo_home: Option<&Path>, home: Option<&Path>) -> InstallMethod {
    if exe
        .components()
        .any(|c| c == Component::Normal("node_modules".as_ref()))
    {
        return InstallMethod::Npm;
    }
    let cargo_bins: Vec<PathBuf> = cargo_home
        .map(|c| c.join("bin"))
        .into_iter()
        .chain(home.map(|h| h.join(".cargo").join("bin")))
        .collect();
    if cargo_bins.iter().any(|b| exe.starts_with(b)) {
        return InstallMethod::Cargo;
    }
    InstallMethod::Release
}

/// What `stackr update stackr` will do.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SelfUpdatePlan {
    pub method: InstallMethod,
    pub exe: PathBuf,
    /// Shell command for npm/cargo installs; None for release binaries (built-in replace).
    pub command: Option<String>,
}

/// Plan for the running executable.
pub fn plan() -> Result<SelfUpdatePlan> {
    let exe = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|e| Error::Other(format!("cannot locate the running stackr binary: {e}")))?;
    let cargo_home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let method = detect(
        &exe,
        cargo_home.as_deref(),
        crate::dirs::home_dir().as_deref(),
    );
    let command = match method {
        InstallMethod::Npm => Some(format!("npm i -g {NPM_PACKAGE}@latest")),
        InstallMethod::Cargo => Some(format!(
            "cargo install {CLI_CRATE} --locked --force --version {VERSION_PLACEHOLDER}"
        )),
        InstallMethod::Release => None,
    };
    Ok(SelfUpdatePlan {
        method,
        exe,
        command,
    })
}

/// Download the latest release for `platform`, verify the minisign signature over its
/// `SHA256SUMS` with [`RELEASE_PUBLIC_KEY`], check the archive against that verified
/// file, and atomically replace `target` with the new `stackr`. Returns the release tag.
pub fn update_release_binary(
    client: &dyn RegistryClient,
    platform: Platform,
    target: &Path,
    work_dir: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<String> {
    update_release_binary_with_key(
        RELEASE_PUBLIC_KEY,
        env!("CARGO_PKG_VERSION"),
        client,
        platform,
        target,
        work_dir,
        out,
    )
}

/// [`update_release_binary`] with an explicit public key (minisign.pub text) and the
/// running version (a signed release older than it is refused).
pub fn update_release_binary_with_key(
    public_key: &str,
    current_version: &str,
    client: &dyn RegistryClient,
    platform: Platform,
    target: &Path,
    work_dir: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<String> {
    let key = release_key(public_key)?;
    let release = client
        .github_release(STACKR_REPO, None)
        .map_err(Error::Network)?;
    let glob = platform.cli_archive_name()?;
    let asset = github::select_asset(&release, &glob)?;
    let expected = verified_checksum(&key, current_version, client, &release, &asset.name)?;
    out(&format!(
        "signature ok: {CHECKSUMS_ASSET} of {} signed by the stackr release key",
        release.tag_name
    ));
    out(&format!(
        "downloading {} ({})",
        asset.name, release.tag_name
    ));
    let work = crate::fsutil::unique_temp_dir(work_dir, "self-update")?;
    let res = replace_from_release(asset, expected, client, &work, target, out);
    let _ = std::fs::remove_dir_all(&work);
    res?;
    out(&format!("replaced {}", target.display()));
    Ok(release.tag_name)
}

/// Linux GUI release archive: `stackr-gui-<arch>-unknown-linux-gnu.tar.gz`.
/// The CLI archives are musl. The window links the desktop libraries, so it ships
/// as a glibc build beside them.
pub fn gui_archive_name(arch: &str) -> Result<String> {
    package_archive_name("stackr-gui", arch, PackageTarget::LinuxGnu)
}

/// Package bins shipped beside the GUI in the same release (no Cargo for users).
pub const PACKAGE_BINS: &[&str] = &[
    "stackr-gui",
    "stackr-mcp",
    "stackr-mcp-server",
    "stackr-services",
    "stackr-webui",
];

/// Target triple family for a package archive name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageTarget {
    /// `-<arch>-unknown-linux-gnu` (GUI, packages on Linux).
    LinuxGnu,
    /// `-<arch>-apple-darwin`.
    AppleDarwin,
}

/// Archive name: `<bin>-<arch>-unknown-linux-gnu.tar.gz` or apple-darwin.
pub fn package_archive_name(bin: &str, arch: &str, target: PackageTarget) -> Result<String> {
    let arch = match arch {
        "x86_64" | "aarch64" => arch,
        other => return Err(Error::Other(format!("{bin} has no build for arch {other}"))),
    };
    let triple = match target {
        PackageTarget::LinuxGnu => format!("{arch}-unknown-linux-gnu"),
        PackageTarget::AppleDarwin => format!("{arch}-apple-darwin"),
    };
    Ok(format!("{bin}-{triple}.tar.gz"))
}

/// Host OS → package archive target.
pub fn package_target_for_host() -> Result<PackageTarget> {
    match std::env::consts::OS {
        "linux" => Ok(PackageTarget::LinuxGnu),
        "macos" => Ok(PackageTarget::AppleDarwin),
        other => Err(Error::Other(format!(
            "packages have no release build for {other}"
        ))),
    }
}

/// Download the `stackr-gui` archive for `version` (`0.0.1` or `v0.0.1`), verify it
/// with the embedded release key, and write `dest_dir/stackr-gui`.
pub fn install_gui_release(
    client: &dyn RegistryClient,
    dest_dir: &Path,
    version: &str,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    if std::env::consts::OS != "linux" {
        return Err(Error::Other(
            "stackr-gui is a Linux window. This machine is not Linux.".into(),
        ));
    }
    install_package_release(client, "stackr-gui", dest_dir, version, out)
}

/// Download `<bin>-<triple>.tar.gz` for `version`, verify the release signature, install
/// `dest_dir/<bin>`. Used for gui, mcp, mcp-server, services, and webui.
pub fn install_package_release(
    client: &dyn RegistryClient,
    bin: &str,
    dest_dir: &Path,
    version: &str,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    install_package_release_for_arch(
        RELEASE_PUBLIC_KEY,
        bin,
        version,
        client,
        std::env::consts::ARCH,
        package_target_for_host()?,
        dest_dir,
        out,
    )
}

/// [`install_package_release`] with an explicit key, arch, and target (tests).
#[allow(clippy::too_many_arguments)]
pub fn install_package_release_for_arch(
    public_key: &str,
    bin: &str,
    version: &str,
    client: &dyn RegistryClient,
    arch: &str,
    target: PackageTarget,
    dest_dir: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    if bin == "stackr-gui" && !matches!(target, PackageTarget::LinuxGnu) {
        return Err(Error::Other(
            "stackr-gui is a Linux window. This machine is not Linux.".into(),
        ));
    }
    let archive_name = package_archive_name(bin, arch, target)?;
    let tag = if version.starts_with('v') {
        version.to_string()
    } else {
        format!("v{version}")
    };
    let key = release_key(public_key)?;
    let release = client
        .github_release(STACKR_REPO, Some(&tag))
        .map_err(Error::Network)?;
    if release.tag_name != tag {
        return Err(Error::Other(format!(
            "release {} is not {tag}",
            release.tag_name
        )));
    }
    let asset = github::select_asset(&release, &archive_name)?;
    let expected = verified_checksum(&key, version, client, &release, &asset.name)?;
    out(&format!(
        "signature ok: {CHECKSUMS_ASSET} of {tag} signed by the stackr release key"
    ));
    out(&format!("downloading {} ({tag})", asset.name));
    let work = crate::fsutil::unique_temp_dir(dest_dir, &format!("{bin}-install"))?;
    let unpacked = work.join("x");
    let got = (|| {
        let archive = github::download_expected(client, asset, &work, Some(expected), out)?;
        github::extract_file(&asset.name, &archive, &unpacked)?;
        find_named(&unpacked, bin)
            .ok_or_else(|| Error::Other(format!("no '{bin}' binary inside {}", asset.name)))
    })();
    let new_bin = match got {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&work);
            return Err(e);
        }
    };
    std::fs::create_dir_all(dest_dir).at(dest_dir)?;
    let target_path = dest_dir.join(bin);
    let (mut f, tmp) = crate::fsutil::unique_temp_file(dest_dir, &format!("{bin}-new"))?;
    let copied = std::fs::File::open(&new_bin)
        .and_then(|mut s| std::io::copy(&mut s, &mut f))
        .and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_dir_all(&work);
        return Err(Error::io(&tmp, e));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).at(&tmp)?;
    }
    let saved = crate::fsutil::persist(&tmp, &target_path);
    if let Err(e) = saved {
        let _ = std::fs::remove_dir_all(&work);
        return Err(e);
    }
    // Webui release may ship `stackr-webui.d` (Nitro output) beside the launcher.
    if bin == "stackr-webui"
        && let Some(parent) = new_bin.parent()
    {
        let data = parent.join("stackr-webui.d");
        if data.is_dir() {
            let dest_data = dest_dir.join("stackr-webui.d");
            let _ = std::fs::remove_dir_all(&dest_data);
            if let Err(e) = copy_dir_recursive(&data, &dest_data) {
                let _ = std::fs::remove_dir_all(&work);
                return Err(e);
            }
            out(&format!("installed {}", dest_data.display()));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    out(&format!("installed {}", target_path.display()));
    Ok(target_path)
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).at(dest)?;
    for entry in std::fs::read_dir(src).at(src)? {
        let entry = entry.at(src)?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let ft = entry.file_type().at(&from)?;
        if ft.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if ft.is_file() {
            std::fs::copy(&from, &to).at(&from)?;
        }
    }
    Ok(())
}

/// [`install_gui_release`] with an explicit key and CPU arch (tests).
pub fn install_gui_release_for_arch(
    public_key: &str,
    version: &str,
    client: &dyn RegistryClient,
    arch: &str,
    dest_dir: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    install_package_release_for_arch(
        public_key,
        "stackr-gui",
        version,
        client,
        arch,
        PackageTarget::LinuxGnu,
        dest_dir,
        out,
    )
}

/// Parse the embedded public key; refuse while the placeholder is in place.
fn release_key(text: &str) -> Result<minisign_verify::PublicKey> {
    if text.contains(PLACEHOLDER_MARKER) {
        return Err(Error::Other(
            "self-update is disabled: this stackr build has no release signing key \
             (src/stackr-core/minisign.pub is still the placeholder), so it can't verify \
             a new release. Reinstall with install.sh, npm or cargo instead."
                .into(),
        ));
    }
    let key_lines: String = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let res = if key_lines.starts_with("untrusted comment:") {
        minisign_verify::PublicKey::decode(&key_lines)
    } else {
        minisign_verify::PublicKey::from_base64(&key_lines)
    };
    res.map_err(|e| Error::Other(format!("the embedded release public key is invalid: {e}")))
}

/// Trusted comment the release workflow signs `SHA256SUMS` with.
pub fn trusted_comment(tag: &str) -> String {
    format!("stackr-release {tag}")
}

/// Download `SHA256SUMS` and its `.minisig`, verify the signature with `key`, check
/// that it was signed for this release (and isn't older than `current_version`), and
/// return the sha256 it lists for `archive`. Any missing piece is an error.
fn verified_checksum(
    key: &minisign_verify::PublicKey,
    current_version: &str,
    client: &dyn RegistryClient,
    release: &crate::check::Release,
    archive: &str,
) -> Result<github::Checksum> {
    let sums = verified_sums(key, current_version, client, release)?;
    checksum_in(&sums, &release.tag_name, archive)
}

/// Fetch the latest release and verify its signed SHA256SUMS with the embedded key.
/// Returns the tag, for installers (cargo) that build that tag instead of a download.
pub fn verified_latest_tag(client: &dyn RegistryClient) -> Result<String> {
    verified_latest_tag_with_key(RELEASE_PUBLIC_KEY, env!("CARGO_PKG_VERSION"), client)
}

/// [`verified_latest_tag`] with an explicit key and running version.
pub fn verified_latest_tag_with_key(
    public_key: &str,
    current_version: &str,
    client: &dyn RegistryClient,
) -> Result<String> {
    let key = release_key(public_key)?;
    let release = client
        .github_release(STACKR_REPO, None)
        .map_err(Error::Network)?;
    verified_sums(&key, current_version, client, &release)?;
    Ok(release.tag_name)
}

/// Verify `sig` (a `.minisig`) over `sums` with `key`, exactly as self-update does:
/// prehashed signatures only (no legacy), and the trusted comment must be
/// `stackr-release <tag>`. The release workflow runs this too (example
/// `verify_release`), so a signature clients would reject can't ship.
pub fn check_signature(
    key: &minisign_verify::PublicKey,
    sums: &[u8],
    sig: &[u8],
    tag: &str,
) -> std::result::Result<(), String> {
    let sig_text =
        std::str::from_utf8(sig).map_err(|_| format!("{SIGNATURE_ASSET} is not text"))?;
    let sig = minisign_verify::Signature::decode(sig_text)
        .map_err(|e| format!("{SIGNATURE_ASSET} is malformed ({e})"))?;
    key.verify(sums, &sig, false).map_err(|e| match e {
        minisign_verify::Error::UnexpectedKeyId => {
            "it was signed by a different key than the one built into this stackr".to_string()
        }
        minisign_verify::Error::UnexpectedAlgorithm => {
            "it is a legacy (non-prehashed) signature; sign with minisign -S (prehashed)"
                .to_string()
        }
        other => other.to_string(),
    })?;
    // The trusted comment is covered by the signature: it binds SHA256SUMS to this tag.
    let want = trusted_comment(tag);
    if sig.trusted_comment() != want {
        return Err(format!(
            "it was signed for '{}', not '{want}'",
            sig.trusted_comment()
        ));
    }
    Ok(())
}

/// Parse a minisign.pub (or bare base64 key); refuses the placeholder.
pub fn parse_public_key(text: &str) -> Result<minisign_verify::PublicKey> {
    release_key(text)
}

/// Download and verify `SHA256SUMS` of `release`; returns its bytes.
fn verified_sums(
    key: &minisign_verify::PublicKey,
    current_version: &str,
    client: &dyn RegistryClient,
    release: &crate::check::Release,
) -> Result<Vec<u8>> {
    let tag = &release.tag_name;
    let find = |name: &str| {
        release
            .assets
            .iter()
            .find(|a| a.name == name)
            .ok_or_else(|| {
                Error::Other(format!(
                    "refusing to update: release {tag} has no {name}, so it can't be verified \
                 against the stackr release key"
                ))
            })
    };
    let sums_asset = find(CHECKSUMS_ASSET)?;
    let sig_asset = find(SIGNATURE_ASSET)?;
    let sums = client
        .download(&sums_asset.browser_download_url)
        .map_err(Error::Network)?;
    let sig_bytes = client
        .download(&sig_asset.browser_download_url)
        .map_err(Error::Network)?;
    check_signature(key, &sums, &sig_bytes, tag).map_err(|why| {
        Error::Other(format!(
            "refusing to update: bad signature on {CHECKSUMS_ASSET} of release {tag}: {why}"
        ))
    })?;
    // Anti-downgrade: both versions must parse, or we can't tell, so refuse.
    let signed_v = semver::Version::parse(tag.trim_start_matches('v')).map_err(|_| {
        Error::Other(format!(
            "refusing to update: signed release tag '{tag}' is not a semver version"
        ))
    })?;
    let current_v = semver::Version::parse(current_version.trim_start_matches('v')).map_err(|_| {
        Error::Other(format!(
            "refusing to update: the running version '{current_version}' is not a semver version"
        ))
    })?;
    if signed_v < current_v {
        return Err(Error::Other(format!(
            "refusing to update: release {tag} is older than the running stackr {current_version}"
        )));
    }
    Ok(sums)
}

/// The sha256 that the (verified) `sums` list for `archive`.
fn checksum_in(sums: &[u8], tag: &str, archive: &str) -> Result<github::Checksum> {
    let text = std::str::from_utf8(sums)
        .map_err(|_| Error::Other(format!("{CHECKSUMS_ASSET} of release {tag} is not text")))?;
    let mut found: Option<String> = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name.trim_start_matches('*') != archive {
            continue;
        }
        let hash = hash.to_ascii_lowercase();
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::Other(format!(
                "{CHECKSUMS_ASSET} of release {tag} has a malformed sha256 for {archive}"
            )));
        }
        if found.as_ref().is_some_and(|f| *f != hash) {
            return Err(Error::Other(format!(
                "{CHECKSUMS_ASSET} of release {tag} lists {archive} twice with different hashes"
            )));
        }
        found = Some(hash);
    }
    let hex = found.ok_or_else(|| {
        Error::Other(format!(
            "refusing to update: the signed {CHECKSUMS_ASSET} of release {tag} doesn't list {archive}"
        ))
    })?;
    Ok(github::Checksum {
        algo: github::Algo::Sha256,
        hex,
    })
}

fn replace_from_release(
    asset: &crate::check::Asset,
    expected: github::Checksum,
    client: &dyn RegistryClient,
    work: &Path,
    target: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<()> {
    // The expected sha256 comes from the signature-verified SHA256SUMS.
    let archive = github::download_expected(client, asset, work, Some(expected), out)?;
    let unpacked = work.join("x");
    github::extract_file(&asset.name, &archive, &unpacked)?;
    let new_bin = find_named(&unpacked, "stackr")
        .ok_or_else(|| Error::Other(format!("no 'stackr' binary inside {}", asset.name)))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new_bin, std::fs::Permissions::from_mode(0o755)).at(&new_bin)?;
    }
    let running = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok());
    if running.as_deref() == Some(target) {
        self_replace::self_replace(&new_bin)
            .map_err(|e| Error::Other(format!("replacing the running binary: {e}")))
    } else {
        let dir = target.parent().unwrap_or(Path::new("."));
        let (mut f, tmp) = crate::fsutil::unique_temp_file(dir, "stackr-new")?;
        let copied = std::fs::File::open(&new_bin)
            .and_then(|mut s| std::io::copy(&mut s, &mut f))
            .and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::io(&tmp, e));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).at(&tmp)?;
        }
        crate::fsutil::persist(&tmp, target)
    }
}

/// Find a regular file called `name` under `root`. Doesn't follow symlinks
/// (dirs or files) and skips unreadable dirs instead of giving up.
fn find_named(root: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() && e.file_name() == name {
                return Some(e.path());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Asset, Release};
    use crate::github::tests::{FakeRegistry, tar_gz};

    #[cfg(unix)]
    #[test]
    fn find_named_skips_symlinks_and_non_files() {
        let t = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("stackr"), "evil").unwrap();
        std::os::unix::fs::symlink(outside.path(), t.path().join("linkdir")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("stackr"), t.path().join("stackr")).unwrap();
        std::fs::create_dir_all(t.path().join("a/stackr")).unwrap(); // a dir named stackr
        assert_eq!(find_named(t.path(), "stackr"), None);
        std::fs::create_dir_all(t.path().join("b")).unwrap();
        std::fs::write(t.path().join("b/stackr"), "real").unwrap();
        assert_eq!(
            find_named(t.path(), "stackr"),
            Some(t.path().join("b/stackr"))
        );
    }

    #[test]
    fn package_archive_names_match_release_layout() {
        assert_eq!(
            gui_archive_name("x86_64").unwrap(),
            "stackr-gui-x86_64-unknown-linux-gnu.tar.gz"
        );
        assert!(gui_archive_name("ppc64").is_err());
        assert_eq!(
            package_archive_name("stackr-mcp", "aarch64", PackageTarget::LinuxGnu).unwrap(),
            "stackr-mcp-aarch64-unknown-linux-gnu.tar.gz"
        );
        assert_eq!(
            package_archive_name("stackr-webui", "x86_64", PackageTarget::AppleDarwin).unwrap(),
            "stackr-webui-x86_64-apple-darwin.tar.gz"
        );
        assert!(PACKAGE_BINS.contains(&"stackr-services"));
    }

    #[test]
    fn detects_install_method() {
        let home = Path::new("/home/u");
        assert_eq!(
            detect(
                Path::new(
                    "/home/u/.nvm/versions/node/v22/lib/node_modules/@jasenmichael/stackr/bin/stackr"
                ),
                None,
                Some(home)
            ),
            InstallMethod::Npm
        );
        assert_eq!(
            detect(Path::new("/home/u/.cargo/bin/stackr"), None, Some(home)),
            InstallMethod::Cargo
        );
        assert_eq!(
            detect(
                Path::new("/opt/cargo/bin/stackr"),
                Some(Path::new("/opt/cargo")),
                Some(home)
            ),
            InstallMethod::Cargo
        );
        assert_eq!(
            detect(Path::new("/home/u/.local/bin/stackr"), None, Some(home)),
            InstallMethod::Release
        );
    }

    const P: Platform = Platform {
        os: "linux",
        arch: "x86_64",
    };

    fn archive_name() -> String {
        P.cli_archive_name().unwrap()
    }

    #[test]
    fn cli_self_update_requests_short_archive_name() {
        assert_eq!(archive_name(), "stackr-x86_64-linux.tar.gz");
        assert!(
            !archive_name().contains("musl")
                && !archive_name().contains("unknown")
                && !archive_name().contains("stackr-cli")
        );
    }

    /// A throwaway keypair, generated per test. Returns (minisign.pub text, secret key).
    fn keypair() -> (String, minisign::SecretKey) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        (kp.pk.to_box().unwrap().into_string(), kp.sk)
    }

    fn sign(sk: &minisign::SecretKey, data: &[u8], comment: &str) -> Vec<u8> {
        minisign::sign(None, sk, std::io::Cursor::new(data), Some(comment), None)
            .unwrap()
            .into_string()
            .into_bytes()
    }

    /// A fixture release: the archive, plus optional SHA256SUMS and .minisig.
    fn fake(archive: Vec<u8>, sums: Option<String>, sig: Option<Vec<u8>>) -> FakeRegistry {
        let name = archive_name();
        let mut assets = vec![Asset {
            name: name.clone(),
            browser_download_url: "mem://a".into(),
        }];
        let mut reg = FakeRegistry::default();
        if let Some(s) = sums {
            assets.push(Asset {
                name: CHECKSUMS_ASSET.into(),
                browser_download_url: "mem://sums".into(),
            });
            reg.files.insert("mem://sums".into(), s.into_bytes());
        }
        if let Some(s) = sig {
            assets.push(Asset {
                name: SIGNATURE_ASSET.into(),
                browser_download_url: "mem://sig".into(),
            });
            reg.files.insert("mem://sig".into(), s);
        }
        reg.releases.insert(
            format!("{STACKR_REPO}@latest"),
            Release {
                tag_name: "v9.9.9".into(),
                assets,
            },
        );
        reg.files.insert("mem://a".into(), archive);
        reg
    }

    fn sums_for(archive: &[u8]) -> String {
        format!(
            "{}  install.sh\n{}  {}\n",
            "a".repeat(64),
            github::sha256_hex(archive),
            archive_name()
        )
    }

    fn run(pk: &str, reg: &FakeRegistry, dir: &Path) -> Result<String> {
        update_release_binary_with_key(pk, "0.1.0", reg, P, &dir.join("stackr"), dir, &mut |_| {})
    }

    fn setup() -> (tempfile::TempDir, Vec<u8>) {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("stackr"), b"old").unwrap();
        let archive = tar_gz(&[("stackr-x86_64-linux/stackr", b"new-binary")]);
        (t, archive)
    }

    #[test]
    fn gui_release_installs_the_verified_binary() {
        let (pk, sk) = keypair();
        let archive = tar_gz(&[("stackr-gui", b"gui-bin")]);
        let name = gui_archive_name("x86_64").unwrap();
        let sums = format!("{}  {name}\n", github::sha256_hex(&archive));
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v0.0.1"));
        let mut reg = FakeRegistry::default();
        reg.files.insert("mem://a".into(), archive);
        reg.files.insert("mem://sums".into(), sums.into_bytes());
        reg.files.insert("mem://sig".into(), sig);
        reg.releases.insert(
            format!("{STACKR_REPO}@v0.0.1"),
            Release {
                tag_name: "v0.0.1".into(),
                assets: vec![
                    Asset {
                        name: name.clone(),
                        browser_download_url: "mem://a".into(),
                    },
                    Asset {
                        name: CHECKSUMS_ASSET.into(),
                        browser_download_url: "mem://sums".into(),
                    },
                    Asset {
                        name: SIGNATURE_ASSET.into(),
                        browser_download_url: "mem://sig".into(),
                    },
                ],
            },
        );
        let t = tempfile::tempdir().unwrap();
        let bin = install_gui_release_for_arch(&pk, "0.0.1", &reg, "x86_64", t.path(), &mut |_| {})
            .unwrap();
        assert_eq!(std::fs::read(&bin).unwrap(), b"gui-bin");
        assert_eq!(bin, t.path().join("stackr-gui"));
    }

    fn assert_untouched(t: &tempfile::TempDir) {
        assert_eq!(std::fs::read(t.path().join("stackr")).unwrap(), b"old");
    }

    #[test]
    fn good_signature_updates() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let reg = fake(archive, Some(sums), Some(sig));
        let mut lines = Vec::new();
        let tag = update_release_binary_with_key(
            &pk,
            "0.1.0",
            &reg,
            P,
            &t.path().join("stackr"),
            t.path(),
            &mut |l| lines.push(l.to_string()),
        )
        .unwrap();
        assert_eq!(tag, "v9.9.9");
        assert_eq!(
            std::fs::read(t.path().join("stackr")).unwrap(),
            b"new-binary"
        );
        assert!(lines.iter().any(|l| l.starts_with("signature ok")));
    }

    #[test]
    fn bare_base64_key_is_accepted() {
        let (t, archive) = setup();
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let sums = sums_for(&archive);
        let sig = sign(&kp.sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let reg = fake(archive, Some(sums), Some(sig));
        run(&kp.pk.to_base64(), &reg, t.path()).unwrap();
    }

    #[test]
    fn bad_signature_is_refused() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        // Signed something else: the signature doesn't cover these SHA256SUMS.
        let sig = sign(&sk, b"other content", &trusted_comment("v9.9.9"));
        let e = run(
            &pk,
            &fake(archive.clone(), Some(sums.clone()), Some(sig)),
            t.path(),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("bad signature"), "{e}");
        // Garbage signature file.
        let e = run(
            &pk,
            &fake(archive, Some(sums), Some(b"junk".to_vec())),
            t.path(),
        )
        .unwrap_err()
        .to_string();
        assert!(
            e.contains("bad signature") && e.contains("malformed"),
            "{e}"
        );
        assert_untouched(&t);
    }

    #[test]
    fn tampered_checksums_file_is_refused() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        // Attacker swaps in their own archive and rewrites SHA256SUMS to match it.
        let evil = tar_gz(&[("stackr", b"evil")]);
        let e = run(
            &pk,
            &fake(evil.clone(), Some(sums_for(&evil)), Some(sig)),
            t.path(),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("bad signature"), "{e}");
        assert_untouched(&t);
    }

    #[test]
    fn missing_signature_or_checksums_is_refused() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        let e = run(
            &pk,
            &fake(archive.clone(), Some(sums.clone()), None),
            t.path(),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("has no SHA256SUMS.minisig"), "{e}");
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let e = run(&pk, &fake(archive, None, Some(sig)), t.path())
            .unwrap_err()
            .to_string();
        assert!(e.contains("has no SHA256SUMS,"), "{e}");
        assert_untouched(&t);
    }

    #[test]
    fn checksum_mismatch_is_refused() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        // A correctly signed SHA256SUMS that doesn't match the archive served.
        let sums = format!("{}  {}\n", "0".repeat(64), archive_name());
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let e = run(&pk, &fake(archive.clone(), Some(sums), Some(sig)), t.path())
            .unwrap_err()
            .to_string();
        assert!(e.contains("checksum mismatch"), "{e}");
        // Signed, but the archive isn't listed at all.
        let sums = format!("{}  install.sh\n", "0".repeat(64));
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let e = run(&pk, &fake(archive, Some(sums), Some(sig)), t.path())
            .unwrap_err()
            .to_string();
        assert!(e.contains("doesn't list"), "{e}");
        assert_untouched(&t);
    }

    #[test]
    fn wrong_key_is_refused() {
        let (t, archive) = setup();
        let (pk, _) = keypair();
        let (_, other_sk) = keypair();
        let sums = sums_for(&archive);
        let sig = sign(&other_sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let e = run(&pk, &fake(archive, Some(sums), Some(sig)), t.path())
            .unwrap_err()
            .to_string();
        assert!(e.contains("different key"), "{e}");
        assert_untouched(&t);
    }

    #[test]
    fn signature_for_another_tag_or_older_release_is_refused() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        // Validly signed, but for a different release: replaying old signed files.
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v0.0.1"));
        let e = run(
            &pk,
            &fake(archive.clone(), Some(sums.clone()), Some(sig)),
            t.path(),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("signed for 'stackr-release v0.0.1'"), "{e}");
        // Signed for this tag, but older than the running binary: a downgrade.
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let e = update_release_binary_with_key(
            &pk,
            "10.0.0",
            &fake(archive, Some(sums), Some(sig)),
            P,
            &t.path().join("stackr"),
            t.path(),
            &mut |_| {},
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("older than the running"), "{e}");
        assert_untouched(&t);
    }

    #[test]
    fn legacy_signature_is_refused() {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let pk = release_key(&kp.pk.to_base64()).unwrap();
        let sums = b"x  y\n";
        let good = sign(&kp.sk, sums, &trusted_comment("v1.0.0"));
        check_signature(&pk, sums, &good, "v1.0.0").unwrap();
        // A legacy signature has algorithm "Ed" instead of the prehashed "ED".
        let text = String::from_utf8(good).unwrap();
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let mut raw = base64_decode(&lines[1]);
        raw[1] = b'd';
        lines[1] = base64_encode(&raw);
        let legacy = lines.join("\n");
        let e = check_signature(&pk, sums, legacy.as_bytes(), "v1.0.0").unwrap_err();
        assert!(e.contains("legacy"), "{e}");
    }

    const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    fn base64_decode(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let (mut buf, mut bits) = (0u32, 0);
        for c in s.bytes().filter(|&c| c != b'=') {
            let v = B64.iter().position(|&b| b == c).unwrap() as u32;
            buf = (buf << 6) | v;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buf >> bits) as u8);
                buf &= (1 << bits) - 1;
            }
        }
        out
    }

    fn base64_encode(b: &[u8]) -> String {
        let mut out = String::new();
        for ch in b.chunks(3) {
            let n = (ch[0] as u32) << 16
                | (*ch.get(1).unwrap_or(&0) as u32) << 8
                | *ch.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= ch.len() {
                    out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn unparsable_versions_are_refused() {
        let (t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        // Running version that isn't semver: can't rule out a downgrade.
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let reg = fake(archive.clone(), Some(sums.clone()), Some(sig));
        let e = verified_latest_tag_with_key(&pk, "dev", &reg)
            .unwrap_err()
            .to_string();
        assert!(e.contains("running version 'dev' is not a semver"), "{e}");
        // Signed tag that isn't semver.
        let mut reg = fake(
            archive,
            Some(sums.clone()),
            Some(sign(&sk, sums.as_bytes(), &trusted_comment("nightly"))),
        );
        let rel = reg
            .releases
            .get_mut(&format!("{STACKR_REPO}@latest"))
            .unwrap();
        rel.tag_name = "nightly".into();
        let e = run(&pk, &reg, t.path()).unwrap_err().to_string();
        assert!(e.contains("'nightly' is not a semver"), "{e}");
        assert_untouched(&t);
    }

    #[test]
    fn cargo_update_is_pinned_to_the_verified_tag() {
        let (_t, archive) = setup();
        let (pk, sk) = keypair();
        let sums = sums_for(&archive);
        let sig = sign(&sk, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let reg = fake(archive.clone(), Some(sums.clone()), Some(sig));
        let tag = verified_latest_tag_with_key(&pk, "0.1.0", &reg).unwrap();
        assert_eq!(tag, "v9.9.9");
        let cmd = cargo_command(CLI_CRATE, &tag).unwrap();
        assert_eq!(
            cmd,
            "cargo install stackr-cli --locked --force --version 9.9.9"
        );
        assert_eq!(
            cargo_command(GUI_CRATE, "0.1.0").unwrap(),
            "cargo install stackr-gui --locked --force --version 0.1.0"
        );
        // No verified signature: no tag, so cargo never builds anything.
        let (_, other) = keypair();
        let bad = sign(&other, sums.as_bytes(), &trusted_comment("v9.9.9"));
        let e = verified_latest_tag_with_key(&pk, "0.1.0", &fake(archive, Some(sums), Some(bad)))
            .unwrap_err()
            .to_string();
        assert!(e.contains("different key"), "{e}");
        // The tag reaches `sh -c`: anything but a plain version tag is refused.
        for t in ["v1.0.0; rm -rf ~", "--git=evil", "", "v1 0", "nightly"] {
            assert!(cargo_command(CLI_CRATE, t).is_err(), "{t}");
        }
    }

    #[test]
    fn placeholder_key_disables_self_update() {
        let (t, archive) = setup();
        let reg = fake(archive, None, None);
        let e = run(PLACEHOLDER_KEY_FOR_TEST, &reg, t.path())
            .unwrap_err()
            .to_string();
        assert!(e.contains("self-update is disabled"), "{e}");
        // Refused before any network access.
        assert!(reg.calls.lock().unwrap().is_empty());
        assert_untouched(&t);
    }

    const PLACEHOLDER_KEY_FOR_TEST: &str = "untrusted comment: PLACEHOLDER\nPLACEHOLDER_KEY\n";

    #[test]
    fn embedded_key_is_the_placeholder_or_valid() {
        // Either still the placeholder (self-update refuses), or a key that parses.
        match release_key(RELEASE_PUBLIC_KEY) {
            Ok(_) => {}
            Err(e) => assert!(e.to_string().contains("self-update is disabled"), "{e}"),
        }
    }
}
