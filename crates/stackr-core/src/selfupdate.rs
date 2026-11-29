//! Self-update for the reserved id `stackr` (§9.1).

use crate::check::{RegistryClient, STACKR_REPO};
use crate::error::{Error, IoContext, Result};
use crate::github;
use crate::platform::Platform;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

/// npm package name (see docs/decisions.md: `stackr` is taken on npm).
pub const NPM_PACKAGE: &str = "stackr-cli";
/// crates.io package that installs the `stackr` binary.
pub const CRATE: &str = "stackr-cli";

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
        InstallMethod::Cargo => Some(format!("cargo install {CRATE} --locked")),
        InstallMethod::Release => None,
    };
    Ok(SelfUpdatePlan {
        method,
        exe,
        command,
    })
}

/// Download the latest release for `platform`, verify its sha256, and atomically
/// replace `target` with the new `stackr`. Returns the release tag.
pub fn update_release_binary(
    client: &dyn RegistryClient,
    platform: Platform,
    target: &Path,
    work_dir: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<String> {
    let release = client
        .github_release(STACKR_REPO, None)
        .map_err(Error::Network)?;
    let glob = format!("{CRATE}-{}.tar.gz", platform.release_target());
    let asset = github::select_asset(&release, &glob)?;
    out(&format!(
        "downloading {} ({})",
        asset.name, release.tag_name
    ));
    let bytes = client
        .download(&asset.browser_download_url)
        .map_err(Error::Network)?;
    let want = github::expected_checksum(client, &release, asset)
        .map_err(Error::Network)?
        .ok_or_else(|| {
            Error::Other(format!(
                "release {} has no checksum for {}; refusing to self-update",
                release.tag_name, asset.name
            ))
        })?;
    let got = github::sha256_hex(&bytes);
    if got != want {
        return Err(Error::Other(format!(
            "checksum mismatch for {}: expected {want}, got {got}",
            asset.name
        )));
    }
    out("sha256 verified");
    let work = work_dir.join(format!("self-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    github::extract(&asset.name, &bytes, &work)?;
    let new_bin = find_named(&work, "stackr")
        .ok_or_else(|| Error::Other(format!("no 'stackr' binary inside {}", asset.name)))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new_bin, std::fs::Permissions::from_mode(0o755)).at(&new_bin)?;
    }
    let running = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok());
    let res = if running.as_deref() == Some(target) {
        self_replace::self_replace(&new_bin)
            .map_err(|e| Error::Other(format!("replacing the running binary: {e}")))
    } else {
        let tmp = target.with_extension("stackr-new");
        std::fs::copy(&new_bin, &tmp).at(&tmp)?;
        std::fs::rename(&tmp, target).at(target)
    };
    let _ = std::fs::remove_dir_all(&work);
    res?;
    out(&format!("replaced {}", target.display()));
    Ok(release.tag_name)
}

fn find_named(root: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().is_some_and(|n| n == name) {
                return Some(p);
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

    #[test]
    fn detects_install_method() {
        let home = Path::new("/home/u");
        assert_eq!(
            detect(
                Path::new("/home/u/.nvm/versions/node/v22/lib/node_modules/stackr-cli/bin/stackr"),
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

    fn fake(archive: Vec<u8>, sum: Option<String>) -> FakeRegistry {
        let p = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let name = format!("stackr-cli-{}.tar.gz", p.release_target());
        let mut assets = vec![Asset {
            name: name.clone(),
            browser_download_url: "mem://a".into(),
        }];
        let mut reg = FakeRegistry::default();
        if let Some(s) = sum {
            assets.push(Asset {
                name: format!("{name}.sha256"),
                browser_download_url: "mem://s".into(),
            });
            reg.files
                .insert("mem://s".into(), format!("{s}  {name}\n").into_bytes());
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

    #[test]
    fn replaces_target_after_checksum() {
        let t = tempfile::tempdir().unwrap();
        let target = t.path().join("stackr");
        std::fs::write(&target, b"old").unwrap();
        let archive = tar_gz(&[("stackr-cli-x86_64-unknown-linux-musl/stackr", b"new-binary")]);
        let reg = fake(archive.clone(), Some(github::sha256_hex(&archive)));
        let p = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let tag = update_release_binary(&reg, p, &target, t.path(), &mut |_| {}).unwrap();
        assert_eq!(tag, "v9.9.9");
        assert_eq!(std::fs::read(&target).unwrap(), b"new-binary");
    }

    #[test]
    fn refuses_without_or_with_bad_checksum() {
        let t = tempfile::tempdir().unwrap();
        let target = t.path().join("stackr");
        std::fs::write(&target, b"old").unwrap();
        let archive = tar_gz(&[("stackr", b"new")]);
        let p = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let e = update_release_binary(
            &fake(archive.clone(), None),
            p,
            &target,
            t.path(),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.to_string().contains("no checksum"));
        let e = update_release_binary(
            &fake(archive, Some("0".repeat(64))),
            p,
            &target,
            t.path(),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.to_string().contains("checksum mismatch"));
        assert_eq!(std::fs::read(&target).unwrap(), b"old");
    }
}
