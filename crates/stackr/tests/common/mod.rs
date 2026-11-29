//! Shared helpers for CLI integration tests. No network; fixture apps only.
#![allow(dead_code)]

use assert_cmd::Command;
use std::path::{Path, PathBuf};

pub struct Env {
    pub tmp: tempfile::TempDir,
}

impl Env {
    /// Temp HOME + STACKR_DIR with apps/ and a matching .core-version, so no core apps get copied.
    pub fn new() -> Env {
        let e = Env::bare();
        std::fs::create_dir_all(e.dir().join("apps")).unwrap();
        std::fs::write(
            e.dir().join(".core-version"),
            format!("{}\n", env!("CARGO_PKG_VERSION")),
        )
        .unwrap();
        e
    }

    /// Temp HOME without a stackr dir (first run).
    pub fn bare() -> Env {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("home")).unwrap();
        // A login shell reads ~/.bash_profile; fixture installers append PATH lines here.
        std::fs::write(tmp.path().join("home/.bash_profile"), "# test profile\n").unwrap();
        Env { tmp }
    }

    pub fn home(&self) -> PathBuf {
        self.tmp.path().join("home")
    }
    pub fn dir(&self) -> PathBuf {
        self.tmp.path().join("stackr")
    }
    pub fn bin(&self) -> PathBuf {
        self.home().join("bin")
    }

    /// `stackr` with an isolated environment.
    pub fn cmd(&self) -> Command {
        let mut c = Command::cargo_bin("stackr").unwrap();
        c.env_clear()
            .env("HOME", self.home())
            .env("SHELL", "/bin/bash")
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("STACKR_DIR", self.dir())
            .env("NO_COLOR", "1")
            .env("STACKR_GITHUB_API", "http://127.0.0.1:9/")
            .env("STACKR_NPM_REGISTRY", "http://127.0.0.1:9/")
            .env("STACKR_CRATES_API", "http://127.0.0.1:9/")
            .env("STACKR_NIXHUB_API", "http://127.0.0.1:9/")
            .env("STACKR_SKIP_GUI_INSTALL", "1");
        c
    }

    pub fn app_file(&self, id: &str) -> PathBuf {
        self.dir().join("apps").join(id).join(format!("{id}.md"))
    }

    pub fn write_app(&self, id: &str, frontmatter: &str) {
        let d = self.dir().join("apps").join(id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join(format!("{id}.md")),
            format!("---\n{frontmatter}---\n# {id}\nbody\n"),
        )
        .unwrap();
    }

    /// A script app whose install drops `cmd` into ~/bin and adds ~/bin to the profile
    /// (only takes effect in a fresh shell, which proves the PATH refresh).
    pub fn fixture_app(&self, id: &str, cmd: &str, extra: &str) {
        self.write_app(
            id,
            &format!(
                r#"schema: 1
label: {id}
enabled: false
description: fixture {id}
exposes: [{cmd}]
source: {{ type: script }}
version: {cmd} --version
install: |
  mkdir -p "$HOME/bin"
  printf '#!/bin/sh\necho "{cmd} 1.0.0"\n' > "$HOME/bin/{cmd}"
  chmod +x "$HOME/bin/{cmd}"
  grep -q 'HOME/bin' "$HOME/.bash_profile" || echo 'export PATH="$HOME/bin:$PATH"' >> "$HOME/.bash_profile"
  echo "installed {id}"
uninstall: rm -f "$HOME/bin/{cmd}"
purge: rm -rf "$HOME/.{id}-data"
{extra}"#
            ),
        );
    }

    pub fn read(&self, p: impl AsRef<Path>) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    pub fn state(&self) -> serde_json::Value {
        match std::fs::read(self.dir().join("state.json")) {
            Ok(b) => serde_json::from_slice(&b).unwrap(),
            Err(_) => serde_json::json!({"schema": 1, "apps": {}}),
        }
    }

    pub fn json(&self, args: &[&str]) -> serde_json::Value {
        let out = self.cmd().args(args).arg("--json").output().unwrap();
        assert!(
            out.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "bad json from {args:?}: {e}\n{}",
                String::from_utf8_lossy(&out.stdout)
            )
        })
    }
}
