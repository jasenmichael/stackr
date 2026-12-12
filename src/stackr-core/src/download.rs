//! Content-addressed download cache.
//!
//! Blobs are keyed by their SHA-256, never by a URL basename. URL/package lookup
//! records live in a separate per-key index. Recipe-checksummed artifacts may use
//! `shared/`; artifacts without a recipe checksum stay in the per-user local cache.

use crate::error::{Error, IoContext, Result};
use crate::github::{Algo, Checksum};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Default maximum size of one cached blob (10 GiB).
pub const DEFAULT_MAX_BLOB_BYTES: u64 = 10 * 1024 * 1024 * 1024;
const MAX_INDEX_BYTES: u64 = 64 * 1024;
const MAX_REDIRECTS: usize = 10;

/// Content-addressed cache configuration.
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Cache root. Local blobs are directly below it; trusted shared blobs use
    /// `<root>/shared`.
    pub root: PathBuf,
    /// Maximum bytes accepted for one blob. `None` disables the per-blob cap.
    pub max_blob_bytes: Option<u64>,
}

impl CacheConfig {
    /// Resolve `STACKR_CACHE_DIR`, then the XDG cache directory, then
    /// `~/.cache/stackr`. `STACKR_CACHE_MAX_BYTES=none` disables the blob cap.
    pub fn from_env() -> Result<Self> {
        let env_root = std::env::var_os("STACKR_CACHE_DIR").filter(|v| !v.is_empty());
        let root = resolve_cache_root(
            env_root.as_deref(),
            dirs::cache_dir().as_deref(),
            crate::dirs::home_dir().as_deref(),
        );
        let max_blob_bytes = match std::env::var("STACKR_CACHE_MAX_BYTES") {
            Ok(value) => parse_size_cap(&value)?,
            Err(std::env::VarError::NotPresent) => Some(DEFAULT_MAX_BLOB_BYTES),
            Err(e) => {
                return Err(Error::Other(format!("invalid STACKR_CACHE_MAX_BYTES: {e}")));
            }
        };
        Ok(CacheConfig {
            root,
            max_blob_bytes,
        })
    }
}

fn resolve_cache_root(
    env_root: Option<&std::ffi::OsStr>,
    xdg_cache: Option<&Path>,
    home: Option<&Path>,
) -> PathBuf {
    if let Some(root) = env_root {
        return PathBuf::from(root);
    }
    if let Some(root) = xdg_cache {
        return root.join("stackr");
    }
    home.map(|h| h.join(".cache").join("stackr"))
        .unwrap_or_else(|| PathBuf::from(".cache/stackr"))
}

fn parse_size_cap(value: &str) -> Result<Option<u64>> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("unlimited") {
        return Ok(None);
    }
    let (number, multiplier) = [
        ("gib", 1024_u64.pow(3)),
        ("mib", 1024_u64.pow(2)),
        ("kib", 1024_u64),
        ("gb", 1_000_000_000),
        ("mb", 1_000_000),
        ("kb", 1_000),
        ("b", 1),
    ]
    .into_iter()
    .find_map(|(suffix, multiplier)| {
        value
            .to_ascii_lowercase()
            .strip_suffix(suffix)
            .map(|number| (number.trim().to_string(), multiplier))
    })
    .unwrap_or_else(|| (value.to_string(), 1));
    let number = number.parse::<u64>().map_err(|_| {
        Error::Other(format!(
            "STACKR_CACHE_MAX_BYTES must be bytes, KiB, MiB, GiB, or 'none' (got '{value}')"
        ))
    })?;
    number
        .checked_mul(multiplier)
        .map(Some)
        .ok_or_else(|| Error::Other("STACKR_CACHE_MAX_BYTES is too large".into()))
}

/// ABI tuple included in every source-to-digest mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAbi {
    pub os: String,
    pub arch: String,
    pub abi: String,
}

impl HostAbi {
    fn current() -> Self {
        HostAbi {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            abi: target_abi().into(),
        }
    }
}

#[cfg(target_env = "gnu")]
fn target_abi() -> &'static str {
    "gnu"
}
#[cfg(target_env = "musl")]
fn target_abi() -> &'static str {
    "musl"
}
#[cfg(target_env = "msvc")]
fn target_abi() -> &'static str {
    "msvc"
}
#[cfg(target_env = "sgx")]
fn target_abi() -> &'static str {
    "sgx"
}
#[cfg(not(any(
    target_env = "gnu",
    target_env = "musl",
    target_env = "msvc",
    target_env = "sgx"
)))]
fn target_abi() -> &'static str {
    "native"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct IndexEntry {
    source: String,
    host_abi: HostAbi,
    digest: String,
    size: u64,
    file_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recipe_checksum: Option<String>,
}

/// A verified cache artifact.
#[derive(Debug, Clone)]
pub struct CachedArtifact {
    pub path: PathBuf,
    pub digest: String,
    pub size: u64,
    pub file_name: String,
    pub shared: bool,
}

/// Content-addressed cache.
#[derive(Debug, Clone)]
pub struct Cache {
    config: CacheConfig,
    host_abi: HostAbi,
}

impl Cache {
    pub fn new(config: CacheConfig) -> Self {
        Cache {
            config,
            host_abi: HostAbi::current(),
        }
    }

    pub fn from_env() -> Result<Self> {
        Ok(Self::new(CacheConfig::from_env()?))
    }

    /// Fetch an HTTP(S) URL. Public HTTP is refused; loopback HTTP remains
    /// available for local registries and tests. Redirects from HTTPS must stay HTTPS.
    pub fn fetch_http(
        &self,
        url: &str,
        expected: Option<&Checksum>,
        force: bool,
    ) -> Result<CachedArtifact> {
        if url.trim().is_empty() {
            return Err(Error::Other("download url is empty".into()));
        }
        validate_download_url(url).map_err(Error::Other)?;
        self.fetch_with(&format!("url:{url}"), expected, force, |out| {
            download_http(url, out)
        })
    }

    /// Resolve a source key to a verified blob, downloading it on a miss.
    ///
    /// `fetch` writes the body and returns its safe display filename. A recipe
    /// checksum is the admission ticket for `shared/`; without one only the local
    /// cache is read or written.
    pub fn fetch_with<F>(
        &self,
        source: &str,
        expected: Option<&Checksum>,
        force: bool,
        fetch: F,
    ) -> Result<CachedArtifact>
    where
        F: FnOnce(&mut dyn Write) -> Result<String>,
    {
        self.fetch_with_policy(source, expected, force, expected.is_some(), fetch)
    }

    /// Fetch with checksum verification while keeping the artifact local-only.
    /// Use this when the checksum came from the same mutable upstream response,
    /// rather than from the recipe.
    pub fn fetch_local_with<F>(
        &self,
        source: &str,
        expected: Option<&Checksum>,
        force: bool,
        fetch: F,
    ) -> Result<CachedArtifact>
    where
        F: FnOnce(&mut dyn Write) -> Result<String>,
    {
        self.fetch_with_policy(source, expected, force, false, fetch)
    }

    fn fetch_with_policy<F>(
        &self,
        source: &str,
        expected: Option<&Checksum>,
        force: bool,
        admit_shared: bool,
        fetch: F,
    ) -> Result<CachedArtifact>
    where
        F: FnOnce(&mut dyn Write) -> Result<String>,
    {
        if source.is_empty() {
            return Err(Error::Other("cache source key is empty".into()));
        }
        if !force {
            if admit_shared
                && let Some(hit) = self.lookup(&self.shared_root(), source, expected, true)?
            {
                return Ok(hit);
            }
            if let Some(hit) = self.lookup(&self.config.root, source, expected, false)? {
                return Ok(hit);
            }
        }

        let (scope, shared, mut file, temp) = if admit_shared {
            match self.create_staging(&self.shared_root()) {
                Ok((file, temp)) => (self.shared_root(), true, file, temp),
                Err(e) if read_only_error(&e) => {
                    let (file, temp) = self.create_local_staging(source)?;
                    (self.config.root.clone(), false, file, temp)
                }
                Err(e) => return Err(e),
            }
        } else {
            let (file, temp) = self.create_local_staging(source)?;
            (self.config.root.clone(), false, file, temp)
        };

        let mut writer = HashingWriter::new(&mut file, self.config.max_blob_bytes);
        let file_name = match fetch(&mut writer) {
            Ok(file_name) => file_name,
            Err(e) => {
                drop(writer);
                drop(file);
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
        };
        if let Err(e) = writer.flush().at(&temp) {
            drop(writer);
            drop(file);
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        let hashes = writer.finish();
        if let Err(e) = file.sync_all().at(&temp) {
            drop(file);
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        drop(file);

        if let Some(want) = expected
            && !checksum_matches(&hashes, want)
        {
            let _ = fs::remove_file(&temp);
            return Err(checksum_mismatch(&temp, want, &hashes));
        }

        if let Err(e) = validate_file_name(&file_name) {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        let digest = hashes.sha256.clone();
        let blob = blob_path(&scope, &digest)?;
        if let Some(parent) = blob.parent()
            && let Err(e) = fs::create_dir_all(parent).at(parent)
        {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        match verify_blob(&blob, &digest, hashes.size) {
            Ok(true) => {
                let _ = fs::remove_file(&temp);
            }
            Ok(false) => crate::fsutil::persist(&temp, &blob)?,
            Err(e) => {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
        }

        let entry = IndexEntry {
            source: source.into(),
            host_abi: self.host_abi.clone(),
            digest: digest.clone(),
            size: hashes.size,
            file_name: file_name.clone(),
            recipe_checksum: expected.map(checksum_string),
        };
        self.write_index(&scope, source, &entry)?;
        Ok(CachedArtifact {
            path: blob,
            digest,
            size: hashes.size,
            file_name,
            shared,
        })
    }

    fn shared_root(&self) -> PathBuf {
        self.config.root.join("shared")
    }

    fn create_local_staging(&self, source: &str) -> Result<(File, PathBuf)> {
        self.create_staging(&self.config.root).map_err(|e| {
            Error::Other(format!(
                "cache miss for '{source}' and local cache {} is not writable: {e}",
                self.config.root.display()
            ))
        })
    }

    fn create_staging(&self, scope: &Path) -> Result<(File, PathBuf)> {
        let (file, path) = crate::fsutil::unique_temp_file(scope, "download")?;
        set_private_file(&path)?;
        Ok((file, path))
    }

    fn lookup(
        &self,
        scope: &Path,
        source: &str,
        expected: Option<&Checksum>,
        shared: bool,
    ) -> Result<Option<CachedArtifact>> {
        let index = index_path(scope, source, &self.host_abi)?;
        let metadata = match fs::symlink_metadata(&index) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Error::io(&index, e)),
        };
        if !metadata.file_type().is_file() {
            return Err(Error::Other(format!(
                "cache index {} is not a regular file",
                index.display()
            )));
        }
        if metadata.len() > MAX_INDEX_BYTES {
            return Err(Error::Other(format!(
                "cache index {} exceeds {MAX_INDEX_BYTES} bytes",
                index.display()
            )));
        }
        let bytes = fs::read(&index).at(&index)?;
        let entry: IndexEntry = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Other(format!("invalid cache index {}: {e}", index.display())))?;
        if entry.source != source || entry.host_abi != self.host_abi {
            return Err(Error::Other(format!(
                "cache index key mismatch at {}",
                index.display()
            )));
        }
        validate_digest(&entry.digest)?;
        validate_file_name(&entry.file_name)?;
        let blob = blob_path(scope, &entry.digest)?;
        let metadata = match fs::symlink_metadata(&blob) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Error::io(&blob, e)),
        };
        if !metadata.file_type().is_file() {
            return Err(Error::Other(format!(
                "cache blob {} is not a regular file",
                blob.display()
            )));
        }
        let hashes = hash_file(&blob, self.config.max_blob_bytes)?;
        if hashes.sha256 != entry.digest || hashes.size != entry.size {
            return Err(Error::Other(format!(
                "cache blob was tampered: {} expected sha256 {}, got {}",
                blob.display(),
                entry.digest,
                hashes.sha256
            )));
        }
        if let Some(want) = expected
            && !checksum_matches(&hashes, want)
        {
            return Ok(None);
        }
        Ok(Some(CachedArtifact {
            path: blob,
            digest: entry.digest,
            size: entry.size,
            file_name: entry.file_name,
            shared,
        }))
    }

    fn write_index(&self, scope: &Path, source: &str, entry: &IndexEntry) -> Result<()> {
        let index = index_path(scope, source, &self.host_abi)?;
        let bytes = serde_json::to_vec_pretty(entry)
            .map_err(|e| Error::Other(format!("serialize cache index: {e}")))?;
        write_private_atomic(&index, &bytes)
    }
}

fn read_only_error(error: &Error) -> bool {
    let kind = match error {
        Error::Io { source, .. } | Error::Io2(source) => source.kind(),
        _ => return false,
    };
    matches!(
        kind,
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
    )
}

fn set_private_file(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).at(path)?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn write_private_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("index");
    let (mut file, temp) = crate::fsutil::unique_temp_file(parent, name)?;
    set_private_file(&temp)?;
    let result = (|| {
        file.write_all(contents).at(&temp)?;
        file.sync_all().at(&temp)
    })();
    drop(file);
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    crate::fsutil::persist(&temp, path)
}

fn index_path(scope: &Path, source: &str, host_abi: &HostAbi) -> Result<PathBuf> {
    let key = serde_json::to_vec(&(source, host_abi))
        .map_err(|e| Error::Other(format!("serialize cache key: {e}")))?;
    let digest = hex(&sha2::Sha256::digest(&key));
    Ok(scope
        .join("index")
        .join("sha256")
        .join(&digest[..2])
        .join(format!("{digest}.json")))
}

fn blob_path(scope: &Path, digest: &str) -> Result<PathBuf> {
    validate_digest(digest)?;
    Ok(scope
        .join("blobs")
        .join("sha256")
        .join(&digest[..2])
        .join(digest))
}

fn validate_digest(digest: &str) -> Result<()> {
    if digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(Error::Other(format!(
            "invalid sha256 digest in cache index: '{digest}'"
        )))
    }
}

fn validate_file_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_control)
    {
        return Err(Error::Other(format!("unsafe download file name '{name}'")));
    }
    Ok(())
}

fn checksum_string(checksum: &Checksum) -> String {
    format!("{}:{}", checksum.algo.name(), checksum.hex)
}

fn checksum_mismatch(path: &Path, want: &Checksum, got: &Hashes) -> Error {
    let actual = match want.algo {
        Algo::Sha256 => &got.sha256,
        Algo::Sha512 => &got.sha512,
    };
    Error::Other(format!(
        "checksum mismatch for {}: expected {} {}, got {actual}",
        path.display(),
        want.algo.name(),
        want.hex
    ))
}

fn checksum_matches(hashes: &Hashes, expected: &Checksum) -> bool {
    match expected.algo {
        Algo::Sha256 => hashes.sha256 == expected.hex,
        Algo::Sha512 => hashes.sha512 == expected.hex,
    }
}

fn verify_blob(path: &Path, digest: &str, size: u64) -> Result<bool> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(Error::io(path, e)),
    };
    if !metadata.file_type().is_file() {
        return Err(Error::Other(format!(
            "cache blob {} is not a regular file",
            path.display()
        )));
    }
    let hashes = hash_file(path, None)?;
    if hashes.sha256 == digest && hashes.size == size {
        Ok(true)
    } else {
        Ok(false)
    }
}

#[derive(Debug)]
struct Hashes {
    sha256: String,
    sha512: String,
    size: u64,
}

struct HashingWriter<W> {
    inner: W,
    sha256: sha2::Sha256,
    sha512: sha2::Sha512,
    size: u64,
    max_bytes: Option<u64>,
}

impl<W> HashingWriter<W> {
    fn new(inner: W, max_bytes: Option<u64>) -> Self {
        HashingWriter {
            inner,
            sha256: sha2::Sha256::new(),
            sha512: sha2::Sha512::new(),
            size: 0,
            max_bytes,
        }
    }

    fn finish(self) -> Hashes {
        Hashes {
            sha256: hex(&self.sha256.finalize()),
            sha512: hex(&self.sha512.finalize()),
            size: self.size,
        }
    }
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let next = self
            .size
            .checked_add(buf.len() as u64)
            .ok_or_else(|| std::io::Error::other("download size overflow"))?;
        if self.max_bytes.is_some_and(|max| next > max) {
            return Err(std::io::Error::other(format!(
                "download exceeds cache blob size cap of {} bytes",
                self.max_bytes.unwrap_or_default()
            )));
        }
        let written = self.inner.write(buf)?;
        self.sha256.update(&buf[..written]);
        self.sha512.update(&buf[..written]);
        self.size += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn hash_file(path: &Path, max_bytes: Option<u64>) -> Result<Hashes> {
    let file = File::open(path).at(path)?;
    let mut reader = std::io::BufReader::new(file);
    let mut sink = HashingWriter::new(std::io::sink(), max_bytes);
    std::io::copy(&mut reader, &mut sink).at(path)?;
    Ok(sink.finish())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn final_basename(url: &url::Url) -> Result<String> {
    let name = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|name| !name.is_empty())
        .unwrap_or("download")
        .to_string();
    validate_file_name(&name)?;
    Ok(name)
}

fn is_loopback(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Validate a download URL without making a request.
pub(crate) fn validate_download_url(raw: &str) -> std::result::Result<(), String> {
    let url = url::Url::parse(raw).map_err(|e| format!("invalid download URL '{raw}': {e}"))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(format!(
            "download URL must not contain credentials: '{raw}'"
        ));
    }
    match url.scheme() {
        "https" => Ok(()),
        "http" if is_loopback(&url) => Ok(()),
        scheme => Err(format!(
            "download URL must use HTTPS (loopback HTTP is allowed), got {scheme}://"
        )),
    }
}

fn download_http(raw: &str, out: &mut dyn Write) -> Result<String> {
    let mut current =
        url::Url::parse(raw).map_err(|e| Error::Other(format!("invalid download URL: {e}")))?;
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    for redirects in 0..=MAX_REDIRECTS {
        let mut response = agent
            .get(current.as_str())
            .call()
            .map_err(|e| Error::Network(format!("download {current}: {e}")))?;
        let status = response.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if redirects == MAX_REDIRECTS {
                return Err(Error::Network(format!(
                    "download {raw}: too many redirects"
                )));
            }
            let location = response
                .headers()
                .get("location")
                .and_then(|h| h.to_str().ok())
                .ok_or_else(|| {
                    Error::Network(format!(
                        "download {current}: HTTP {status} without a Location header"
                    ))
                })?;
            let next = current.join(location).map_err(|e| {
                Error::Network(format!(
                    "download {current}: invalid redirect '{location}': {e}"
                ))
            })?;
            validate_download_url(next.as_str()).map_err(Error::Network)?;
            if current.scheme() == "https" && next.scheme() != "https" {
                return Err(Error::Network(format!(
                    "refusing HTTPS downgrade redirect: {current} -> {next}"
                )));
            }
            current = next;
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(Error::Network(format!("download {current}: HTTP {status}")));
        }
        let name = final_basename(&current)?;
        let mut body = response.body_mut().as_reader();
        std::io::copy(&mut body, out)
            .map_err(|e| Error::Network(format!("download {current}: {e}")))?;
        return Ok(name);
    }
    Err(Error::Network(format!(
        "download {raw}: too many redirects"
    )))
}

/// Ensure `url` is represented by a verified CAS blob, then materialize a
/// private copy beside the app definition for recipe compatibility.
pub fn ensure_cached(app_dir: &Path, url: &str, force: bool) -> Result<PathBuf> {
    let cache = Cache::from_env()?;
    ensure_cached_in(&cache, app_dir, url, force, None)
}

/// [`ensure_cached`] with a recipe checksum. Checksummed downloads may be
/// admitted to `shared/`; unchecksummed downloads remain local.
pub fn ensure_cached_verified(
    app_dir: &Path,
    url: &str,
    force: bool,
    expected: Option<&Checksum>,
) -> Result<PathBuf> {
    let cache = Cache::from_env()?;
    ensure_cached_in(&cache, app_dir, url, force, expected)
}

fn ensure_cached_in(
    cache: &Cache,
    app_dir: &Path,
    url: &str,
    force: bool,
    expected: Option<&Checksum>,
) -> Result<PathBuf> {
    let artifact = cache.fetch_http(url, expected, force)?;
    materialize(app_dir, &artifact)
}

fn materialize(app_dir: &Path, artifact: &CachedArtifact) -> Result<PathBuf> {
    fs::create_dir_all(app_dir).at(app_dir)?;
    let dest = app_dir.join(&artifact.file_name);
    let (mut file, temp) = crate::fsutil::unique_temp_file(app_dir, &artifact.file_name)?;
    set_private_file(&temp)?;
    let copied = (|| {
        let source = File::open(&artifact.path).at(&artifact.path)?;
        let mut source = std::io::BufReader::new(source);
        let mut writer = HashingWriter::new(&mut file, None);
        std::io::copy(&mut source, &mut writer).at(&artifact.path)?;
        writer.flush().at(&temp)?;
        let hashes = writer.finish();
        if hashes.sha256 != artifact.digest || hashes.size != artifact.size {
            return Err(Error::Other(format!(
                "cache blob was tampered while reading: {}",
                artifact.path.display()
            )));
        }
        file.sync_all().at(&temp)
    })();
    drop(file);
    if let Err(e) = copied {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    crate::fsutil::persist(&temp, &dest)?;
    Ok(dest)
}

#[cfg(test)]
mod tests;
