//! Linux host discovery and `$STACKR_DIR/cache/host.json`.

use crate::error::{Error, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Distribution facts from `/etc/os-release`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Distro {
    pub id: String,
    #[serde(default)]
    pub id_like: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codename: Option<String>,
}

/// Runtime environment around the host OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HostEnvironment {
    Bare,
    Container,
    Wsl,
    Vm,
}

/// Detection result for one package manager or provider dependency.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManagerStatus {
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable: Option<String>,
}

/// Cached host facts used by provider selection.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HostProfile {
    pub os: String,
    pub arch: String,
    pub distro: Distro,
    pub libc: String,
    pub env: HostEnvironment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_manager: Option<String>,
    #[serde(default)]
    pub managers: BTreeMap<String, ManagerStatus>,
    /// SHA-256 of machine-id, or a stable host-facts fallback. Raw machine-id is never cached.
    pub machine_key: String,
    pub scanned_at: DateTime<Utc>,
}

impl HostProfile {
    /// Whether a scanned command is available.
    pub fn manager_available(&self, id: &str) -> bool {
        self.managers.get(id).is_some_and(|status| status.available)
    }

    /// Compact human-readable host line.
    pub fn compact(&self) -> String {
        let mut parts = vec![format!("{}-{}", self.os, self.arch)];
        if !self.distro.id.is_empty() {
            parts.push(match self.distro.version_id.as_deref() {
                Some(version) => format!("{} {version}", self.distro.id),
                None => self.distro.id.clone(),
            });
        }
        parts.push(self.libc.clone());
        parts.push(match self.env {
            HostEnvironment::Bare => "bare".into(),
            HostEnvironment::Container => "container".into(),
            HostEnvironment::Wsl => "wsl".into(),
            HostEnvironment::Vm => "vm".into(),
        });
        if let Some(manager) = &self.system_manager {
            parts.push(manager.clone());
        }
        let available = self
            .managers
            .iter()
            .filter(|(_, status)| status.available)
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>();
        if !available.is_empty() {
            parts.push(available.join(","));
        }
        parts.join(" | ")
    }
}

#[derive(Debug, Clone)]
struct ScanContext {
    root: PathBuf,
    path: String,
    env: BTreeMap<String, String>,
    os: String,
    arch: String,
    now: DateTime<Utc>,
}

impl ScanContext {
    fn system() -> Self {
        Self {
            root: PathBuf::from("/"),
            path: std::env::var("PATH").unwrap_or_default(),
            env: std::env::vars().collect(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            now: Utc::now(),
        }
    }

    fn path(&self, absolute: &str) -> PathBuf {
        self.root.join(absolute.trim_start_matches('/'))
    }

    fn read(&self, absolute: &str) -> Option<String> {
        std::fs::read_to_string(self.path(absolute)).ok()
    }
}

/// Scan the current host without reading or writing the cache.
pub fn scan() -> HostProfile {
    scan_with(&ScanContext::system())
}

/// Load a matching cached profile, or rescan and securely replace it.
pub fn load_or_scan(cache_file: &Path) -> Result<HostProfile> {
    load_or_scan_with(cache_file, &ScanContext::system())
}

/// Rescan the current host and securely replace the cache.
pub fn rescan(cache_file: &Path) -> Result<HostProfile> {
    let profile = scan();
    save(cache_file, &profile)?;
    Ok(profile)
}

fn load_or_scan_with(cache_file: &Path, ctx: &ScanContext) -> Result<HostProfile> {
    let current_key = machine_key(ctx);
    if let Ok(bytes) = std::fs::read(cache_file)
        && let Ok(profile) = serde_json::from_slice::<HostProfile>(&bytes)
        && profile.machine_key == current_key
    {
        secure_mode(cache_file)?;
        return Ok(profile);
    }
    let profile = scan_with(ctx);
    save(cache_file, &profile)?;
    Ok(profile)
}

fn scan_with(ctx: &ScanContext) -> HostProfile {
    let os_release = ctx
        .read("/etc/os-release")
        .or_else(|| ctx.read("/usr/lib/os-release"))
        .unwrap_or_default();
    let distro = parse_os_release(&os_release);
    HostProfile {
        os: ctx.os.clone(),
        arch: ctx.arch.clone(),
        distro,
        libc: detect_libc(ctx),
        env: detect_environment(ctx),
        desktop: ctx
            .env
            .get("XDG_CURRENT_DESKTOP")
            .or_else(|| ctx.env.get("DESKTOP_SESSION"))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        system_manager: detect_system_manager(ctx),
        managers: detect_managers(ctx),
        machine_key: machine_key(ctx),
        scanned_at: ctx.now,
    }
}

fn parse_os_release(text: &str) -> Distro {
    let values = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            Some((key.trim(), unquote(value.trim())))
        })
        .collect::<BTreeMap<_, _>>();
    Distro {
        id: values.get("ID").cloned().unwrap_or_default(),
        id_like: values
            .get("ID_LIKE")
            .map(|value| value.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default(),
        version_id: values.get("VERSION_ID").cloned().filter(|v| !v.is_empty()),
        codename: values
            .get("VERSION_CODENAME")
            .or_else(|| values.get("UBUNTU_CODENAME"))
            .cloned()
            .filter(|v| !v.is_empty()),
    }
}

fn unquote(value: &str) -> String {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        value[1..value.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    } else {
        value.to_string()
    }
}

fn detect_libc(ctx: &ScanContext) -> String {
    if ctx.os != "linux" {
        return "unknown".into();
    }
    if ctx.path("/lib/ld-musl-x86_64.so.1").exists()
        || ctx.path("/lib/ld-musl-aarch64.so.1").exists()
        || cfg!(target_env = "musl")
    {
        "musl".into()
    } else {
        "glibc".into()
    }
}

fn detect_environment(ctx: &ScanContext) -> HostEnvironment {
    let kernel = format!(
        "{}\n{}",
        ctx.read("/proc/sys/kernel/osrelease").unwrap_or_default(),
        ctx.read("/proc/version").unwrap_or_default()
    )
    .to_ascii_lowercase();
    if kernel.contains("microsoft") || ctx.env.contains_key("WSL_DISTRO_NAME") {
        return HostEnvironment::Wsl;
    }
    if ctx.path("/.dockerenv").exists()
        || ctx.path("/run/.containerenv").exists()
        || ctx
            .env
            .get("container")
            .is_some_and(|value| !value.is_empty())
    {
        return HostEnvironment::Container;
    }
    let product = ctx
        .read("/sys/class/dmi/id/product_name")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ["kvm", "qemu", "virtualbox", "vmware", "hyper-v"]
        .iter()
        .any(|needle| product.contains(needle))
    {
        return HostEnvironment::Vm;
    }
    HostEnvironment::Bare
}

fn detect_system_manager(ctx: &ScanContext) -> Option<String> {
    if ctx.path("/run/systemd/system").is_dir() {
        Some("systemd".into())
    } else if ctx.path("/run/openrc").exists() || which("rc-service", &ctx.path).is_some() {
        Some("openrc".into())
    } else if which("runit", &ctx.path).is_some() {
        Some("runit".into())
    } else {
        None
    }
}

fn detect_managers(ctx: &ScanContext) -> BTreeMap<String, ManagerStatus> {
    [
        ("apk", "apk"),
        ("apt", "apt-get"),
        ("cargo", "cargo"),
        ("dnf", "dnf"),
        ("docker", "docker"),
        ("dpkg-deb", "dpkg-deb"),
        ("flatpak", "flatpak"),
        ("git", "git"),
        ("nix", "nix"),
        ("npm", "npm"),
        ("pacman", "pacman"),
        ("podman", "podman"),
    ]
    .into_iter()
    .map(|(id, command)| {
        let executable = which(command, &ctx.path).map(|path| path.display().to_string());
        (
            id.to_string(),
            ManagerStatus {
                available: executable.is_some(),
                executable,
            },
        )
    })
    .collect()
}

fn which(command: &str, path: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|dir| dir.join(command))
        .find(|candidate| is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

fn machine_key(ctx: &ScanContext) -> String {
    let material = [
        "/etc/machine-id",
        "/var/lib/dbus/machine-id",
        "/sys/class/dmi/id/product_uuid",
    ]
    .into_iter()
    .find_map(|path| {
        std::fs::read(ctx.path(path))
            .ok()
            .filter(|bytes| !bytes.iter().all(u8::is_ascii_whitespace))
    })
    .unwrap_or_else(|| {
        let mut fallback = Vec::new();
        fallback.extend_from_slice(ctx.os.as_bytes());
        fallback.push(0);
        fallback.extend_from_slice(ctx.arch.as_bytes());
        fallback.push(0);
        if let Some(hostname) = ctx.read("/etc/hostname") {
            fallback.extend_from_slice(hostname.trim().as_bytes());
        }
        fallback.push(0);
        if let Some(os_release) = ctx
            .read("/etc/os-release")
            .or_else(|| ctx.read("/usr/lib/os-release"))
        {
            fallback.extend_from_slice(os_release.as_bytes());
        }
        fallback
    });
    let digest = Sha256::digest(material);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn save(path: &Path, profile: &HostProfile) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::Other(format!("host cache has no parent: {}", path.display())))?;
    std::fs::create_dir_all(parent).map_err(|error| Error::io(parent, error))?;
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(".host.json.{}.{sequence}.tmp", std::process::id()));
    let mut bytes = serde_json::to_vec_pretty(profile)
        .map_err(|error| Error::Other(format!("serialize host profile: {error}")))?;
    bytes.push(b'\n');
    write_secure(&temp, &bytes)?;
    std::fs::rename(&temp, path).map_err(|error| Error::io(path, error))?;
    secure_mode(path)
}

#[cfg(unix)]
fn write_secure(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| Error::io(path, error))?;
    file.write_all(bytes)
        .map_err(|error| Error::io(path, error))?;
    file.sync_all().map_err(|error| Error::io(path, error))
}

#[cfg(not(unix))]
fn write_secure(path: &Path, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, bytes).map_err(|error| Error::io(path, error))
}

#[cfg(unix)]
fn secure_mode(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|error| Error::io(path, error))
}

#[cfg(not(unix))]
fn secure_mode(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_context(root: &Path, machine_id: &str) -> ScanContext {
        std::fs::create_dir_all(root.join("etc")).unwrap();
        std::fs::write(
            root.join("etc/os-release"),
            include_str!("../tests/fixtures/host/ubuntu-os-release"),
        )
        .unwrap();
        std::fs::write(root.join("etc/machine-id"), machine_id).unwrap();
        ScanContext {
            root: root.to_path_buf(),
            path: String::new(),
            env: BTreeMap::new(),
            os: "linux".into(),
            arch: "x86_64".into(),
            now: DateTime::parse_from_rfc3339("2026-12-11T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        }
    }

    #[test]
    fn scans_fixture_os_release_and_hashes_machine_id() {
        let temp = tempfile::tempdir().unwrap();
        let profile = scan_with(&fixture_context(temp.path(), "fixture-machine\n"));
        assert_eq!(profile.distro.id, "ubuntu");
        assert_eq!(profile.distro.id_like, ["debian"]);
        assert_eq!(profile.distro.version_id.as_deref(), Some("24.04"));
        assert_eq!(profile.distro.codename.as_deref(), Some("noble"));
        assert_eq!(profile.machine_key.len(), 64);
        assert!(!profile.machine_key.contains("fixture-machine"));
    }

    #[cfg(unix)]
    #[test]
    fn cache_is_mode_0600_and_rescans_after_machine_change() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("stackr/cache/host.json");
        let first = fixture_context(&temp.path().join("root"), "machine-one\n");
        let one = load_or_scan_with(&cache, &first).unwrap();
        assert_eq!(
            std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777,
            0o600
        );

        std::fs::write(first.root.join("etc/machine-id"), "machine-two\n").unwrap();
        let mut second = first;
        second.now = DateTime::parse_from_rfc3339("2026-12-11T13:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let two = load_or_scan_with(&cache, &second).unwrap();
        assert_ne!(one.machine_key, two.machine_key);
        assert_ne!(one.scanned_at, two.scanned_at);
    }
}
