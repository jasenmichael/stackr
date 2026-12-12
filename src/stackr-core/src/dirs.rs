//! Resolving `STACKR_DIR` (§2.2) and `~` / `$HOME` expansion.

use std::path::{Path, PathBuf};

/// Inputs for [`resolve_stackr_dir`]; kept explicit so precedence is unit-testable.
#[derive(Debug, Default, Clone)]
pub struct DirInputs {
    /// `--dir` flag.
    pub flag: Option<String>,
    /// `STACKR_DIR` environment variable.
    pub env: Option<String>,
    /// Contents of a `.env` file next to the canonicalized executable, if any.
    pub exe_dotenv: Option<String>,
    /// The user's home directory.
    pub home: Option<PathBuf>,
}

impl DirInputs {
    /// Gather inputs from the real process environment.
    pub fn from_env(flag: Option<String>) -> Self {
        let exe_dotenv = std::env::current_exe()
            .ok()
            .and_then(|p| p.canonicalize().ok())
            .and_then(|p| p.parent().map(|d| d.join(".env")))
            .and_then(|p| std::fs::read_to_string(p).ok());
        DirInputs {
            flag,
            env: std::env::var("STACKR_DIR").ok().filter(|s| !s.is_empty()),
            exe_dotenv,
            home: home_dir(),
        }
    }
}

/// The user's home directory (`$HOME`, falling back to the platform lookup).
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
}

/// Resolve the stackr directory: flag > env > exe `.env` > `~/.stackr`.
pub fn resolve_stackr_dir(inputs: &DirInputs) -> PathBuf {
    let home = inputs.home.as_deref();
    if let Some(f) = inputs.flag.as_deref().filter(|s| !s.is_empty()) {
        return expand_home(f, home);
    }
    if let Some(e) = inputs.env.as_deref().filter(|s| !s.is_empty()) {
        return expand_home(e, home);
    }
    if let Some(v) = inputs.exe_dotenv.as_deref().and_then(parse_dotenv_dir) {
        return expand_home(&v, home);
    }
    match home {
        Some(h) => h.join(".stackr"),
        None => PathBuf::from(".stackr"),
    }
}

/// Extract `STACKR_DIR=` from `.env` contents (supports `export`, quotes and comments).
pub fn parse_dotenv_dir(contents: &str) -> Option<String> {
    for line in contents.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
        if let Some(v) = line.strip_prefix("STACKR_DIR=") {
            let v = v.trim();
            let v = if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
                || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
            {
                &v[1..v.len() - 1]
            } else {
                // strip trailing comment on unquoted values
                v.split(" #").next().unwrap_or(v).trim()
            };
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Expand a leading `~`, `$HOME` or `${HOME}`.
pub fn expand_home(s: &str, home: Option<&Path>) -> PathBuf {
    let Some(h) = home else {
        return PathBuf::from(s);
    };
    for prefix in ["~", "$HOME", "${HOME}"] {
        if s == prefix {
            return h.to_path_buf();
        }
        if let Some(rest) = s.strip_prefix(prefix)
            && let Some(rest) = rest.strip_prefix('/')
        {
            return h.join(rest);
        }
    }
    PathBuf::from(s)
}

/// All paths inside a stackr directory (§2).
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Layout { root: root.into() }
    }
    pub fn settings(&self) -> PathBuf {
        self.root.join("stackr.yml")
    }
    pub fn apps(&self) -> PathBuf {
        self.root.join("apps")
    }
    pub fn app_dir(&self, id: &str) -> PathBuf {
        self.apps().join(id)
    }
    pub fn app_file(&self, id: &str) -> PathBuf {
        self.app_dir(id).join(format!("{id}.md"))
    }
    pub fn core_version(&self) -> PathBuf {
        self.root.join(".core-version")
    }
    pub fn state(&self) -> PathBuf {
        self.root.join("state.json")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn host_cache(&self) -> PathBuf {
        self.cache().join("host.json")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn lock(&self) -> PathBuf {
        self.root.join(".lock")
    }
    /// Per-app user settings (`config/apps/<id>.yml`).
    pub fn app_user_config(&self, id: &str) -> PathBuf {
        self.root
            .join("config")
            .join("apps")
            .join(format!("{id}.yml"))
    }
    /// Directory for package runtime files (pids, status).
    pub fn run(&self) -> PathBuf {
        self.root.join("run")
    }
    /// Host-only service folder (`services/<id>/`).
    pub fn service_dir(&self, id: &str) -> PathBuf {
        self.root.join("services").join(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Option<PathBuf> {
        Some(PathBuf::from("/home/u"))
    }

    #[test]
    fn precedence_flag_env_dotenv_default() {
        let mut i = DirInputs {
            flag: Some("/f".into()),
            env: Some("/e".into()),
            exe_dotenv: Some("STACKR_DIR=/d\n".into()),
            home: home(),
        };
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/f"));
        i.flag = None;
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/e"));
        i.env = None;
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/d"));
        i.exe_dotenv = Some("OTHER=1\n".into());
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/home/u/.stackr"));
        i.exe_dotenv = None;
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/home/u/.stackr"));
    }

    #[test]
    fn empty_values_are_ignored() {
        let i = DirInputs {
            flag: Some(String::new()),
            env: Some(String::new()),
            exe_dotenv: Some("STACKR_DIR=\n".into()),
            home: home(),
        };
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/home/u/.stackr"));
    }

    #[test]
    fn tilde_and_home_expansion() {
        let h = PathBuf::from("/home/u");
        assert_eq!(expand_home("~", Some(&h)), h);
        assert_eq!(expand_home("~/x", Some(&h)), PathBuf::from("/home/u/x"));
        assert_eq!(expand_home("$HOME/x", Some(&h)), PathBuf::from("/home/u/x"));
        assert_eq!(
            expand_home("${HOME}/x/y", Some(&h)),
            PathBuf::from("/home/u/x/y")
        );
        assert_eq!(expand_home("/abs", Some(&h)), PathBuf::from("/abs"));
        assert_eq!(expand_home("~other/x", Some(&h)), PathBuf::from("~other/x"));
        assert_eq!(expand_home("$HOMEX/x", Some(&h)), PathBuf::from("$HOMEX/x"));
    }

    #[test]
    fn dotenv_parsing() {
        assert_eq!(parse_dotenv_dir("STACKR_DIR=~/s"), Some("~/s".into()));
        assert_eq!(
            parse_dotenv_dir("export STACKR_DIR=\"$HOME/s t\""),
            Some("$HOME/s t".into())
        );
        assert_eq!(parse_dotenv_dir("STACKR_DIR='/a'"), Some("/a".into()));
        assert_eq!(
            parse_dotenv_dir("# STACKR_DIR=/no\nSTACKR_DIR=/yes # c"),
            Some("/yes".into())
        );
        assert_eq!(parse_dotenv_dir("FOO=1"), None);
    }

    #[test]
    fn env_dotenv_value_is_expanded() {
        let i = DirInputs {
            exe_dotenv: Some("STACKR_DIR=~/portable".into()),
            home: home(),
            ..Default::default()
        };
        assert_eq!(resolve_stackr_dir(&i), PathBuf::from("/home/u/portable"));
    }
}
