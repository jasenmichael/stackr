//! Platform detection (`linux-x86_64`, `macos-aarch64`, …).

use std::fmt;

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
    /// (`stackr-cli-<arch>-linux|darwin.tar.gz`). Build triples stay musl / apple-darwin.
    pub fn release_target(&self) -> String {
        match self.os {
            "macos" => format!("{}-darwin", self.arch),
            _ => format!("{}-linux", self.arch),
        }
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
        assert_eq!(p.release_target(), "x86_64-linux");
    }
}
