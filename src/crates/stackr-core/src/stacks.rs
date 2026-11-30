//! External stacks (.agents/docs/spec-stacks.md §17): directories of app definitions
//! from a local path or a git repository, synced into `apps/` with the
//! core-sync machinery.

use crate::coresync::{
    self, BundledApp, CoreSyncChoices, CoreSyncEntry, CoreSyncOutcome, CoreVersionFile,
};
use crate::dirs::Layout;
use crate::error::{Error, IoContext, Result};
use crate::fsutil::write_atomic;
use crate::{Stackr, app, registry};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Reserved name of the built-in stack.
pub const CORE_STACK: &str = "core";

/// Where a stack comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Path,
    Git,
}

/// One tracked stack in `stacks.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StackRecord {
    pub source: String,
    pub kind: SourceKind,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subdir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub added_at: chrono::DateTime<chrono::Utc>,
    pub synced_at: chrono::DateTime<chrono::Utc>,
    /// Ids this stack owns.
    #[serde(default)]
    pub apps: Vec<String>,
}

/// `$STACKR_DIR/stacks.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StacksFile {
    pub schema: u32,
    #[serde(default)]
    pub stacks: BTreeMap<String, StackRecord>,
}

impl Default for StacksFile {
    fn default() -> Self {
        StacksFile {
            schema: 1,
            stacks: BTreeMap::new(),
        }
    }
}

fn stacks_path(layout: &Layout) -> PathBuf {
    layout.root.join("stacks.json")
}

impl StacksFile {
    /// Load (missing or unreadable = empty).
    pub fn load(layout: &Layout) -> StacksFile {
        std::fs::read(stacks_path(layout))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, layout: &Layout) -> Result<()> {
        let mut b = serde_json::to_vec_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        b.push(b'\n');
        write_atomic(&stacks_path(layout), &b)
    }
    /// app id -> owning stack name.
    pub fn owners(&self) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        for (name, r) in &self.stacks {
            for id in &r.apps {
                m.insert(id.clone(), name.clone());
            }
        }
        m
    }
}

/// A parsed `<src>` argument.
#[derive(Debug, Clone, PartialEq)]
pub struct StackSource {
    pub kind: SourceKind,
    /// URL, or absolute path.
    pub location: String,
    pub git_ref: Option<String>,
    pub subdir: Option<String>,
}

/// Whether `s` looks like a git URL (§17.1).
pub fn is_git_url(s: &str) -> bool {
    let scheme = ["https://", "http://", "ssh://", "git://", "file://"]
        .iter()
        .any(|p| s.starts_with(p));
    let scp = {
        // user@host:path (no slash before the colon)
        match (s.find('@'), s.find(':')) {
            (Some(a), Some(c)) => a < c && !s[..c].contains('/'),
            _ => false,
        }
    };
    let base = s.split('#').next().unwrap_or(s);
    scheme || scp || base.ends_with(".git")
}

/// Parse a source plus optional `--ref`/`--subdir` overrides.
pub fn parse_source(
    src: &str,
    git_ref: Option<&str>,
    subdir: Option<&str>,
    cwd: &Path,
) -> StackSource {
    let home = crate::dirs::home_dir();
    if is_git_url(src) {
        let (loc, frag) = match src.split_once('#') {
            Some((l, f)) => (l.to_string(), Some(f)),
            None => (src.to_string(), None),
        };
        let (mut r, mut sd) = (None, None);
        if let Some(f) = frag {
            let (a, b) = match f.split_once(':') {
                Some((a, b)) => (a, Some(b)),
                None => (f, None),
            };
            r = Some(a.to_string()).filter(|s| !s.is_empty());
            sd = b.map(str::to_string).filter(|s| !s.is_empty());
        }
        StackSource {
            kind: SourceKind::Git,
            location: loc,
            git_ref: git_ref.map(str::to_string).or(r),
            subdir: subdir.map(str::to_string).or(sd),
        }
    } else {
        let p = crate::dirs::expand_home(src, home.as_deref());
        let p = if p.is_absolute() { p } else { cwd.join(p) };
        let p = p.canonicalize().unwrap_or(p);
        StackSource {
            kind: SourceKind::Path,
            location: p.display().to_string(),
            git_ref: git_ref.map(str::to_string),
            subdir: subdir.map(str::to_string),
        }
    }
}

/// Optional `stack.yml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub default: Vec<String>,
}

/// A fetched stack, ready to preview/apply.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub name: String,
    pub source: StackSource,
    pub root: PathBuf,
    pub commit: Option<String>,
    pub manifest: Manifest,
    pub apps: Vec<BundledApp>,
    /// Non-fatal problems (insecure transport, …) for the frontend to show.
    pub warnings: Vec<String>,
}

/// Upper bound for a single git command (clone/checkout).
pub const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);

/// Git invocation with hardening: no prompts, batch-mode ssh, protocol allowlist, timeout.
fn git(
    url_for_protocols: &str,
    args: &[&str],
    cwd: Option<&Path>,
) -> std::result::Result<String, String> {
    let mut full: Vec<String> = vec![
        "-c".into(),
        "protocol.allow=never".into(),
        "-c".into(),
        "protocol.https.allow=always".into(),
        "-c".into(),
        "protocol.ssh.allow=always".into(),
        "-c".into(),
        "protocol.file.allow=always".into(),
    ];
    // http:// and git:// only when the user explicitly asked for them (warned in fetch)
    if url_for_protocols.starts_with("http://") {
        full.extend(["-c".into(), "protocol.http.allow=always".into()]);
    }
    if url_for_protocols.starts_with("git://") {
        full.extend(["-c".into(), "protocol.git.allow=always".into()]);
    }
    full.extend(args.iter().map(|a| a.to_string()));
    let mut vars = vec![("GIT_TERMINAL_PROMPT".to_string(), "0".to_string())];
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        vars.push(("GIT_SSH_COMMAND".into(), "ssh -oBatchMode=yes".into()));
    }
    let env = crate::runner::Env {
        path: std::env::var("PATH").unwrap_or_default(),
        vars,
    };
    let argv: Vec<&str> = full.iter().map(String::as_str).collect();
    let sub = args.first().copied().unwrap_or("");
    let out = crate::runner::capture("git", &argv, cwd, &env, Some(GIT_TIMEOUT))
        .map_err(|e| format!("cannot run git ({e}); is git installed?"))?;
    if out.timed_out {
        return Err(format!(
            "git {sub} timed out after {}s",
            GIT_TIMEOUT.as_secs()
        ));
    }
    if out.success() {
        Ok(out.stdout.trim().to_string())
    } else {
        Err(format!("git {sub} failed: {}", out.stderr.trim()))
    }
}

/// Refuse values git could parse as options.
fn check_not_option(what: &str, v: &str) -> Result<()> {
    if v.starts_with('-') {
        return Err(Error::Other(format!(
            "invalid {what} '{v}': must not start with '-'"
        )));
    }
    Ok(())
}

/// Fresh clone of `url` at `git_ref` into `dest`; returns the commit.
pub fn git_fetch(url: &str, git_ref: Option<&str>, dest: &Path) -> Result<String> {
    check_not_option("git source", url)?;
    if let Some(r) = git_ref {
        check_not_option("ref", r)?;
    }
    let parent = dest.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).at(parent)?;
    let tmp = parent.join(format!(
        ".{}.tmp-{}-{}",
        dest.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    let tmp_s = tmp.display().to_string();
    let mut args = vec!["clone", "--quiet", "--depth", "1"];
    if let Some(r) = git_ref {
        args.extend(["--branch", r]);
    }
    args.extend(["--", url, tmp_s.as_str()]);
    if git(url, &args, None).is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
        git(url, &["clone", "--quiet", "--", url, &tmp_s], None).map_err(|e| {
            let _ = std::fs::remove_dir_all(&tmp);
            Error::Other(e)
        })?;
        if let Some(r) = git_ref {
            // Resolve the ref with option parsing ended, then check out the bare sha.
            let spec = format!("{r}^{{commit}}");
            let sha = git(
                url,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    &spec,
                ],
                Some(&tmp),
            )
            .and_then(|sha| {
                git(
                    url,
                    &["checkout", "--quiet", "--detach", &sha, "--"],
                    Some(&tmp),
                )
                .map(|_| sha)
            });
            if let Err(e) = sha {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(Error::Other(format!("ref '{r}' not found: {e}")));
            }
        }
    }
    let commit = git(url, &["rev-parse", "HEAD"], Some(&tmp)).map_err(Error::Other)?;
    replace_dir(&tmp, dest)?;
    Ok(commit)
}

/// Move `tmp` over `dest`. Callers hold the stackr lock; if something re-created `dest`
/// between the remove and the rename anyway, remove it and retry a few times instead of
/// failing (and clean up `tmp` if it still can't be moved).
fn replace_dir(tmp: &Path, dest: &Path) -> Result<()> {
    let mut last = None;
    for _ in 0..3 {
        let _ = std::fs::remove_dir_all(dest);
        match std::fs::rename(tmp, dest) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    let _ = std::fs::remove_dir_all(tmp);
    Err(Error::io(
        dest,
        last.unwrap_or_else(|| std::io::Error::other("rename failed")),
    ))
}

/// Warnings about a source (insecure transports).
pub fn source_warnings(src: &StackSource) -> Vec<String> {
    let mut w = Vec::new();
    if src.kind == SourceKind::Git
        && (src.location.starts_with("http://") || src.location.starts_with("git://"))
    {
        w.push(format!(
            "{} uses an unencrypted, unauthenticated transport; prefer https:// or ssh",
            src.location
        ));
    }
    w
}

fn symlink_error(p: &Path) -> Error {
    Error::Other(format!(
        "stack contains a symlink: {} (symlinks are not allowed in stacks; copy the file instead)",
        p.display()
    ))
}

/// Read every `<id>/<id>.md` (+ helpers) from a stack root.
///
/// Symlinks anywhere inside an app (the app dir, `<id>.md`, helper files or dirs)
/// are refused, so a stack can't make stackr copy files from outside it.
pub fn read_bundle(root: &Path) -> Result<Vec<BundledApp>> {
    let rd = std::fs::read_dir(root).at(root)?;
    let mut dirs: Vec<PathBuf> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let ft = e.file_type().at(e.path())?;
        if ft.is_symlink() {
            // could be an app dir pointing elsewhere (even "..")
            return Err(symlink_error(&e.path()));
        }
        if ft.is_dir() {
            dirs.push(e.path());
        }
    }
    dirs.sort();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for d in dirs {
        let id = d
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let md_path = d.join(format!("{id}.md"));
        let md_meta = match std::fs::symlink_metadata(&md_path) {
            Ok(m) => m,
            Err(_) => continue, // not an app dir (docs/, scripts/, …)
        };
        if md_meta.file_type().is_symlink() {
            return Err(symlink_error(&md_path));
        }
        if !md_meta.is_file() {
            continue;
        }
        if !registry::valid_id(&id) || app::is_reserved(&id) {
            errors.push(format!("{id}: invalid app id"));
            continue;
        }
        let md = std::fs::read_to_string(&md_path).at(&md_path)?;
        if let Err(e) = app::parse_app_text(&md) {
            errors.push(format!("{id}: {e}"));
            continue;
        }
        let mut files = Vec::new();
        collect_files(&d, &d, &mut files)?;
        files.sort();
        out.push(BundledApp { id, md, files });
    }
    if !errors.is_empty() {
        return Err(Error::Other(format!(
            "stack at {} has invalid apps: {}",
            root.display(),
            errors.join("; ")
        )));
    }
    if out.is_empty() {
        return Err(Error::Other(format!(
            "no apps found in {} (expected <id>/<id>.md)",
            root.display()
        )));
    }
    Ok(out)
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) -> Result<()> {
    for e in std::fs::read_dir(dir).at(dir)?.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let ft = e.file_type().at(&p)?;
        if ft.is_symlink() {
            return Err(symlink_error(&p));
        }
        if ft.is_dir() {
            collect_files(base, &p, out)?;
        } else if ft.is_file() {
            let rel = p.strip_prefix(base).unwrap_or(&p).to_path_buf();
            out.push((rel, std::fs::read(&p).at(&p)?));
        }
    }
    Ok(())
}

/// Turn any string into a kebab-case stack name.
pub fn sanitize_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let t = out.trim_matches('-').to_string();
    if t.is_empty() { "stack".into() } else { t }
}

fn derive_name(src: &StackSource) -> String {
    let base = match &src.subdir {
        Some(sd) => sd
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(sd)
            .to_string(),
        None => {
            let l = src.location.trim_end_matches('/');
            let last = l.rsplit(['/', ':']).next().unwrap_or(l);
            last.strip_suffix(".git").unwrap_or(last).to_string()
        }
    };
    sanitize_name(&base)
}

/// Resolve `subdir` inside `checkout`: relative, normal components only, and the
/// canonical result must stay inside the canonical checkout (no `..`, no symlink escape).
pub fn resolve_subdir(checkout: &Path, sd: &str, location: &str) -> Result<PathBuf> {
    let p = Path::new(sd);
    let ok = !sd.is_empty()
        && p.components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !ok {
        return Err(Error::Other(format!(
            "invalid subdir '{sd}': must be a relative path without '..', '.' or a leading '/'"
        )));
    }
    let r = checkout.join(p);
    if !r.is_dir() {
        return Err(Error::Other(format!(
            "subdir '{sd}' not found in {location}"
        )));
    }
    let base = checkout.canonicalize().at(checkout)?;
    let real = r.canonicalize().at(&r)?;
    if !real.starts_with(&base) {
        return Err(Error::Other(format!(
            "subdir '{sd}' resolves outside the stack source ({})",
            real.display()
        )));
    }
    Ok(real)
}

/// Fetch a stack (clone or read in place) and its manifest.
pub fn fetch(layout: &Layout, src: &StackSource, name_flag: Option<&str>) -> Result<Fetched> {
    let (checkout, commit) = match src.kind {
        SourceKind::Path => {
            let p = PathBuf::from(&src.location);
            if !p.is_dir() {
                return Err(Error::Other(format!(
                    "stack directory {} does not exist",
                    p.display()
                )));
            }
            if src.git_ref.is_some() {
                return Err(Error::Other("--ref only applies to git sources".into()));
            }
            (p, None)
        }
        SourceKind::Git => {
            let key = sanitize_name(&format!(
                "{}-{}",
                src.location,
                src.git_ref.as_deref().unwrap_or("default")
            ));
            let dest = layout.cache().join("stacks").join(key);
            let commit = git_fetch(&src.location, src.git_ref.as_deref(), &dest)?;
            (dest, Some(commit))
        }
    };
    let root = match &src.subdir {
        Some(sd) => resolve_subdir(&checkout, sd, &src.location)?,
        None => checkout,
    };
    let manifest = match std::fs::read_to_string(root.join("stack.yml")) {
        Ok(t) if !t.trim().is_empty() => serde_saphyr::from_str::<Manifest>(&t)
            .map_err(|e| Error::Other(format!("invalid stack.yml: {e}")))?,
        _ => Manifest::default(),
    };
    let apps = read_bundle(&root)?;
    for d in &manifest.default {
        if !apps.iter().any(|a| &a.id == d) {
            return Err(Error::Other(format!(
                "stack.yml default lists '{d}', which isn't in the stack"
            )));
        }
    }
    let name = manifest
        .name
        .clone()
        .or_else(|| name_flag.map(str::to_string))
        .map(|n| sanitize_name(&n))
        .unwrap_or_else(|| derive_name(src));
    if name == CORE_STACK {
        return Err(Error::Other("the stack name 'core' is reserved".into()));
    }
    Ok(Fetched {
        name,
        source: src.clone(),
        root,
        commit,
        manifest,
        apps,
        warnings: source_warnings(src),
    })
}

/// Who owns an id already in `apps/`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "owner", content = "name", rename_all = "lowercase")]
pub enum Owner {
    Core,
    Stack(String),
    User,
}

/// An id the stack provides that belongs to someone else.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Collision {
    pub id: String,
    #[serde(flatten)]
    pub owner: Owner,
}

/// What to do about collisions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OnConflict {
    #[default]
    Refuse,
    Keep,
    Replace,
}

/// Preview of an add/sync.
#[derive(Debug, Clone, Serialize)]
pub struct StackPreview {
    pub name: String,
    pub source: String,
    pub commit: Option<String>,
    /// Entries for the stack's own (non-colliding) apps.
    pub entries: Vec<CoreSyncEntry>,
    pub collisions: Vec<Collision>,
    /// Previously owned ids no longer in the stack (left in place).
    pub removed_upstream: Vec<String>,
    pub default: Vec<String>,
}

impl StackPreview {
    pub fn changed(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| matches!(e.status, coresync::CoreStatus::Changed { .. }))
            .map(|e| e.id.clone())
            .collect()
    }
}

/// Result of applying a stack.
#[derive(Debug, Clone, Serialize)]
pub struct StackOutcome {
    pub name: String,
    #[serde(flatten)]
    pub sync: CoreSyncOutcome,
    /// Collisions replaced (--on-conflict replace).
    pub took_over: Vec<String>,
    /// Collisions skipped (--on-conflict keep).
    pub skipped: Vec<String>,
    /// All ids the stack owns now.
    pub apps: Vec<String>,
}

/// Result of removing a stack.
#[derive(Debug, Clone, Serialize)]
pub struct RemoveOutcome {
    pub name: String,
    pub deleted: Vec<String>,
    /// Owned apps kept because they're enabled or installed.
    pub kept: Vec<String>,
}

impl Stackr {
    /// Tracked stacks.
    pub fn stacks(&self) -> StacksFile {
        StacksFile::load(&self.layout)
    }

    fn owner_of(&self, id: &str, stacks: &StacksFile, me: &str) -> Option<Owner> {
        if !self.layout.app_file(id).exists() && !self.layout.app_dir(id).exists() {
            return None;
        }
        if let Some(s) = stacks.owners().get(id) {
            return (s != me).then(|| Owner::Stack(s.clone()));
        }
        if CoreVersionFile::load(&self.layout.core_version())
            .ids
            .iter()
            .any(|c| c == id)
        {
            return Some(Owner::Core);
        }
        Some(Owner::User)
    }

    /// Fetch a stack source. Takes the lock: `cache/stacks/<key>` is shared, and a git
    /// fetch replaces it (remove + rename), so a concurrent fetch or a reader of the old
    /// checkout would race. Keep the guard while using the returned `root`.
    pub fn stack_fetch(
        &self,
        _lock: &crate::lock::LockGuard,
        src: &StackSource,
        name: Option<&str>,
    ) -> Result<Fetched> {
        fetch(&self.layout, src, name)
    }

    /// Preview syncing a fetched stack.
    pub fn stack_preview(&self, f: &Fetched) -> StackPreview {
        let stacks = self.stacks();
        let mut collisions = Vec::new();
        let mut own = Vec::new();
        for a in &f.apps {
            match self.owner_of(&a.id, &stacks, &f.name) {
                Some(owner) => collisions.push(Collision {
                    id: a.id.clone(),
                    owner,
                }),
                None => own.push(a.clone()),
            }
        }
        let prev: Vec<String> = stacks
            .stacks
            .get(&f.name)
            .map(|r| r.apps.clone())
            .unwrap_or_default();
        StackPreview {
            name: f.name.clone(),
            source: f.source.location.clone(),
            commit: f.commit.clone(),
            entries: coresync::preview_bundle(&self.layout, &own),
            collisions,
            removed_upstream: prev
                .into_iter()
                .filter(|id| !f.apps.iter().any(|a| &a.id == id))
                .collect(),
            default: f.manifest.default.clone(),
        }
    }

    /// Apply a fetched stack. Refuses collisions unless `on_conflict` says otherwise.
    pub fn stack_apply(
        &mut self,
        f: &Fetched,
        choices: &CoreSyncChoices,
        on_conflict: OnConflict,
    ) -> Result<StackOutcome> {
        let pv = self.stack_preview(f);
        if !pv.collisions.is_empty() && on_conflict == OnConflict::Refuse {
            let list: Vec<String> = pv
                .collisions
                .iter()
                .map(|c| match &c.owner {
                    Owner::Core => format!("{} (core app)", c.id),
                    Owner::Stack(s) => format!("{} (from stack '{s}')", c.id),
                    Owner::User => format!("{} (your app)", c.id),
                })
                .collect();
            return Err(Error::Other(format!(
                "stack '{}' provides apps that already exist: {}. Nothing was changed. Use --on-conflict keep (leave the existing files) or --on-conflict replace (take them over, with a backup).",
                f.name,
                list.join(", ")
            )));
        }
        std::fs::create_dir_all(self.layout.apps()).at(self.layout.apps())?;
        let colliding: BTreeSet<String> = pv.collisions.iter().map(|c| c.id.clone()).collect();
        let own: Vec<BundledApp> = f
            .apps
            .iter()
            .filter(|a| !colliding.contains(&a.id))
            .cloned()
            .collect();
        let sync = coresync::apply_bundle(&self.layout, &own, choices)?;
        let mut stacks = self.stacks();
        let mut took_over = Vec::new();
        let mut skipped = Vec::new();
        let mut backups = sync.backups.clone();
        for c in &pv.collisions {
            match on_conflict {
                OnConflict::Keep | OnConflict::Refuse => skipped.push(c.id.clone()),
                OnConflict::Replace => {
                    if let Some(a) = f.apps.iter().find(|a| a.id == c.id) {
                        let b = coresync::force_replace(&self.layout, a)?;
                        if !b.as_os_str().is_empty() {
                            backups.push(b);
                        }
                    }
                    if let Owner::Stack(other) = &c.owner
                        && let Some(r) = stacks.stacks.get_mut(other)
                    {
                        r.apps.retain(|x| x != &c.id);
                    }
                    if c.owner == Owner::Core {
                        let mut cv = CoreVersionFile::load(&self.layout.core_version());
                        cv.ids.retain(|x| x != &c.id);
                        write_atomic(&self.layout.core_version(), cv.render().as_bytes())?;
                    }
                    took_over.push(c.id.clone());
                }
            }
        }
        let mut apps: Vec<String> = own
            .iter()
            .map(|a| a.id.clone())
            .chain(took_over.iter().cloned())
            .collect();
        apps.sort();
        let now = chrono::Utc::now();
        let added_at = stacks
            .stacks
            .get(&f.name)
            .map(|r| r.added_at)
            .unwrap_or(now);
        stacks.stacks.insert(
            f.name.clone(),
            StackRecord {
                source: f.source.location.clone(),
                kind: f.source.kind,
                git_ref: f.source.git_ref.clone(),
                subdir: f.source.subdir.clone(),
                commit: f.commit.clone(),
                description: f.manifest.description.clone(),
                added_at,
                synced_at: now,
                apps: apps.clone(),
            },
        );
        stacks.save(&self.layout)?;
        self.reload()?;
        let mut sync = sync;
        sync.backups = backups;
        sync.removed_upstream = pv.removed_upstream;
        Ok(StackOutcome {
            name: f.name.clone(),
            sync,
            took_over,
            skipped,
            apps,
        })
    }

    /// The source of a tracked stack, for re-fetching.
    pub fn stack_source(&self, name: &str) -> Result<StackSource> {
        let r = self.stacks().stacks.get(name).cloned().ok_or_else(|| {
            Error::Other(format!("no stack named '{name}' (see `stackr stack list`)"))
        })?;
        Ok(StackSource {
            kind: r.kind,
            location: r.source,
            git_ref: r.git_ref,
            subdir: r.subdir,
        })
    }

    /// Stop tracking a stack; optionally delete its app dirs (not enabled/installed ones).
    pub fn stack_remove(&mut self, name: &str, purge_files: bool) -> Result<RemoveOutcome> {
        let mut stacks = self.stacks();
        let rec = stacks.stacks.remove(name).ok_or_else(|| {
            Error::Other(format!("no stack named '{name}' (see `stackr stack list`)"))
        })?;
        let mut out = RemoveOutcome {
            name: name.to_string(),
            deleted: vec![],
            kept: vec![],
        };
        if purge_files {
            let ids: BTreeSet<String> = rec.apps.iter().cloned().collect();
            let installed = self.installed_map(&ids);
            for id in &rec.apps {
                // ids come from stacks.json, which could be edited by hand: never let
                // one become a path like "../.." before remove_dir_all.
                if !registry::valid_id(id) || app::is_reserved(id) {
                    out.kept.push(id.clone());
                    continue;
                }
                let enabled = self.registry.apps.get(id).is_some_and(|a| a.def.enabled);
                if enabled || installed.get(id).copied().unwrap_or(false) {
                    out.kept.push(id.clone());
                    continue;
                }
                let d = self.layout.app_dir(id);
                if d.exists() {
                    std::fs::remove_dir_all(&d).at(&d)?;
                    out.deleted.push(id.clone());
                }
            }
        }
        stacks.save(&self.layout)?;
        self.reload()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_url_detection() {
        for s in [
            "https://github.com/o/r.git",
            "git@github.com:o/r.git",
            "ssh://git@h/r",
            "file:///srv/r",
            "/srv/repo.git",
            "git://h/r",
        ] {
            assert!(is_git_url(s), "{s}");
        }
        for s in ["./stack", "/opt/app/stack", "~/stacks/dev", "stack"] {
            assert!(!is_git_url(s), "{s}");
        }
    }

    #[test]
    fn source_fragments_and_flags() {
        let cwd = Path::new("/w");
        let s = parse_source("https://h/o/r.git#v2:stacks/dev", None, None, cwd);
        assert_eq!(
            (s.kind, s.git_ref.as_deref(), s.subdir.as_deref()),
            (SourceKind::Git, Some("v2"), Some("stacks/dev"))
        );
        assert_eq!(s.location, "https://h/o/r.git");
        let s = parse_source("https://h/o/r.git#:sub", None, None, cwd);
        assert_eq!((s.git_ref, s.subdir.as_deref()), (None, Some("sub")));
        let s = parse_source("https://h/o/r.git#main", Some("dev"), Some("x"), cwd);
        assert_eq!(
            (s.git_ref.as_deref(), s.subdir.as_deref()),
            (Some("dev"), Some("x"))
        );
        let s = parse_source("rel/stack", None, None, cwd);
        assert_eq!(
            (s.kind, s.location.as_str()),
            (SourceKind::Path, "/w/rel/stack")
        );
    }

    fn app_dir(root: &Path, id: &str) -> PathBuf {
        let d = root.join(id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join(format!("{id}.md")),
            "---\nschema: 1\nlabel: x\nenabled: false\ndescription: d\nexposes: [x]\nsource: { type: script }\nversion: x\ninstall: x\nuninstall: x\n---\n",
        )
        .unwrap();
        d
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_refused_everywhere() {
        use std::os::unix::fs::symlink;
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret"), "s3cret").unwrap();
        // helper file symlink
        let t = tempfile::tempdir().unwrap();
        let d = app_dir(t.path(), "a");
        symlink(outside.path().join("secret"), d.join("helper.sh")).unwrap();
        assert!(
            read_bundle(t.path())
                .unwrap_err()
                .to_string()
                .contains("symlink")
        );
        // helper dir symlink to ".."
        let t = tempfile::tempdir().unwrap();
        let d = app_dir(t.path(), "a");
        symlink("..", d.join("up")).unwrap();
        assert!(
            read_bundle(t.path())
                .unwrap_err()
                .to_string()
                .contains("symlink")
        );
        // <id>.md symlink
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("b");
        std::fs::create_dir_all(&d).unwrap();
        symlink(outside.path().join("secret"), d.join("b.md")).unwrap();
        assert!(
            read_bundle(t.path())
                .unwrap_err()
                .to_string()
                .contains("symlink")
        );
        // app dir symlink
        let t = tempfile::tempdir().unwrap();
        let real = app_dir(outside.path(), "c");
        symlink(&real, t.path().join("c")).unwrap();
        assert!(
            read_bundle(t.path())
                .unwrap_err()
                .to_string()
                .contains("symlink")
        );
        // plain stack still works
        let t = tempfile::tempdir().unwrap();
        app_dir(t.path(), "ok");
        assert_eq!(read_bundle(t.path()).unwrap().len(), 1);
    }

    #[test]
    fn git_rejects_option_like_values() {
        let t = tempfile::tempdir().unwrap();
        let e = git_fetch("--upload-pack=touch /tmp/pwned", None, &t.path().join("d")).unwrap_err();
        assert!(e.to_string().contains("must not start with '-'"));
        let e = git_fetch("file:///x", Some("--output=/tmp/x"), &t.path().join("d")).unwrap_err();
        assert!(e.to_string().contains("must not start with '-'"));
    }

    #[test]
    fn replace_dir_replaces_an_existing_checkout() {
        let t = tempfile::tempdir().unwrap();
        let (tmp, dest) = (t.path().join("tmp"), t.path().join("dest"));
        std::fs::create_dir_all(dest.join("old")).unwrap();
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("new"), "x").unwrap();
        replace_dir(&tmp, &dest).unwrap();
        assert!(dest.join("new").exists() && !dest.join("old").exists());
        assert!(!tmp.exists());
        // tmp gone (lost it): error, nothing left behind.
        assert!(replace_dir(&tmp, &dest).is_err());
    }

    #[test]
    fn git_protocol_allowlist_blocks_ext() {
        let t = tempfile::tempdir().unwrap();
        let marker = t.path().join("pwned");
        let url = format!("ext::sh -c touch% {}", marker.display());
        assert!(git_fetch(&url, None, &t.path().join("d")).is_err());
        assert!(!marker.exists());
    }

    #[test]
    fn insecure_transport_warns() {
        let s = parse_source("http://h/o/r.git", None, None, Path::new("/"));
        assert_eq!(source_warnings(&s).len(), 1);
        let s = parse_source("https://h/o/r.git", None, None, Path::new("/"));
        assert!(source_warnings(&s).is_empty());
    }

    #[test]
    fn subdir_must_stay_inside() {
        let t = tempfile::tempdir().unwrap();
        let co = t.path().join("co");
        std::fs::create_dir_all(co.join("stacks/dev")).unwrap();
        std::fs::create_dir_all(t.path().join("outside")).unwrap();
        assert!(resolve_subdir(&co, "stacks/dev", "x").is_ok());
        for bad in [
            "../outside",
            "stacks/../../outside",
            "/etc",
            ".",
            "./stacks",
            "",
        ] {
            let e = resolve_subdir(&co, bad, "x").unwrap_err().to_string();
            assert!(e.contains("invalid subdir"), "{bad}: {e}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(t.path().join("outside"), co.join("link")).unwrap();
            let e = resolve_subdir(&co, "link", "x").unwrap_err().to_string();
            assert!(e.contains("outside the stack source"), "{e}");
        }
    }

    #[test]
    fn remove_purge_ignores_bad_ids_from_stacks_json() {
        let fx = crate::testutil::Fx::new();
        fx.app("good", false, "");
        let victim = fx.tmp.path().join("victim");
        std::fs::create_dir_all(&victim).unwrap();
        let mut sx = fx.open();
        let mut f = StacksFile::default();
        let now = chrono::Utc::now();
        f.stacks.insert(
            "evil".into(),
            StackRecord {
                source: "/x".into(),
                kind: SourceKind::Path,
                git_ref: None,
                subdir: None,
                commit: None,
                description: None,
                added_at: now,
                synced_at: now,
                apps: vec!["../../victim".into(), "good".into(), "..".into()],
            },
        );
        f.save(&sx.layout).unwrap();
        let out = sx.stack_remove("evil", true).unwrap();
        assert!(victim.exists());
        assert_eq!(out.deleted, vec!["good"]);
        assert!(out.kept.contains(&"../../victim".to_string()));
    }

    #[test]
    fn names() {
        assert_eq!(sanitize_name("My Stack_v2"), "my-stack-v2");
        let src = |l: &str, sd: Option<&str>| StackSource {
            kind: SourceKind::Git,
            location: l.into(),
            git_ref: None,
            subdir: sd.map(Into::into),
        };
        assert_eq!(derive_name(&src("https://h/o/Tools.git", None)), "tools");
        assert_eq!(
            derive_name(&src("git@h:o/r.git", Some("stacks/dev/"))),
            "dev"
        );
    }
}
