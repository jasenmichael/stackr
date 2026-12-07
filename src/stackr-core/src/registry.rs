//! Loading every app in `apps/` and validating definitions (`stackr app validate`).

use crate::app::{App, SCHEMA_VERSION, Source};
use crate::error::{Error, Result};
use crate::graph::{self, Graph};
use crate::platform::KNOWN_PLATFORMS;
use crate::source::{self, CheckSpec};
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]*$").expect("valid regex"));

static REPO_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$").expect("valid regex"));

// Package names end up in npm/cargo/nix argv: no leading `-` (option injection).
static NPM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(@[a-z0-9][A-Za-z0-9_.-]*/)?[a-z0-9][A-Za-z0-9_.-]*$").expect("valid regex")
});
static CARGO_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_-]*$").expect("valid regex"));
// nixpkgs attribute path, e.g. `ripgrep`, `yq-go`, `python313Packages.pip`.
static NIX_ATTR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_+'-]*(\.[A-Za-z0-9_][A-Za-z0-9_+'-]*)*$")
        .expect("valid regex")
});
// Flatpak reverse-DNS id, e.g. org.gimp.GIMP
static FLATPAK_ID_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_-]*(\.[A-Za-z0-9_][A-Za-z0-9_-]*)+$").expect("valid regex")
});
// Debian package name
static APT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9+.-]*$").expect("valid regex"));

/// Whether `package` is a valid name for this source type (None = not a package source).
pub fn valid_package(source: &Source, package: &str) -> bool {
    match source {
        Source::Npm { .. } => NPM_RE.is_match(package),
        Source::Cargo { .. } => CARGO_RE.is_match(package),
        Source::Nix { .. } => NIX_ATTR_RE.is_match(package),
        Source::Apt { .. } => APT_RE.is_match(package),
        _ => true,
    }
}

pub fn valid_flatpak_id(id: &str) -> bool {
    FLATPAK_ID_RE.is_match(id)
}

pub fn valid_apt_package(package: &str) -> bool {
    APT_RE.is_match(package)
}

/// Whether `pin` can be passed to an installer: non-empty, no leading `-`, no whitespace.
pub fn valid_pin(pin: &str) -> bool {
    !pin.is_empty()
        && !pin.starts_with('-')
        && !pin.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Whether `repo` is a valid GitHub `owner/repo` (no `..` segments).
pub fn valid_repo(repo: &str) -> bool {
    REPO_RE.is_match(repo) && repo.split('/').all(|p| p != "." && p != "..")
}

/// Whether `id` is a syntactically valid app id.
pub fn valid_id(id: &str) -> bool {
    ID_RE.is_match(id)
}

/// An app file that couldn't be parsed.
#[derive(Debug, Clone, Serialize)]
pub struct BrokenApp {
    pub id: String,
    pub file: PathBuf,
    pub errors: Vec<String>,
}

/// Validation result for one app.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Validation {
    pub id: String,
    pub file: PathBuf,
    pub valid: bool,
    pub errors: Vec<String>,
    /// Non-fatal (e.g. synthesized expose links). Empty when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// All apps found in `apps/`.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    pub apps: BTreeMap<String, App>,
    pub broken: BTreeMap<String, BrokenApp>,
}

impl Registry {
    /// Load every `apps/<id>/<id>.md`.
    pub fn load(apps_dir: &Path) -> Result<Registry> {
        let mut reg = Registry::default();
        let rd = match std::fs::read_dir(apps_dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(reg),
            Err(e) => return Err(Error::io(apps_dir, e)),
        };
        let mut dirs: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| {
                !p.file_name()
                    .map(|n| n.to_string_lossy().starts_with('.'))
                    .unwrap_or(true)
            })
            .collect();
        dirs.sort();
        for dir in dirs {
            match App::load(&dir) {
                Ok(app) => {
                    reg.apps.insert(app.id.clone(), app);
                }
                Err((id, file, errors)) => {
                    reg.broken
                        .insert(id.clone(), BrokenApp { id, file, errors });
                }
            }
        }
        Ok(reg)
    }

    /// The dependency graph of parsed apps (explicit + implicit dependencies).
    pub fn graph(&self) -> Graph {
        self.apps
            .iter()
            .map(|(id, a)| (id.clone(), self.depends_of(a)))
            .collect()
    }

    /// `depends`, plus the implicit dependency of `source: nix` apps: the `nix` app
    /// when it exists (missing ones may come from the system).
    pub fn depends_of(&self, app: &App) -> Vec<String> {
        let mut d = app.def.depends.clone();
        if matches!(app.def.source, Source::Nix { .. }) {
            let x = "nix";
            let known = self.apps.contains_key(x) || self.broken.contains_key(x);
            if known && x != app.id && !d.iter().any(|e| e == x) {
                d.push(x.to_string());
            }
        }
        d
    }

    /// Look up an app, with a did-you-mean suggestion on failure.
    pub fn get(&self, id: &str) -> Result<&App> {
        self.apps.get(id).ok_or_else(|| {
            if let Some(b) = self.broken.get(id) {
                return Error::InvalidApp {
                    id: id.to_string(),
                    errors: b.errors.clone(),
                };
            }
            Error::UnknownApp {
                id: id.to_string(),
                suggestion: self.suggest(id),
            }
        })
    }

    /// Closest known id, if reasonably close.
    pub fn suggest(&self, id: &str) -> Option<String> {
        self.apps
            .keys()
            .chain(self.broken.keys())
            .map(|k| (strsim::jaro_winkler(id, k), k))
            .filter(|(s, _)| *s >= 0.75)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, k)| k.clone())
    }

    /// Validate all apps (parsed and broken).
    pub fn validate_all(&self) -> Vec<Validation> {
        let mut out: Vec<Validation> = self
            .broken
            .values()
            .map(|b| Validation {
                id: b.id.clone(),
                file: b.file.clone(),
                valid: false,
                errors: b.errors.clone(),
                warnings: vec![],
            })
            .collect();
        let g = self.graph();
        let cycle = graph::find_cycle(&g);
        for app in self.apps.values() {
            let (mut errors, warnings) = validate_app(app, self);
            if let Some(c) = &cycle
                && c.contains(&app.id)
            {
                errors.push(format!("dependency cycle: {}", c.join(" -> ")));
            }
            out.push(Validation {
                id: app.id.clone(),
                file: app.file.clone(),
                valid: errors.is_empty(),
                errors,
                warnings,
            });
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// Validation errors for a single id (empty = valid).
    pub fn errors_for(&self, id: &str) -> Vec<String> {
        self.validate_all()
            .into_iter()
            .find(|v| v.id == id)
            .map(|v| v.errors)
            .unwrap_or_else(|| vec![format!("unknown app '{id}'")])
    }
}

fn is_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

/// Semantic checks for one parsed app. Returns `(errors, warnings)`.
pub fn validate_app(app: &App, reg: &Registry) -> (Vec<String>, Vec<String>) {
    let d = &app.def;
    let mut e = Vec::new();
    let mut w = Vec::new();
    if !valid_id(&app.id) {
        e.push(format!("id '{}' must match ^[a-z0-9][a-z0-9-]*$", app.id));
    }
    if crate::app::is_reserved(&app.id) {
        e.push(format!(
            "the id '{}' is reserved (reserved: {})",
            app.id,
            crate::app::RESERVED_IDS.join(", ")
        ));
    }
    let expected = app.dir.join(format!("{}.md", app.id));
    if app.file != expected {
        e.push(format!("file must be named {}.md", app.id));
    }
    if d.schema != SCHEMA_VERSION {
        e.push(format!(
            "unsupported schema {} (expected {SCHEMA_VERSION})",
            d.schema
        ));
    }
    if d.label.trim().is_empty() {
        e.push("label must not be empty".into());
    }
    if d.description.trim().is_empty() {
        e.push("description must not be empty".into());
    }
    if let Some(pin) = &d.pin
        && !valid_pin(pin)
    {
        e.push(format!(
            "pin '{pin}' must not be empty, start with '-' or contain whitespace"
        ));
    }
    match &d.source {
        Source::Npm { package } | Source::Cargo { package, .. } | Source::Nix { package }
            if package.trim().is_empty() =>
        {
            e.push("source.package must not be empty".into())
        }
        src @ (Source::Npm { package }
        | Source::Cargo { package, .. }
        | Source::Nix { package })
            if !valid_package(src, package) =>
        {
            e.push(format!(
                "source.package '{package}' is not a valid {} package name (and must not start with '-')",
                src.kind()
            ))
        }
        Source::GithubRelease { repo, bin, .. } => {
            if !valid_repo(repo) {
                e.push(format!(
                    "source.repo '{repo}' must be owner/repo (letters, digits, '_', '.', '-')"
                ));
            }
            if bin.names().is_empty() {
                e.push("source.bin must name at least one binary".into());
            }
            for b in bin.names() {
                if !crate::github::valid_bin_name(&b) {
                    e.push(format!(
                        "source.bin '{b}' must be a plain file name (no '/', '\\', '..' or leading '.'), and not sudo/su/doas"
                    ));
                }
            }
        }
        Source::Appimage {
            url,
            bin,
            checksum,
        }
        | Source::Deb {
            url,
            bin,
            checksum,
        } => {
            let empty_url = match url {
                crate::app::AssetSpec::One(u) => u.trim().is_empty(),
                crate::app::AssetSpec::PerPlatform(m) => {
                    m.is_empty() || m.values().all(|u| u.trim().is_empty())
                }
            };
            if empty_url {
                e.push("source.url must not be empty".into());
            }
            if let Some(c) = checksum
                && let Err(err) = crate::github::parse_checksum(c)
            {
                e.push(format!("source.checksum: {err}"));
            }
            if bin.names().is_empty() {
                e.push("source.bin must name at least one binary".into());
            }
            for b in bin.names() {
                if !crate::github::valid_bin_name(&b) {
                    e.push(format!(
                        "source.bin '{b}' must be a plain file name (no '/', '\\', '..' or leading '.'), and not sudo/su/doas"
                    ));
                }
            }
        }
        Source::Flatpak {
            id,
            remote,
            branch,
            bin,
        } => {
            if !valid_flatpak_id(id) {
                e.push(format!(
                    "source.id '{id}' must look like a Flatpak id (e.g. org.gimp.GIMP)"
                ));
            }
            if let Some(r) = remote
                && r.trim().is_empty()
            {
                e.push("source.remote must not be empty when set".into());
            }
            if let Some(b) = branch
                && b.trim().is_empty()
            {
                e.push("source.branch must not be empty when set".into());
            }
            let bins = match bin {
                Some(b) => b.names(),
                None => vec![crate::source::flatpak_default_bin(id)],
            };
            if bins.is_empty() {
                e.push("source.bin must name at least one binary when set".into());
            }
            for b in bins {
                if !crate::github::valid_bin_name(&b) {
                    e.push(format!(
                        "source.bin '{b}' must be a plain file name (no '/', '\\', '..' or leading '.'), and not sudo/su/doas"
                    ));
                }
            }
        }
        Source::Apt { package } => {
            if package.trim().is_empty() || !valid_apt_package(package) {
                e.push(format!(
                    "source.package '{package}' is not a valid apt package name"
                ));
            }
            if !d.sudo {
                e.push("source type 'apt' requires sudo: true (system package)".into());
            }
        }
        Source::Repo { url, path, .. } => {
            if source::repo_clone_url(d, url).is_none() {
                e.push(
                    "source type 'repo' needs source.url or frontmatter repo: (git clone URL)"
                        .into(),
                );
            }
            if let Some(p) = path
                && p.trim().is_empty()
            {
                e.push("source.path must not be empty when set".into());
            }
        }
        _ => {}
    }
    let r = source::resolve(d);
    if d.env.iter().any(|l| l.trim().is_empty()) {
        e.push("env lines must not be empty".into());
    }
    if r.install.is_none() {
        e.push(format!(
            "install is required for source type '{}'",
            d.source.kind()
        ));
    }
    if r.uninstall.is_none() {
        e.push(format!(
            "uninstall is required for source type '{}'",
            d.source.kind()
        ));
    }
    if r.version.is_none() {
        e.push(format!(
            "version is required for source type '{}'",
            d.source.kind()
        ));
    }
    if d.exposes.is_empty() && r.version.is_none() {
        e.push("either exposes or version is required".into());
    }
    for (i, exp) in d.exposes.iter().enumerate() {
        match exp {
            crate::app::Expose::Name(name) => {
                if name.trim().is_empty() || name.contains('/') {
                    e.push(format!(
                        "exposes[{i}]: bare entries must be bare command names"
                    ));
                }
            }
            crate::app::Expose::Item(item) => {
                if item.kind.is_path() {
                    if item.service.is_some() {
                        e.push(format!(
                            "exposes[{i}]: kind '{}' must not set service: (PATH kinds use name:)",
                            item.kind.as_str()
                        ));
                    }
                    match item.name.as_deref() {
                        None | Some("") => e.push(format!(
                            "exposes[{i}]: kind '{}' needs a name (PATH command)",
                            item.kind.as_str()
                        )),
                        Some(name) if name.contains('/') => {
                            e.push(format!("exposes[{i}]: name must be a bare command name"))
                        }
                        _ => {}
                    }
                } else {
                    let Some(want) = item.kind.as_service_type() else {
                        continue;
                    };
                    if item.name.is_some() {
                        e.push(format!(
                            "exposes[{i}]: kind '{}' must not set name: (use service: to link services:)",
                            item.kind.as_str()
                        ));
                    }
                    match item.service.as_deref() {
                        None | Some("") => e.push(format!(
                            "exposes[{i}]: kind '{}' must set service: to link a services: entry",
                            item.kind.as_str()
                        )),
                        Some(id) => match d.services.iter().find(|s| s.id == id) {
                            None => e.push(format!(
                                "exposes[{i}]: service '{id}' not found in services:"
                            )),
                            Some(svc) if svc.kind != want => e.push(format!(
                                "exposes[{i}]: service '{id}' has type {}, expected {}",
                                svc.kind.as_str(),
                                want.as_str()
                            )),
                            Some(svc) if svc.start.trim().is_empty() => e.push(format!(
                                "exposes[{i}]: linked service '{id}' has empty start"
                            )),
                            _ => {}
                        },
                    }
                    if item.synthesized {
                        w.push(format!(
                            "services '{}' isn't declared in exposes; add `{{ kind: {}, service: {} }}`",
                            item.service.as_deref().unwrap_or("?"),
                            item.kind.as_str(),
                            item.service.as_deref().unwrap_or("?"),
                        ));
                    }
                }
            }
        }
    }
    {
        let mut seen = std::collections::BTreeSet::new();
        for svc in &d.services {
            if !valid_id(&svc.id) {
                e.push(format!(
                    "services id '{}' must match ^[a-z0-9][a-z0-9-]*$",
                    svc.id
                ));
            }
            if !seen.insert(svc.id.clone()) {
                e.push(format!("duplicate services id '{}'", svc.id));
            }
            if svc.start.trim().is_empty() {
                e.push(format!("services '{}' start must not be empty", svc.id));
            }
            let linked = d.exposes.iter().any(|exp| match exp {
                crate::app::Expose::Item(item) => item.service.as_deref() == Some(svc.id.as_str()),
                crate::app::Expose::Name(_) => false,
            });
            if !linked {
                e.push(format!(
                    "services '{}' must be linked from exposes (kind matching type {})",
                    svc.id,
                    svc.kind.as_str()
                ));
            }
        }
    }
    if let Some(re) = &d.version_regex {
        match Regex::new(re) {
            Ok(r) if r.captures_len() < 2 => {
                e.push("version_regex must contain a capture group".into())
            }
            Ok(_) => {}
            Err(err) => e.push(format!("version_regex does not compile: {err}")),
        }
    }
    if let Some(c) = &r.check {
        match c {
            CheckSpec::Github(x) if !valid_repo(x) => {
                e.push(format!("check 'github:{x}' must be github:owner/repo"))
            }
            CheckSpec::Npm(x) | CheckSpec::Crates(x) | CheckSpec::Nixhub(x) if x.is_empty() => {
                e.push("check shorthand needs a package name".into())
            }
            _ => {}
        }
    }
    if let Some(t) = &d.timeout
        && let Err(err) = crate::settings::parse_duration(t)
    {
        e.push(format!("timeout: {err}"));
    }
    for dep in &d.depends {
        if dep == &app.id {
            e.push("an app cannot depend on itself".into());
        } else if !reg.apps.contains_key(dep) && !reg.broken.contains_key(dep) {
            e.push(format!("depends on unknown app '{dep}'"));
        }
    }
    for p in &d.platforms {
        if !KNOWN_PLATFORMS.contains(&p.as_str()) {
            e.push(format!(
                "unknown platform '{p}' (known: {})",
                KNOWN_PLATFORMS.join(", ")
            ));
        }
    }
    for doc in &d.docs {
        if !is_url(doc) && !app.dir.join(doc).exists() {
            e.push(format!("docs path '{doc}' does not exist in the app dir"));
        }
    }
    for (k, v) in [("repo", &d.repo), ("website", &d.website)] {
        if let Some(v) = v
            && !is_url(v)
        {
            e.push(format!("{k} must be an http(s) URL"));
        }
    }
    (e, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_app(root: &Path, id: &str, fm: &str) {
        let d = root.join(id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{id}.md")), format!("---\n{fm}---\nbody\n")).unwrap();
    }

    const OK: &str = "schema: 1\nlabel: A\nenabled: false\ndescription: d\nexposes: [a]\nsource: { type: script }\nversion: a --version\ninstall: i\nuninstall: u\n";

    #[test]
    fn loads_and_validates() {
        let t = tempfile::tempdir().unwrap();
        write_app(t.path(), "a", OK);
        write_app(
            t.path(),
            "b",
            &format!("{OK}depends: [a, nope]\n").replace("exposes: [a]", "exposes: [b]"),
        );
        write_app(t.path(), "c", "schema: 1\n");
        write_app(t.path(), "Bad_Id", OK);
        let reg = Registry::load(t.path()).unwrap();
        let v = reg.validate_all();
        let get = |id: &str| v.iter().find(|x| x.id == id).unwrap().clone();
        assert!(get("a").valid, "{:?}", get("a"));
        assert!(
            get("b")
                .errors
                .iter()
                .any(|e| e.contains("unknown app 'nope'"))
        );
        assert!(!get("c").valid);
        assert!(
            get("Bad_Id")
                .errors
                .iter()
                .any(|e| e.contains("must match"))
        );
    }

    #[test]
    fn repo_needs_url_or_frontmatter_repo() {
        let t = tempfile::tempdir().unwrap();
        write_app(
            t.path(),
            "r",
            "schema: 1\nlabel: R\nenabled: false\ndescription: d\nsource: { type: repo }\nexposes: [r]\n",
        );
        let reg = Registry::load(t.path()).unwrap();
        let errs = reg.errors_for("r");
        assert!(
            errs.iter()
                .any(|e| e.contains("source.url") || e.contains("repo:")),
            "{errs:?}"
        );
        write_app(
            t.path(),
            "ok",
            "schema: 1\nlabel: Ok\nenabled: false\ndescription: d\nrepo: https://github.com/a/b\nsource: { type: repo }\nexposes: [ok]\n",
        );
        let reg = Registry::load(t.path()).unwrap();
        assert!(
            reg.errors_for("ok").is_empty(),
            "{:?}",
            reg.errors_for("ok")
        );
    }

    #[test]
    fn script_requires_commands_and_regex_group() {
        let t = tempfile::tempdir().unwrap();
        write_app(
            t.path(),
            "s",
            "schema: 1\nlabel: S\nenabled: false\ndescription: d\nsource: { type: script }\nversion_regex: 'v\\d+'\n",
        );
        let reg = Registry::load(t.path()).unwrap();
        let errs = reg.errors_for("s");
        for needle in [
            "install is required",
            "uninstall is required",
            "version is required",
            "capture group",
        ] {
            assert!(
                errs.iter().any(|e| e.contains(needle)),
                "{needle}: {errs:?}"
            );
        }
    }

    #[test]
    fn package_names_and_pins_validated() {
        let npm = Source::Npm {
            package: String::new(),
        };
        let cargo = Source::Cargo {
            package: String::new(),
            locked: true,
        };
        let nix = Source::Nix {
            package: String::new(),
        };
        for ok in [
            "pnpm",
            "@openai/codex",
            "@anthropic-ai/claude-code",
            "opencode-ai",
            "a.b_c",
        ] {
            assert!(valid_package(&npm, ok), "{ok}");
        }
        for bad in [
            "-g",
            "--prefix=/x",
            "@x/-y",
            "a b",
            "a;b",
            "../x",
            "@/x",
            "",
            "x/y",
        ] {
            assert!(!valid_package(&npm, bad), "{bad}");
        }
        for ok in ["ripgrep", "cargo-edit", "tree_sitter"] {
            assert!(valid_package(&cargo, ok), "{ok}");
        }
        for bad in ["-x", "--git", "a.b", "a b", ""] {
            assert!(!valid_package(&cargo, bad), "{bad}");
        }
        for ok in [
            "yq-go",
            "python313",
            "python313Packages.pip",
            "gtk+3",
            "nodePackages.pnpm",
        ] {
            assert!(valid_package(&nix, ok), "{ok}");
        }
        for bad in ["-x", "a b", "a..b", ".a", "a.", "a/b", "a;b", ""] {
            assert!(!valid_package(&nix, bad), "{bad}");
        }
        for ok in ["14.1.0", "v1.2.3", "^1.2", "latest"] {
            assert!(valid_pin(ok), "{ok}");
        }
        for bad in ["", "-1", "--force", "1.0 --x", "1\n2"] {
            assert!(!valid_pin(bad), "{bad:?}");
        }
        let t = tempfile::tempdir().unwrap();
        write_app(
            t.path(),
            "n",
            "schema: 1\nlabel: N\nenabled: false\ndescription: d\nexposes: [\"n\"]\nsource: { type: npm, package: \"--prefix=/tmp\" }\npin: \"-x\"\n",
        );
        let errs = Registry::load(t.path()).unwrap().errors_for("n");
        assert!(
            errs.iter().any(|e| e.contains("not a valid npm package")),
            "{errs:?}"
        );
        assert!(errs.iter().any(|e| e.contains("pin '-x'")), "{errs:?}");
    }

    #[test]
    fn github_release_bin_must_be_plain_name() {
        let t = tempfile::tempdir().unwrap();
        write_app(
            t.path(),
            "g",
            "schema: 1\nlabel: G\nenabled: false\ndescription: d\nexposes: [g]\nsource: { type: github-release, repo: o/r, asset: \"*.tgz\", bin: \"../x\" }\n",
        );
        let reg = Registry::load(t.path()).unwrap();
        assert!(
            reg.errors_for("g")
                .iter()
                .any(|e| e.contains("plain file name")),
            "{:?}",
            reg.errors_for("g")
        );
    }

    #[test]
    fn repo_strings_validated() {
        for ok in ["o/r", "owner-name/repo.name", "a_b/c.d"] {
            assert!(valid_repo(ok), "{ok}");
        }
        for bad in ["o", "o/r/x", "../r", "o/..", "o/r?x=1", "o r/x", "/r", "o/"] {
            assert!(!valid_repo(bad), "{bad}");
        }
        let t = tempfile::tempdir().unwrap();
        write_app(
            t.path(),
            "g",
            "schema: 1\nlabel: G\nenabled: false\ndescription: d\nexposes: [g]\nsource: { type: github-release, repo: \"o/r/../../x\", asset: \"*.tgz\", bin: g }\ncheck: \"github:o/r?x\"\n",
        );
        let reg = Registry::load(t.path()).unwrap();
        let errs = reg.errors_for("g");
        assert!(errs.iter().any(|e| e.contains("source.repo")), "{errs:?}");
        assert!(
            errs.iter().any(|e| e.contains("check 'github:")),
            "{errs:?}"
        );
    }

    #[test]
    fn cycles_are_invalid() {
        let t = tempfile::tempdir().unwrap();
        write_app(t.path(), "a", &format!("{OK}depends: [b]\n"));
        write_app(t.path(), "b", &format!("{OK}depends: [a]\n"));
        let reg = Registry::load(t.path()).unwrap();
        assert!(reg.errors_for("a").iter().any(|e| e.contains("cycle")));
    }

    #[test]
    fn reserved_id_and_suggestion() {
        let t = tempfile::tempdir().unwrap();
        write_app(t.path(), "stackr", OK);
        write_app(t.path(), "ripgrep", OK);
        let reg = Registry::load(t.path()).unwrap();
        assert!(
            reg.errors_for("stackr")
                .iter()
                .any(|e| e.contains("reserved"))
        );
        assert_eq!(reg.suggest("ripgre"), Some("ripgrep".into()));
        match reg.get("ripgrp") {
            Err(Error::UnknownApp { suggestion, .. }) => {
                assert_eq!(suggestion.as_deref(), Some("ripgrep"))
            }
            other => panic!("{other:?}"),
        }
    }
}
