//! Built-in `github-release` installer (M2b): download the matching release
//! asset, verify its checksum when one is published, extract it, and place the
//! binaries in `~/.local/bin`.

use crate::app::AssetSpec;
use crate::check::{Asset, RegistryClient, Release};
use crate::error::{Error, IoContext, Result};
use crate::platform::Platform;
use sha2::Digest;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Whether `b` is a safe binary name: one normal path component, no `/`, `\\`,
/// `..`, leading `.`, NUL or control characters.
pub fn valid_bin_name(b: &str) -> bool {
    !b.is_empty()
        && !b.starts_with('.')
        && !b.starts_with('-')
        && !b.chars().any(|c| c == '/' || c == '\\' || c.is_control())
}

fn check_bins(bins: &[String]) -> Result<()> {
    match bins.iter().find(|b| !valid_bin_name(b)) {
        Some(b) => Err(Error::Other(format!(
            "invalid bin name '{b}': must be a plain file name (no '/', '\\', '..' or leading '.')"
        ))),
        None => Ok(()),
    }
}

/// `~/.local/bin`.
pub fn user_bin_dir(home: &Path) -> PathBuf {
    home.join(".local").join("bin")
}

fn is_checksum_name(n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    l.ends_with(".sha256")
        || l.ends_with(".sha256sum")
        || l.ends_with(".sha512")
        || l.ends_with(".sig")
        || l.ends_with(".asc")
        || l.ends_with(".pem")
        || l.ends_with(".sbom")
        || l.contains("checksums")
        || l.contains("sha256sums")
}

/// Pick the release asset matching the glob (checksum/signature files excluded).
pub fn select_asset<'a>(release: &'a Release, glob: &str) -> Result<&'a Asset> {
    let pat = glob::Pattern::new(glob)
        .map_err(|e| Error::Other(format!("bad asset glob '{glob}': {e}")))?;
    let mut matches: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|a| pat.matches(&a.name) && !is_checksum_name(&a.name))
        .collect();
    matches.sort_by(|a, b| a.name.cmp(&b.name));
    matches.first().copied().ok_or_else(|| {
        Error::Other(format!(
            "no asset in release {} matches '{glob}' (assets: {})",
            release.tag_name,
            release
                .assets
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })
}

/// Hex sha256.
pub fn sha256_hex(b: &[u8]) -> String {
    let d = sha2::Sha256::digest(b);
    d.iter().map(|x| format!("{x:02x}")).collect()
}

/// Expected sha256 for `asset` from `<asset>.sha256` or a checksums file in the release.
pub fn expected_checksum(
    client: &dyn RegistryClient,
    release: &Release,
    asset: &Asset,
) -> std::result::Result<Option<String>, String> {
    let own = format!("{}.sha256", asset.name);
    let candidates: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|a| a.name == own)
        .chain(release.assets.iter().filter(|a| {
            let l = a.name.to_ascii_lowercase();
            (l.contains("checksums") || l.contains("sha256sums"))
                && !l.ends_with(".sig")
                && !l.ends_with(".asc")
        }))
        .collect();
    for c in candidates {
        let text = String::from_utf8_lossy(&client.download(&c.browser_download_url)?).into_owned();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(hash), name) = (parts.next(), parts.next()) else {
                continue;
            };
            let name = name.map(|n| n.trim_start_matches('*'));
            let name_ok = match name {
                None => c.name == own,
                Some(n) => n == asset.name || n.ends_with(&format!("/{}", asset.name)),
            };
            if name_ok && hash.len() == 64 && hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Ok(Some(hash.to_ascii_lowercase()));
            }
        }
    }
    Ok(None)
}

/// Extract an archive (by file name) into `dest`.
pub fn extract(name: &str, bytes: &[u8], dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).at(dest)?;
    let l = name.to_ascii_lowercase();
    if l.ends_with(".tar.gz") || l.ends_with(".tgz") {
        let gz = flate2::read::GzDecoder::new(bytes);
        tar::Archive::new(gz)
            .unpack(dest)
            .map_err(|e| Error::Other(format!("extracting {name}: {e}")))?;
    } else if l.ends_with(".tar") {
        tar::Archive::new(bytes)
            .unpack(dest)
            .map_err(|e| Error::Other(format!("extracting {name}: {e}")))?;
    } else if l.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|e| Error::Other(format!("reading {name}: {e}")))?;
        z.extract(dest)
            .map_err(|e| Error::Other(format!("extracting {name}: {e}")))?;
    } else if l.ends_with(".gz") {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .read_to_end(&mut out)
            .map_err(|e| Error::Other(format!("decompressing {name}: {e}")))?;
        let base = name[..name.len() - 3].to_string();
        std::fs::write(dest.join(base), out).at(dest)?;
    } else if l.ends_with(".xz") || l.ends_with(".zst") || l.ends_with(".bz2") || l.ends_with(".7z")
    {
        return Err(Error::Other(format!(
            "unsupported archive format for {name} (supported: .tar.gz, .tgz, .tar, .zip, .gz, or a bare binary)"
        )));
    } else {
        std::fs::write(dest.join(name), bytes).at(dest)?;
    }
    Ok(())
}

fn find_file(root: &Path, file_name: &str) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    let mut found: Vec<PathBuf> = Vec::new();
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() && p.file_name().is_some_and(|n| n == file_name) {
                found.push(p);
            }
        }
    }
    // shallowest match wins
    found.sort_by_key(|p| p.components().count());
    found.into_iter().next()
}

/// Inputs for [`install`].
pub struct InstallSpec<'a> {
    pub repo: &'a str,
    pub asset: &'a AssetSpec,
    pub bins: &'a [String],
    /// Version/tag to install; None = latest.
    pub version: Option<&'a str>,
    pub platform: Platform,
    pub home: &'a Path,
    /// Scratch dir for extraction (removed afterwards).
    pub work_dir: &'a Path,
    /// Current PATH, to warn when a bin would shadow an existing command.
    pub path: &'a str,
}

/// Fetch the release (trying `v<version>` then `<version>` for pins).
pub fn fetch_release(
    client: &dyn RegistryClient,
    repo: &str,
    version: Option<&str>,
) -> Result<Release> {
    match version {
        None => client.github_release(repo, None).map_err(Error::Network),
        Some(v) => {
            let v = v.trim_start_matches('v');
            client
                .github_release(repo, Some(&format!("v{v}")))
                .or_else(|_| client.github_release(repo, Some(v)))
                .map_err(Error::Network)
        }
    }
}

/// Install: returns the placed files.
pub fn install(
    client: &dyn RegistryClient,
    spec: &InstallSpec<'_>,
    out: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>> {
    check_bins(spec.bins)?;
    let release = fetch_release(client, spec.repo, spec.version)?;
    let glob = spec.asset.for_platform(&spec.platform).ok_or_else(|| {
        Error::Other(format!(
            "no asset configured for platform {}",
            spec.platform
        ))
    })?;
    let asset = select_asset(&release, &glob)?;
    out(&format!(
        "downloading {} ({})",
        asset.name, release.tag_name
    ));
    let bytes = client
        .download(&asset.browser_download_url)
        .map_err(Error::Network)?;
    match expected_checksum(client, &release, asset).map_err(Error::Network)? {
        Some(want) => {
            let got = sha256_hex(&bytes);
            if got != want {
                return Err(Error::Other(format!(
                    "checksum mismatch for {}: expected {want}, got {got}",
                    asset.name
                )));
            }
            out(&format!("sha256 verified ({want})"));
        }
        None => out("no checksum published for this asset; skipping verification"),
    }
    let work = spec.work_dir.join(format!("gh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let result = place(&asset.name, &bytes, &work, spec, out);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn place(
    name: &str,
    bytes: &[u8],
    work: &Path,
    spec: &InstallSpec<'_>,
    out: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>> {
    extract(name, bytes, work)?;
    let bin_dir = user_bin_dir(spec.home);
    std::fs::create_dir_all(&bin_dir).at(&bin_dir)?;
    let mut placed = Vec::new();
    for b in spec.bins {
        let src = find_file(work, b).or_else(|| {
            // a bare-binary asset may be named after the asset, not the bin
            (spec.bins.len() == 1)
                .then(|| work.join(name))
                .filter(|p| p.is_file())
        });
        let Some(src) = src else {
            return Err(Error::Other(format!("'{b}' not found inside {name}")));
        };
        let dest = bin_dir.join(b);
        if let Some(existing) = crate::probe::which_in(b, spec.path)
            && existing.parent() != Some(bin_dir.as_path())
        {
            out(&format!(
                "warning: '{b}' already exists on PATH at {}; the copy in {} {} it",
                existing.display(),
                bin_dir.display(),
                if path_index(spec.path, &bin_dir)
                    < path_index(spec.path, existing.parent().unwrap_or(Path::new("/")))
                {
                    "will shadow"
                } else {
                    "is shadowed by"
                }
            ));
        }
        let tmp = bin_dir.join(format!(".{b}.stackr-tmp"));
        std::fs::copy(&src, &tmp).at(&tmp)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).at(&tmp)?;
        }
        std::fs::rename(&tmp, &dest).at(&dest)?;
        out(&format!("placed {}", dest.display()));
        placed.push(dest);
    }
    Ok(placed)
}

fn path_index(path: &str, dir: &Path) -> usize {
    path.split(':')
        .position(|p| Path::new(p) == dir)
        .unwrap_or(usize::MAX)
}

/// Remove placed files (recorded ones, else `~/.local/bin/<bin>`). Recorded
/// paths outside `~/.local/bin` (a tampered `state.json`) are refused.
pub fn uninstall(
    bins: &[String],
    recorded: &[PathBuf],
    home: &Path,
    out: &mut dyn FnMut(&str),
) -> Result<()> {
    check_bins(bins)?;
    let bin_dir = user_bin_dir(home);
    let targets: Vec<PathBuf> = if recorded.is_empty() {
        bins.iter().map(|b| bin_dir.join(b)).collect()
    } else {
        recorded.to_vec()
    };
    for t in &targets {
        let ok = t.parent() == Some(bin_dir.as_path())
            && t.file_name()
                .is_some_and(|n| valid_bin_name(&n.to_string_lossy()));
        if !ok {
            return Err(Error::Other(format!(
                "refusing to delete {}: recorded files must be directly inside {}",
                t.display(),
                bin_dir.display()
            )));
        }
    }
    for t in targets {
        match std::fs::remove_file(&t) {
            Ok(()) => out(&format!("removed {}", t.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&t, e)),
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// In-memory registry for tests.
    #[derive(Debug, Default)]
    pub struct FakeRegistry {
        pub releases: HashMap<String, Release>,
        pub files: HashMap<String, Vec<u8>>,
        pub calls: Mutex<Vec<String>>,
    }

    impl RegistryClient for FakeRegistry {
        fn github_release(
            &self,
            repo: &str,
            tag: Option<&str>,
        ) -> std::result::Result<Release, String> {
            let key = format!("{repo}@{}", tag.unwrap_or("latest"));
            self.calls.lock().unwrap().push(key.clone());
            self.releases
                .get(&key)
                .cloned()
                .ok_or_else(|| format!("HTTP 404 {key}"))
        }
        fn npm_latest(&self, _: &str) -> std::result::Result<String, String> {
            Err("n/a".into())
        }
        fn crates_latest(&self, _: &str) -> std::result::Result<String, String> {
            Err("n/a".into())
        }
        fn download(&self, url: &str) -> std::result::Result<Vec<u8>, String> {
            self.files
                .get(url)
                .cloned()
                .ok_or_else(|| format!("HTTP 404 {url}"))
        }
    }

    pub fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for (name, data) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, name, *data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap()
    }

    fn release(tag: &str, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            assets: assets
                .iter()
                .map(|n| Asset {
                    name: n.to_string(),
                    browser_download_url: format!("mem://{n}"),
                })
                .collect(),
        }
    }

    fn spec<'a>(
        asset: &'a AssetSpec,
        bins: &'a [String],
        home: &'a Path,
        work: &'a Path,
        v: Option<&'a str>,
    ) -> InstallSpec<'a> {
        InstallSpec {
            repo: "o/tool",
            asset,
            bins,
            version: v,
            platform: Platform {
                os: "linux",
                arch: "x86_64",
            },
            home,
            work_dir: work,
            path: "/usr/bin:/bin",
        }
    }

    #[test]
    fn select_ignores_checksums() {
        let r = release(
            "v1",
            &[
                "tool-linux.tar.gz.sha256",
                "tool-linux.tar.gz",
                "tool-mac.tar.gz",
            ],
        );
        assert_eq!(
            select_asset(&r, "tool-linux*").unwrap().name,
            "tool-linux.tar.gz"
        );
        assert!(select_asset(&r, "nope*").is_err());
    }

    #[test]
    fn install_tar_gz_with_checksums_file() {
        let t = tempfile::tempdir().unwrap();
        let archive = tar_gz(&[
            ("tool-1.0/tool", b"#!/bin/sh\necho tool 1.0\n"),
            ("tool-1.0/README", b"r"),
        ]);
        let mut reg = FakeRegistry::default();
        reg.releases.insert(
            "o/tool@latest".into(),
            release("v1.0.0", &["tool_1.0_linux_amd64.tar.gz", "checksums.txt"]),
        );
        reg.files.insert(
            "mem://checksums.txt".into(),
            format!("{}  tool_1.0_linux_amd64.tar.gz\n", sha256_hex(&archive)).into_bytes(),
        );
        reg.files
            .insert("mem://tool_1.0_linux_amd64.tar.gz".into(), archive);
        let asset = AssetSpec::PerPlatform(
            [(
                "linux-x86_64".to_string(),
                "tool_*_linux_amd64.tar.gz".to_string(),
            )]
            .into(),
        );
        let bins = vec!["tool".to_string()];
        let mut lines = Vec::new();
        let placed = install(
            &reg,
            &spec(&asset, &bins, t.path(), &t.path().join("work"), None),
            &mut |l| lines.push(l.to_string()),
        )
        .unwrap();
        assert_eq!(placed, vec![t.path().join(".local/bin/tool")]);
        assert!(lines.iter().any(|l| l.contains("sha256 verified")));
        assert!(
            !t.path()
                .join("work")
                .join(format!("gh-{}", std::process::id()))
                .exists()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&placed[0]).unwrap().permissions().mode() & 0o777,
                0o755
            );
        }
        uninstall(&bins, &placed, t.path(), &mut |_| {}).unwrap();
        assert!(!placed[0].exists());
    }

    #[test]
    fn checksum_mismatch_fails() {
        let t = tempfile::tempdir().unwrap();
        let archive = tar_gz(&[("tool", b"x")]);
        let mut reg = FakeRegistry::default();
        reg.releases.insert(
            "o/tool@latest".into(),
            release("v1", &["tool.tar.gz", "tool.tar.gz.sha256"]),
        );
        reg.files.insert("mem://tool.tar.gz".into(), archive);
        reg.files.insert(
            "mem://tool.tar.gz.sha256".into(),
            format!("{}\n", "0".repeat(64)).into_bytes(),
        );
        let asset = AssetSpec::One("tool.tar.gz".into());
        let bins = vec!["tool".to_string()];
        let err = install(
            &reg,
            &spec(&asset, &bins, t.path(), t.path(), None),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(err.to_string().contains("checksum mismatch"));
        assert!(!t.path().join(".local/bin/tool").exists());
    }

    #[test]
    fn pinned_version_and_bare_binary() {
        let t = tempfile::tempdir().unwrap();
        let mut reg = FakeRegistry::default();
        reg.releases
            .insert("o/tool@2.0.0".into(), release("2.0.0", &["tool-{arch}"]));
        reg.releases.get_mut("o/tool@2.0.0").unwrap().assets[0].name = "tool-x86_64".into();
        reg.releases.get_mut("o/tool@2.0.0").unwrap().assets[0].browser_download_url =
            "mem://bare".into();
        reg.files
            .insert("mem://bare".into(), b"#!/bin/sh\n".to_vec());
        let asset = AssetSpec::One("tool-{arch}".into());
        let bins = vec!["tool".to_string()];
        let mut lines = Vec::new();
        let placed = install(
            &reg,
            &spec(&asset, &bins, t.path(), t.path(), Some("2.0.0")),
            &mut |l| lines.push(l.to_string()),
        )
        .unwrap();
        assert!(placed[0].ends_with(".local/bin/tool"));
        assert!(lines.iter().any(|l| l.contains("no checksum")));
        // tried v2.0.0 first, then 2.0.0
        assert_eq!(
            *reg.calls.lock().unwrap(),
            vec!["o/tool@v2.0.0", "o/tool@2.0.0"]
        );
    }

    #[test]
    fn missing_bin_in_archive() {
        let t = tempfile::tempdir().unwrap();
        let mut reg = FakeRegistry::default();
        reg.releases
            .insert("o/tool@latest".into(), release("v1", &["t.tar.gz"]));
        reg.files
            .insert("mem://t.tar.gz".into(), tar_gz(&[("other", b"x")]));
        let asset = AssetSpec::One("t.tar.gz".into());
        let bins = vec!["tool".to_string()];
        assert!(
            install(
                &reg,
                &spec(&asset, &bins, t.path(), t.path(), None),
                &mut |_| {}
            )
            .unwrap_err()
            .to_string()
            .contains("not found inside")
        );
    }

    #[test]
    fn bin_names_validated() {
        for ok in ["rg", "tool-x", "a.b"] {
            assert!(valid_bin_name(ok), "{ok}");
        }
        for bad in ["", "../x", "a/b", "a\\b", ".hidden", "..", "-x", "a\nb"] {
            assert!(!valid_bin_name(bad), "{bad:?}");
        }
        let t = tempfile::tempdir().unwrap();
        let reg = FakeRegistry::default();
        let asset = AssetSpec::One("t.tar.gz".into());
        let bins = vec!["../x".to_string()];
        let e = install(
            &reg,
            &spec(&asset, &bins, t.path(), t.path(), None),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.to_string().contains("invalid bin name"));
        assert!(uninstall(&bins, &[], t.path(), &mut |_| {}).is_err());
    }

    #[test]
    fn uninstall_refuses_recorded_paths_outside_bin_dir() {
        let t = tempfile::tempdir().unwrap();
        let victim = t.path().join("important");
        std::fs::write(&victim, "x").unwrap();
        let bins = vec!["tool".to_string()];
        let e = uninstall(&bins, std::slice::from_ref(&victim), t.path(), &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("refusing to delete"));
        assert!(victim.exists());
        let sneaky = t.path().join(".local/bin/../../important");
        assert!(uninstall(&bins, &[sneaky], t.path(), &mut |_| {}).is_err());
        assert!(victim.exists());
    }

    #[test]
    fn warns_when_shadowing_existing_command() {
        let t = tempfile::tempdir().unwrap();
        let sys = t.path().join("sys");
        std::fs::create_dir_all(&sys).unwrap();
        std::fs::write(sys.join("tool"), "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(sys.join("tool"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
        }
        let mut reg = FakeRegistry::default();
        reg.releases
            .insert("o/tool@latest".into(), release("v1", &["t.tar.gz"]));
        reg.files
            .insert("mem://t.tar.gz".into(), tar_gz(&[("tool", b"x")]));
        let asset = AssetSpec::One("t.tar.gz".into());
        let bins = vec!["tool".to_string()];
        let path = format!(
            "{}:{}",
            t.path().join(".local/bin").display(),
            sys.display()
        );
        let mut sp = spec(&asset, &bins, t.path(), t.path(), None);
        sp.path = &path;
        let mut lines = Vec::new();
        install(&reg, &sp, &mut |l| lines.push(l.to_string())).unwrap();
        assert!(
            lines
                .iter()
                .any(|l| l.contains("already exists on PATH") && l.contains("will shadow")),
            "{lines:?}"
        );
    }

    #[test]
    fn zip_extract() {
        let t = tempfile::tempdir().unwrap();
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("d/tool", zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut w, b"bin").unwrap();
            w.finish().unwrap();
        }
        extract("a.zip", &buf.into_inner(), t.path()).unwrap();
        assert_eq!(std::fs::read(t.path().join("d/tool")).unwrap(), b"bin");
    }
}
