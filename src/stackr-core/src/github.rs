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
        && !crate::sudo::RESERVED_BINS.contains(&b)
        && !b.starts_with('.')
        && !b.starts_with('-')
        && !b.chars().any(|c| c == '/' || c == '\\' || c.is_control())
}

fn check_bins(bins: &[String]) -> Result<()> {
    match bins.iter().find(|b| !valid_bin_name(b)) {
        Some(b) => Err(Error::Other(format!(
            "invalid bin name '{b}': must be a plain file name (no '/', '\\', '..' or leading '.'), and not sudo/su/doas"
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
    hex(&sha2::Sha256::digest(b))
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|x| format!("{x:02x}")).collect()
}

/// Supported digest algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algo {
    Sha256,
    Sha512,
}

impl Algo {
    fn from_hex_len(n: usize) -> Option<Algo> {
        match n {
            64 => Some(Algo::Sha256),
            128 => Some(Algo::Sha512),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Algo::Sha256 => "sha256",
            Algo::Sha512 => "sha512",
        }
    }
}

/// An expected digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checksum {
    pub algo: Algo,
    pub hex: String,
}

/// Parse `sha256:<hex>`, `sha512:<hex>`, or bare hex (length picks algo).
pub fn parse_checksum(s: &str) -> Result<Checksum> {
    let s = s.trim();
    let (algo, hex) = if let Some(rest) = s.strip_prefix("sha256:") {
        (Algo::Sha256, rest.trim())
    } else if let Some(rest) = s.strip_prefix("sha512:") {
        (Algo::Sha512, rest.trim())
    } else if let Some(a) = Algo::from_hex_len(s.len()) {
        (a, s)
    } else {
        return Err(Error::Other(format!(
            "checksum must be sha256:<64 hex>, sha512:<128 hex>, or bare hex of those lengths (got {} chars)",
            s.len()
        )));
    };
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) || Algo::from_hex_len(hex.len()) != Some(algo) {
        return Err(Error::Other(format!(
            "invalid {} checksum hex (len {})",
            algo.name(),
            hex.len()
        )));
    }
    Ok(Checksum {
        algo,
        hex: hex.to_ascii_lowercase(),
    })
}

/// Hash `path` with `algo` and compare to `want`.
pub fn verify_file(path: &Path, want: &Checksum) -> Result<()> {
    let mut f = std::fs::File::open(path).at(path)?;
    let mut sha256 = sha2::Sha256::new();
    let mut sha512 = sha2::Sha512::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let read = f.read(&mut buf).at(path)?;
        if read == 0 {
            break;
        }
        sha256.update(&buf[..read]);
        sha512.update(&buf[..read]);
    }
    let got = match want.algo {
        Algo::Sha256 => hex(&sha256.finalize()),
        Algo::Sha512 => hex(&sha512.finalize()),
    };
    if got != want.hex {
        return Err(Error::Other(format!(
            "checksum mismatch for {}: expected {} {}, got {got}",
            path.display(),
            want.algo.name(),
            want.hex
        )));
    }
    Ok(())
}

fn is_checksum_list(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    (l.contains("checksums") || l.contains("sha256sums") || l.contains("sha512sums"))
        && !l.ends_with(".sig")
        && !l.ends_with(".asc")
        && !l.ends_with(".pem")
}

/// Expected digest for `asset` from `<asset>.sha256` / `<asset>.sha512` or a
/// checksums file in the release. `Ok(None)` = the release publishes no checksum
/// file at all. A checksum file that exists but doesn't list the asset is an error.
pub fn expected_checksum(
    client: &dyn RegistryClient,
    release: &Release,
    asset: &Asset,
) -> std::result::Result<Option<Checksum>, String> {
    let own: [String; 2] = [
        format!("{}.sha256", asset.name),
        format!("{}.sha512", asset.name),
    ];
    let candidates: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|a| own.contains(&a.name))
        .chain(release.assets.iter().filter(|a| is_checksum_list(&a.name)))
        .collect();
    if candidates.is_empty() {
        return Ok(None);
    }
    for c in &candidates {
        let text = String::from_utf8_lossy(&client.download(&c.browser_download_url)?).into_owned();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(hash), name) = (parts.next(), parts.next()) else {
                continue;
            };
            let name = name.map(|n| n.trim_start_matches('*'));
            let name_ok = match name {
                None => own.contains(&c.name),
                Some(n) => n == asset.name || n.ends_with(&format!("/{}", asset.name)),
            };
            let Some(algo) = Algo::from_hex_len(hash.len()) else {
                continue;
            };
            if name_ok && hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Ok(Some(Checksum {
                    algo,
                    hex: hash.to_ascii_lowercase(),
                }));
            }
        }
    }
    Err(format!(
        "checksum file(s) {} don't list {}; refusing to install an unverifiable asset",
        candidates
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        asset.name
    ))
}

/// Writer that hashes everything passing through it.
struct HashingWriter<W> {
    inner: W,
    sha256: sha2::Sha256,
    sha512: sha2::Sha512,
}

impl<W: std::io::Write> std::io::Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.sha256.update(&buf[..n]);
        self.sha512.update(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Stream `asset` into a unique temp file under `dir` while hashing it, then verify
/// against the release's checksum. With `require`, a missing checksum is an error.
pub fn download_verified(
    client: &dyn RegistryClient,
    release: &Release,
    asset: &Asset,
    dir: &Path,
    require: bool,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    let expected = expected_checksum(client, release, asset).map_err(Error::Other)?;
    if expected.is_none() && require {
        return Err(Error::Other(format!(
            "release {} publishes no checksum for {}, and checksums are required for this app (require_checksum)",
            release.tag_name, asset.name
        )));
    }
    download_expected(client, asset, dir, expected, out)
}

fn download_cached(
    client: &dyn RegistryClient,
    release: &Release,
    asset: &Asset,
    cache: &crate::download::Cache,
    require: bool,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    let expected = expected_checksum(client, release, asset).map_err(Error::Other)?;
    if expected.is_none() && require {
        return Err(Error::Other(format!(
            "release {} publishes no checksum for {}, and checksums are required for this app (require_checksum)",
            release.tag_name, asset.name
        )));
    }
    // GitHub checksums are published by the same mutable release response, not
    // pinned in the recipe. Verify them, but never use them to admit a blob to
    // the shared cache.
    let artifact = cache.fetch_local_with(
        &format!("github:{}", asset.browser_download_url),
        expected.as_ref(),
        false,
        |writer| {
            client
                .download_to(&asset.browser_download_url, writer)
                .map_err(Error::Network)?;
            Ok(asset.name.clone())
        },
    )?;
    match expected {
        Some(want) => out(&format!("{} verified ({})", want.algo.name(), want.hex)),
        None => out("no checksum published for this asset; cached locally only"),
    }
    Ok(artifact.path)
}

/// Stream `asset` into a unique temp file under `dir` while hashing it, and check it
/// against `expected` (None = no check). The file is removed on a mismatch.
pub fn download_expected(
    client: &dyn RegistryClient,
    asset: &Asset,
    dir: &Path,
    expected: Option<Checksum>,
    out: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    let (file, path) = crate::fsutil::unique_temp_file(dir, &asset.name)?;
    let mut w = HashingWriter {
        inner: std::io::BufWriter::new(file),
        sha256: sha2::Sha256::new(),
        sha512: sha2::Sha512::new(),
    };
    let res = client
        .download_to(&asset.browser_download_url, &mut w)
        .map_err(Error::Network)
        .and_then(|_| std::io::Write::flush(&mut w).at(&path));
    if let Err(e) = res {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    match expected {
        Some(want) => {
            let got = match want.algo {
                Algo::Sha256 => hex(&w.sha256.finalize()),
                Algo::Sha512 => hex(&w.sha512.finalize()),
            };
            if got != want.hex {
                let _ = std::fs::remove_file(&path);
                return Err(Error::Other(format!(
                    "checksum mismatch for {}: expected {} {}, got {got}",
                    asset.name,
                    want.algo.name(),
                    want.hex
                )));
            }
            out(&format!("{} verified ({})", want.algo.name(), want.hex));
        }
        None => out("no checksum published for this asset; skipping verification"),
    }
    Ok(path)
}

/// Extract an archive (by file name) from bytes into `dest`.
pub fn extract(name: &str, bytes: &[u8], dest: &Path) -> Result<()> {
    extract_reader(name, std::io::Cursor::new(bytes), dest)
}

/// Extract an archive file into `dest`.
pub fn extract_file(name: &str, src: &Path, dest: &Path) -> Result<()> {
    let f = std::fs::File::open(src).at(src)?;
    extract_reader(name, std::io::BufReader::new(f), dest)
}

fn extract_reader<R: Read + std::io::Seek>(name: &str, mut r: R, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).at(dest)?;
    let l = name.to_ascii_lowercase();
    let err = |e: &dyn std::fmt::Display| Error::Other(format!("extracting {name}: {e}"));
    if l.ends_with(".tar.gz") || l.ends_with(".tgz") {
        tar::Archive::new(flate2::read::GzDecoder::new(r))
            .unpack(dest)
            .map_err(|e| err(&e))?;
    } else if l.ends_with(".tar") {
        tar::Archive::new(r).unpack(dest).map_err(|e| err(&e))?;
    } else if l.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(r).map_err(|e| err(&e))?;
        z.extract(dest).map_err(|e| err(&e))?;
    } else if l.ends_with(".gz") {
        let base = &name[..name.len() - 3];
        let target = dest.join(base);
        let mut f = std::fs::File::create(&target).at(&target)?;
        std::io::copy(&mut flate2::read::GzDecoder::new(r), &mut f).map_err(|e| err(&e))?;
    } else if l.ends_with(".xz") || l.ends_with(".zst") || l.ends_with(".bz2") || l.ends_with(".7z")
    {
        return Err(Error::Other(format!(
            "unsupported archive format for {name} (supported: .tar.gz, .tgz, .tar, .zip, .gz, or a bare binary)"
        )));
    } else {
        let target = dest.join(name);
        let mut f = std::fs::File::create(&target).at(&target)?;
        std::io::copy(&mut r, &mut f).at(&target)?;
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
    /// Fail when the release publishes no checksum for the asset.
    pub require_checksum: bool,
    /// Override the default CAS root. Tests use an isolated directory.
    pub cache_dir: Option<PathBuf>,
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
    let cache = match &spec.cache_dir {
        Some(root) => crate::download::Cache::new(crate::download::CacheConfig {
            root: root.clone(),
            max_blob_bytes: Some(crate::download::DEFAULT_MAX_BLOB_BYTES),
        }),
        None => crate::download::Cache::from_env()?,
    };
    let work = crate::fsutil::unique_temp_dir(spec.work_dir, "gh")?;
    let result = download_cached(client, &release, asset, &cache, spec.require_checksum, out)
        .and_then(|file| place(&asset.name, &file, &work.join("x"), spec, out));
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn place(
    name: &str,
    archive: &Path,
    work: &Path,
    spec: &InstallSpec<'_>,
    out: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>> {
    extract_file(name, archive, work)?;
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
        let (mut f, tmp) = crate::fsutil::unique_temp_file(&bin_dir, b)?;
        let copied = std::fs::File::open(&src)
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
        crate::fsutil::persist(&tmp, &dest)?;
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
            require_checksum: false,
            cache_dir: Some(work.join("cas")),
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
    fn checksums_file_missing_the_asset_fails() {
        let t = tempfile::tempdir().unwrap();
        let mut reg = FakeRegistry::default();
        reg.releases.insert(
            "o/tool@latest".into(),
            release("v1", &["t.tar.gz", "checksums.txt"]),
        );
        reg.files
            .insert("mem://t.tar.gz".into(), tar_gz(&[("tool", b"x")]));
        reg.files.insert(
            "mem://checksums.txt".into(),
            format!("{}  other.tar.gz\n", "a".repeat(64)).into_bytes(),
        );
        let asset = AssetSpec::One("t.tar.gz".into());
        let bins = vec!["tool".to_string()];
        let e = install(
            &reg,
            &spec(&asset, &bins, t.path(), t.path(), None),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.to_string().contains("don't list t.tar.gz"), "{e}");
        assert!(!t.path().join(".local/bin/tool").exists());
    }

    #[test]
    fn sha512_files_supported() {
        use sha2::Digest;
        let t = tempfile::tempdir().unwrap();
        let archive = tar_gz(&[("tool", b"x")]);
        let h512: String = sha2::Sha512::digest(&archive)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut reg = FakeRegistry::default();
        reg.releases.insert(
            "o/tool@latest".into(),
            release("v1", &["t.tar.gz", "t.tar.gz.sha512"]),
        );
        reg.files.insert("mem://t.tar.gz".into(), archive);
        reg.files.insert(
            "mem://t.tar.gz.sha512".into(),
            format!("{h512}  t.tar.gz\n").into_bytes(),
        );
        let asset = AssetSpec::One("t.tar.gz".into());
        let bins = vec!["tool".to_string()];
        let mut lines = Vec::new();
        install(
            &reg,
            &spec(&asset, &bins, t.path(), t.path(), None),
            &mut |l| lines.push(l.to_string()),
        )
        .unwrap();
        assert!(
            lines.iter().any(|l| l.starts_with("sha512 verified")),
            "{lines:?}"
        );
        // a wrong sha512 fails
        reg.files.insert(
            "mem://t.tar.gz.sha512".into(),
            format!("{}  t.tar.gz\n", "0".repeat(128)).into_bytes(),
        );
        assert!(
            install(
                &reg,
                &spec(&asset, &bins, t.path(), t.path(), None),
                &mut |_| {}
            )
            .is_err()
        );
    }

    #[test]
    fn require_checksum_refuses_unverifiable_assets() {
        let t = tempfile::tempdir().unwrap();
        let mut reg = FakeRegistry::default();
        reg.releases
            .insert("o/tool@latest".into(), release("v1", &["t.tar.gz"]));
        reg.files
            .insert("mem://t.tar.gz".into(), tar_gz(&[("tool", b"x")]));
        let asset = AssetSpec::One("t.tar.gz".into());
        let bins = vec!["tool".to_string()];
        let mut sp = spec(&asset, &bins, t.path(), t.path(), None);
        sp.require_checksum = true;
        let e = install(&reg, &sp, &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("checksums are required"), "{e}");
        // and the work dir is cleaned up, leaving no temp files
        let left: Vec<_> = std::fs::read_dir(t.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert!(
            left.iter().all(|n| !n.to_string_lossy().starts_with("gh-")),
            "{left:?}"
        );
    }

    #[test]
    fn bin_names_validated() {
        for ok in ["rg", "tool-x", "a.b"] {
            assert!(valid_bin_name(ok), "{ok}");
        }
        for bad in [
            "", "../x", "a/b", "a\\b", ".hidden", "..", "-x", "a\nb", "sudo", "su", "doas",
        ] {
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
