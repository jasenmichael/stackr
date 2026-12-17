//! Platform detection (`linux-x86_64`, `macos-aarch64`, …).

use std::fmt;

use crate::{Error, Result};

/// An OS/arch pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    /// `linux` or `macos`.
    pub os: &'static str,
    /// `x86_64` or `aarch64`.
    pub arch: &'static str,
}

impl Platform {
    /// The platform stackr is running on.
    pub fn current() -> Platform {
        let os = std::env::consts::OS;
        Platform {
            os,
            arch: std::env::consts::ARCH,
        }
    }

    /// Short platform id used in CLI release asset names
    /// (`stackr-<arch>-linux|darwin.tar.gz`). Build triples stay musl / apple-darwin;
    /// published GitHub CLI assets never include `unknown`, `musl`, or `stackr-cli-`.
    /// Unsupported OS/arch pairs are an error (never silently mapped to linux).
    pub fn release_target(&self) -> Result<String> {
        let os = match self.os {
            "linux" => "linux",
            "macos" => "darwin",
            other => {
                return Err(Error::Other(format!(
                    "unsupported OS '{other}' (stackr supports linux and macos)"
                )));
            }
        };
        match self.arch {
            "x86_64" | "aarch64" => Ok(format!("{}-{os}", self.arch)),
            other => Err(Error::Other(format!(
                "unsupported CPU architecture '{other}' (stackr supports x86_64 and aarch64)"
            ))),
        }
    }

    /// Published CLI archive for this platform: `stackr-<arch>-linux|darwin.tar.gz`.
    /// Same string as `scripts/install.sh` and `src/npm/install.js`.
    pub fn cli_archive_name(&self) -> Result<String> {
        Ok(format!("stackr-{}.tar.gz", self.release_target()?))
    }

    /// Whether an app's `platforms` list allows this platform (empty = any).
    pub fn allowed_by(&self, platforms: &[String]) -> bool {
        platforms.is_empty() || platforms.iter().any(|p| *p == self.to_string())
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.os, self.arch)
    }
}

/// Platform names accepted in `platforms`.
pub const KNOWN_PLATFORMS: &[&str] = &[
    "linux-x86_64",
    "linux-aarch64",
    "macos-x86_64",
    "macos-aarch64",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed() {
        let p = Platform {
            os: "linux",
            arch: "x86_64",
        };
        assert!(p.allowed_by(&[]));
        assert!(p.allowed_by(&["linux-x86_64".into()]));
        assert!(!p.allowed_by(&["macos-aarch64".into()]));
        assert_eq!(p.release_target().unwrap(), "x86_64-linux");
    }

    /// Contract with install.sh / npm / rename-cli-archives: short names only.
    #[test]
    fn cli_archive_names_are_short_for_every_supported_platform() {
        let cases = [
            (
                "linux",
                "x86_64",
                "x86_64-linux",
                "stackr-x86_64-linux.tar.gz",
            ),
            (
                "linux",
                "aarch64",
                "aarch64-linux",
                "stackr-aarch64-linux.tar.gz",
            ),
            (
                "macos",
                "x86_64",
                "x86_64-darwin",
                "stackr-x86_64-darwin.tar.gz",
            ),
            (
                "macos",
                "aarch64",
                "aarch64-darwin",
                "stackr-aarch64-darwin.tar.gz",
            ),
        ];
        for (os, arch, target, archive) in cases {
            let p = Platform { os, arch };
            assert_eq!(p.release_target().unwrap(), target);
            assert_eq!(p.cli_archive_name().unwrap(), archive);
            assert!(
                !archive.contains("musl")
                    && !archive.contains("unknown")
                    && !archive.contains("stackr-cli"),
                "CLI archive must be short: {archive}"
            );
        }
    }

    #[test]
    fn release_target_refuses_unsupported_os_and_arch() {
        let win = Platform {
            os: "windows",
            arch: "x86_64",
        };
        let err = win.release_target().unwrap_err().to_string();
        assert!(err.contains("unsupported OS"), "{err}");
        assert!(err.contains("windows"), "{err}");

        let riscv = Platform {
            os: "linux",
            arch: "riscv64",
        };
        let err = riscv.release_target().unwrap_err().to_string();
        assert!(err.contains("unsupported CPU architecture"), "{err}");
        assert!(err.contains("riscv64"), "{err}");

        // Must not silently map non-macOS to linux.
        assert!(win.cli_archive_name().is_err());
        assert!(riscv.cli_archive_name().is_err());
    }
}
