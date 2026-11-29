//! Self-update for the reserved id `stackr` (§9.1).

use crate::check::{RegistryClient, STACKR_REPO};
use crate::error::{Error, IoContext, Result};
use crate::github;
use crate::platform::Platform;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

/// npm package that installs the `stackr` binary (`stackr` itself is taken on npm).
/// Must match `npm-scope`/`npm-package` in dist-workspace.toml (a test checks it).
pub const NPM_PACKAGE: &str = "@jasenmichael/stackr";
/// How a cargo-installed stackr updates itself (`stackr` is taken on crates.io,
/// so the binary package isn't published there; see docs/decisions.md).
pub const CARGO_INSTALL: &str =
    "cargo install --git https://github.com/jasenmichael/stackr stackr --locked";
/// Release archives are `<ARCHIVE_PREFIX>-<target>.tar.gz` (the bin package name).
pub const ARCHIVE_PREFIX: &str = "stackr";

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
        InstallMethod::Cargo => Some(format!("{CARGO_INSTALL} --force")),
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
    let glob = format!("{ARCHIVE_PREFIX}-{}.tar.gz", platform.release_target());
    let asset = github::select_asset(&release, &glob)?;
    out(&format!(
        "downloading {} ({})",
        asset.name, release.tag_name
    ));
    let work = crate::fsutil::unique_temp_dir(work_dir, "self-update")?;
    let res = replace_from_release(&release, asset, client, &work, target, out);
    let _ = std::fs::remove_dir_all(&work);
    res?;
    out(&format!("replaced {}", target.display()));
    Ok(release.tag_name)
}

fn replace_from_release(
    release: &crate::check::Release,
    asset: &crate::check::Asset,
    client: &dyn RegistryClient,
    work: &Path,
    target: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<()> {
    // Checksums are mandatory for self-update.
    let archive = github::download_verified(client, release, asset, work, true, out)?;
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

    fn fake(archive: Vec<u8>, sum: Option<String>) -> FakeRegistry {
        let p = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let name = format!("stackr-{}.tar.gz", p.release_target());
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
        let archive = tar_gz(&[("stackr-x86_64-unknown-linux-musl/stackr", b"new-binary")]);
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
