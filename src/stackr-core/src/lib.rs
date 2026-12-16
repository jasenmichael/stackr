//! stackr-core: all stackr behavior. No terminal I/O, no prompts.
//!
//! Frontends (the CLI today; an API/GUI later) call [`Stackr`] methods, get
//! back plans and reports, and decide how to confirm and render them.

pub mod adopt;
pub mod app;
pub mod check;
pub mod cliwrap;
pub mod coresync;
pub mod dirs;
pub mod doctor;
pub mod download;
pub mod error;
pub mod events;
pub mod exec;
pub mod frontmatter;
mod fsutil;
pub mod github;
pub mod graph;
pub mod host;
pub mod lock;
pub mod pathenv;
pub mod pkginstall;
pub mod pkgsearch;
pub mod plan;
pub mod planner;
pub mod platform;
pub mod probe;
pub mod provenance;
pub mod provider;
pub mod registry;
pub mod runner;
pub mod selfupdate;
pub mod settings;
pub mod setup;
pub mod shellenv;
pub mod skills;
pub mod source;
pub mod stacks;
pub mod state;
pub mod sudo;
mod testutil;
pub mod urlbin;
pub mod userconfig;
pub mod version;

pub use error::{Error, Result};

use app::App;
use dirs::Layout;
use error::IoContext;
use platform::Platform;
use probe::ProbeCtx;
use registry::Registry;
use serde::Serialize;
use settings::Settings;
use source::Resolved;
use state::State;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A loaded stackr directory.
#[derive(Debug, Clone)]
pub struct Stackr {
    pub layout: Layout,
    pub settings: Settings,
    pub registry: Registry,
    pub state: State,
    pub platform: Platform,
    pub host: host::HostProfile,
    /// The PATH used for probes and commands (§6.3).
    path: String,
    /// PATH the process started with.
    initial_path: String,
    /// The user's `$SHELL` (for PATH refresh).
    user_shell: Option<String>,
    client: std::sync::Arc<dyn check::RegistryClient>,
    command_runner: std::sync::Arc<dyn runner::CommandRunner>,
    /// Fingerprint of apps/ + state.json + stacks.json when last loaded.
    loaded_fp: String,
}

/// Probed status of one app.
#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
    pub id: String,
    pub label: String,
    pub description: String,
    pub category: Option<String>,
    #[serde(rename = "override", skip_serializing_if = "Option::is_none")]
    pub override_config: Option<userconfig::AppOverride>,
    pub enabled: bool,
    pub installed: bool,
    pub installed_by_stackr: bool,
    /// Schema-2 ownership path when a state record exists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub how: Option<state::InstallHow>,
    /// Detected package owner when recorded (adopted installs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<state::Owner>,
    pub version: Option<String>,
    pub pin: Option<String>,
    /// Latest version from the cache only (no network).
    pub latest: Option<String>,
    pub platform_ok: bool,
    pub valid: bool,
    pub errors: Vec<String>,
    pub notes: Vec<String>,
    /// Present when PATH-installed; how the live paths relate to the recipe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<provenance::Provenance>,
}

impl Stackr {
    /// Load settings, apps, state and the cached host profile from `dir`.
    /// Host discovery creates or refreshes `cache/host.json` when needed.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Stackr> {
        let layout = Layout::new(dir);
        let settings = Settings::load(&layout.settings())?;
        let registry = Registry::load(&layout.apps())?;
        let state = State::load(&layout.state())?;
        let host = host::load_or_scan(&layout.host_cache())?;
        let path = std::env::var("PATH").unwrap_or_default();
        let loaded_fp = disk_fingerprint(&layout);
        Ok(Stackr {
            loaded_fp,
            layout,
            registry,
            state,
            platform: Platform::current(),
            host,
            initial_path: path.clone(),
            path,
            user_shell: std::env::var("SHELL").ok().filter(|s| !s.is_empty()),
            client: std::sync::Arc::new(check::HttpRegistry::from_env(&settings.github_token_env)),
            command_runner: std::sync::Arc::new(runner::SystemCommandRunner),
            settings,
        })
    }

    /// The registry client used for checks and downloads.
    pub fn client(&self) -> std::sync::Arc<dyn check::RegistryClient> {
        self.client.clone()
    }

    /// Replace the registry client (tests, embedding).
    pub fn set_client(&mut self, c: std::sync::Arc<dyn check::RegistryClient>) {
        self.client = c;
    }

    /// Replace the command runner used for package-owner detection (tests, embedding).
    pub fn set_command_runner(&mut self, runner: std::sync::Arc<dyn runner::CommandRunner>) {
        self.command_runner = runner;
    }

    /// Re-read apps and state from disk.
    pub fn reload(&mut self) -> Result<()> {
        self.loaded_fp = disk_fingerprint(&self.layout);
        self.registry = Registry::load(&self.layout.apps())?;
        self.state = State::load(&self.layout.state())?;
        Ok(())
    }

    /// Call right after taking the lock: errors if app files, state.json or
    /// stacks.json changed on disk since this `Stackr` loaded them (so a plan built
    /// before the lock was taken is stale).
    pub fn ensure_unchanged(&self) -> Result<()> {
        if disk_fingerprint(&self.layout) != self.loaded_fp {
            return Err(Error::Other(
                "app files or stackr state changed while this command was planning (another stackr run?); nothing was done, re-run it".into(),
            ));
        }
        Ok(())
    }

    /// The PATH currently used for probes and commands.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Override the PATH (tests, embedding).
    pub fn set_path(&mut self, p: impl Into<String>) {
        self.path = p.into();
    }

    /// Whether PATH differs from the one the process started with.
    pub fn path_changed(&self) -> bool {
        self.path != self.initial_path
    }

    /// Refresh PATH from a fresh login shell. Returns a warning on failure (PATH kept).
    pub fn refresh_path(&mut self) -> std::result::Result<bool, String> {
        let env = runner::Env {
            path: self.path.clone(),
            vars: vec![],
        };
        match pathenv::fresh_shell_path(
            self.user_shell.as_deref(),
            &env,
            self.settings.path_refresh_timeout,
        ) {
            pathenv::Refresh::Path(p) => {
                let changed = p != self.path;
                self.path = p;
                Ok(changed)
            }
            pathenv::Refresh::Failed(w) => Err(w),
        }
    }

    pub(crate) fn probe_ctx(&self) -> ProbeCtx {
        ProbeCtx {
            path: self.path.clone(),
            shell: self.settings.shell.clone(),
            stackr_dir: self.layout.root.clone(),
            command_runner: self.command_runner.clone(),
        }
    }

    /// True when `apps/` doesn't exist yet (first run).
    pub fn is_first_run(&self) -> bool {
        !self.layout.apps().exists()
    }

    /// True when `.core-version` differs from the running binary.
    pub fn core_version_mismatch(&self) -> bool {
        coresync::CoreVersionFile::load(&self.layout.core_version())
            .version
            .as_deref()
            != Some(coresync::STACKR_VERSION)
    }

    /// Get an app by id (did-you-mean on error).
    pub fn app(&self, id: &str) -> Result<&App> {
        self.registry.get(id)
    }

    /// Resolved commands for an app.
    pub fn resolved(&self, id: &str) -> Result<Resolved> {
        self.resolve_app_def(id, &self.app(id)?.def)
    }

    /// Provider coordinate selected for this host and settings.
    pub fn selected_source<'a>(&self, def: &'a app::AppDef) -> Result<&'a app::Source> {
        provider::select_source(def, &self.settings.providers, &self.host)
            .map_err(|message| Error::Other(format!("provider selection failed: {message}")))
    }

    /// Provider coordinate selected with this machine's per-app override.
    pub fn selected_source_for<'a>(
        &self,
        id: &str,
        def: &'a app::AppDef,
    ) -> Result<&'a app::Source> {
        let app_override = self.app_override(id)?;
        let provider_override = app_override.as_ref().and_then(|value| {
            (value.mode == userconfig::OverrideMode::Provider)
                .then_some(value.provider.as_deref())
                .flatten()
        });
        provider::select_source_with_override(
            def,
            &self.settings.providers,
            &self.host,
            provider_override,
        )
        .map_err(|message| Error::Other(format!("provider selection failed: {message}")))
    }

    /// Machine-local override for one app.
    pub fn app_override(&self, id: &str) -> Result<Option<userconfig::AppOverride>> {
        Ok(userconfig::load_for(&self.layout, id)?.override_config)
    }

    pub(crate) fn resolve_app_def(&self, id: &str, def: &app::AppDef) -> Result<Resolved> {
        let selected = self.selected_source_for(id, def)?;
        Ok(source::resolve_for(def, selected))
    }

    /// All known ids (parsed and broken), sorted.
    pub fn ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .registry
            .apps
            .keys()
            .chain(self.registry.broken.keys())
            .cloned()
            .collect();
        v.sort();
        v.dedup();
        v
    }

    fn check_ids(&self, ids: &[String]) -> Result<()> {
        for id in ids {
            self.app(id)?;
        }
        Ok(())
    }

    /// Validation errors for an app (empty = valid).
    pub fn validation_errors(&self, id: &str) -> Vec<String> {
        let mut errors = self.registry.errors_for(id);
        if errors.is_empty()
            && let Some(app) = self.registry.apps.get(id)
            && let Err(error) = self.selected_source_for(id, &app.def)
        {
            errors.push(error.to_string());
        }
        errors
    }

    /// Validate given ids (or all).
    pub fn validate(&self, ids: &[String]) -> Result<Vec<registry::Validation>> {
        let mut all = self.registry.validate_all();
        for validation in &mut all {
            if validation.valid {
                let errors = self.validation_errors(&validation.id);
                if !errors.is_empty() {
                    validation.valid = false;
                    validation.errors = errors;
                }
            }
        }
        if ids.is_empty() {
            return Ok(all);
        }
        let mut out = Vec::new();
        for id in ids {
            match all.iter().find(|v| &v.id == id) {
                Some(v) => out.push(v.clone()),
                None => {
                    self.app(id)?;
                }
            }
        }
        Ok(out)
    }

    /// Probe one app.
    pub fn status_of(&self, id: &str) -> Result<AppStatus> {
        let (how, owner) = match self.state.apps.get(id) {
            Some(record) => (Some(record.how), record.owner.clone()),
            None => (None, None),
        };
        if let Some(b) = self.registry.broken.get(id) {
            return Ok(AppStatus {
                id: id.to_string(),
                label: id.to_string(),
                description: String::new(),
                category: None,
                override_config: None,
                enabled: false,
                installed: false,
                installed_by_stackr: self.state.installed_by_stackr(id),
                how,
                owner: owner.clone(),
                version: None,
                pin: None,
                latest: None,
                platform_ok: true,
                valid: false,
                errors: b.errors.clone(),
                notes: vec!["invalid".into()],
                provenance: None,
            });
        }
        let app = self.app(id)?;
        let override_config = self.app_override(id)?;
        let resolved = match self.resolve_app_def(id, &app.def) {
            Ok(resolved) => resolved,
            Err(error) => {
                return Ok(AppStatus {
                    id: id.to_string(),
                    label: app.def.label.clone(),
                    description: app.def.description.clone(),
                    category: app.def.category.clone(),
                    override_config,
                    enabled: app.def.enabled,
                    installed: false,
                    installed_by_stackr: self.state.installed_by_stackr(id),
                    how,
                    owner: owner.clone(),
                    version: None,
                    pin: app.def.pin.clone(),
                    latest: None,
                    platform_ok: self.platform.allowed_by(&app.def.platforms),
                    valid: false,
                    errors: vec![error.to_string()],
                    notes: vec!["invalid".into()],
                    provenance: None,
                });
            }
        };
        let ctx = self.probe_ctx();
        let errors = self.validation_errors(id);
        let platform_ok = self.platform.allowed_by(&app.def.platforms);
        let installed = errors.is_empty() && probe::is_installed(app, &resolved, &ctx);
        let version = if installed {
            probe::probe_version(app, &resolved, &ctx).version
        } else {
            None
        };
        let mut notes = Vec::new();
        if !platform_ok {
            notes.push("platform n/a".into());
        }
        if !errors.is_empty() {
            notes.push("invalid".into());
        }
        if let Some(app_override) = &override_config {
            notes.push(format!("override: {}", app_override.label()));
        }
        let provenance = installed.then(|| {
            self.selected_source_for(id, &app.def)
                .map(|source| provenance::classify_for(app, source, &ctx.path))
                .unwrap_or_else(|_| provenance::classify(app, &ctx.path))
        });
        if let Some(p) = &provenance {
            notes.push(format!("provenance: {} ({})", p.kind_label(), p.reason));
        }
        Ok(AppStatus {
            id: id.to_string(),
            label: app.def.label.clone(),
            description: app.def.description.clone(),
            category: app.def.category.clone(),
            override_config,
            enabled: app.def.enabled,
            installed,
            installed_by_stackr: self.state.installed_by_stackr(id),
            how,
            owner,
            version,
            pin: app.def.pin.clone(),
            latest: self.cached_latest(id),
            platform_ok,
            valid: errors.is_empty(),
            errors,
            notes,
            provenance,
        })
    }

    /// Probe many apps in parallel (`jobs`). Empty `ids` = all apps.
    pub fn status(&self, ids: &[String]) -> Result<Vec<AppStatus>> {
        let ids: Vec<String> = if ids.is_empty() {
            self.ids()
        } else {
            ids.to_vec()
        };
        self.check_ids(&ids)?;
        let results = parallel_map(&ids, self.settings.jobs, |id| self.status_of(id));
        results.into_iter().collect()
    }

    /// Set `enabled` in each app file (line edit only).
    pub fn set_enabled(&mut self, ids: &[String], enabled: bool) -> Result<()> {
        for id in ids {
            let app = self.app(id)?;
            let new =
                frontmatter::set_enabled(&app.raw, enabled).map_err(|e| Error::InvalidApp {
                    id: id.clone(),
                    errors: vec![e],
                })?;
            if new != app.raw {
                fsutil::write_atomic(&app.file, new.as_bytes())?;
            }
        }
        self.reload()
    }

    /// Set or clear `pin` (line edit only).
    pub fn set_pin(&mut self, id: &str, pin: Option<String>) -> Result<()> {
        let app = self.app(id)?;
        let new =
            frontmatter::set_pin(&app.raw, pin.as_deref()).map_err(|e| Error::InvalidApp {
                id: id.to_string(),
                errors: vec![e],
            })?;
        if new != app.raw {
            fsutil::write_atomic(&app.file, new.as_bytes())?;
        }
        self.reload()
    }

    /// Scaffold `apps/<id>/<id>.md`.
    pub fn app_new(&mut self, id: &str) -> Result<PathBuf> {
        if !registry::valid_id(id) {
            return Err(Error::Other(format!(
                "invalid id '{id}': must match ^[a-z0-9][a-z0-9-]*$"
            )));
        }
        if app::is_reserved(id) {
            return Err(Error::Other(format!("the id '{id}' is reserved")));
        }
        let file = self.layout.app_file(id);
        if file.exists() {
            return Err(Error::Other(format!("{} already exists", file.display())));
        }
        let dir = self.layout.app_dir(id);
        std::fs::create_dir_all(&dir).at(&dir)?;
        fsutil::write_atomic(&file, scaffold(id).as_bytes())?;
        self.reload()?;
        Ok(file)
    }

    /// Path of an app file (works for broken apps too).
    pub fn app_path(&self, id: &str) -> Result<PathBuf> {
        if self.registry.apps.contains_key(id) || self.registry.broken.contains_key(id) {
            return Ok(self.layout.app_file(id));
        }
        self.app(id).map(|a| a.file.clone())
    }

    /// Preview a core sync.
    pub fn core_sync_preview(&self) -> coresync::CoreSyncReport {
        coresync::preview(&self.layout)
    }

    /// Apply a core sync.
    pub fn apply_core_sync(
        &mut self,
        choices: &coresync::CoreSyncChoices,
    ) -> Result<coresync::CoreSyncOutcome> {
        std::fs::create_dir_all(self.layout.apps()).at(self.layout.apps())?;
        let out = coresync::apply(&self.layout, choices)?;
        self.reload()?;
        Ok(out)
    }

    /// Diff an app against its core version (None = identical).
    pub fn app_diff(&self, id: &str) -> Result<Option<String>> {
        self.app_path(id)?;
        coresync::diff(&self.layout, id)
    }

    /// Reset an app to its core version (keeps enabled/pin, writes .bak).
    pub fn app_reset(&mut self, id: &str) -> Result<PathBuf> {
        let bak = coresync::reset(&self.layout, id)?;
        self.reload()?;
        Ok(bak)
    }
}

/// Hash of every `apps/<id>/<id>.md` plus state.json and stacks.json.
fn disk_fingerprint(layout: &Layout) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(layout.apps())
        .map(|rd| {
            rd.flatten()
                .map(|e| {
                    let id = e.file_name().to_string_lossy().into_owned();
                    e.path().join(format!("{id}.md"))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files.push(layout.state());
    files.push(layout.root.join("stacks.json"));
    for f in files {
        h.update(f.to_string_lossy().as_bytes());
        h.update([0]);
        match std::fs::read(&f) {
            Ok(b) => h.update(&b),
            Err(_) => h.update(b"<missing>"),
        }
        h.update([0]);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Map over items with at most `jobs` threads, preserving order.
pub fn parallel_map<T: Sync, R: Send>(
    items: &[T],
    jobs: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let jobs = jobs.max(1);
    if items.len() <= 1 || jobs == 1 {
        return items.iter().map(&f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<R>>> =
        items.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..jobs.min(items.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if i >= items.len() {
                        break;
                    }
                    let r = f(&items[i]);
                    if let Ok(mut slot) = results[i].lock() {
                        *slot = Some(r);
                    }
                }
            });
        }
    });
    results
        .into_iter()
        .filter_map(|m| m.into_inner().ok().flatten())
        .collect()
}

/// Template for `stackr app new`.
pub fn scaffold(id: &str) -> String {
    format!(
        r#"---
schema: 1
label: {id}
enabled: false
description: TODO one-line description
# category: cli                 # runtime | cli | ai | …
# tags: []
# repo: https://github.com/owner/{id}
# website: https://example.com
# docs: []                      # URLs, or paths relative to this directory
# platforms: []                 # e.g. [linux-x86_64, macos-aarch64]; omit for any
# depends: []                   # other stackr app ids needed first
exposes: [{id}]                 # PATH names; or {{ kind: gui, name: … }} / {{ kind: webui, service: default }}
# pin: "1.2.3"                  # quoted
source: {{ type: script }}       # script | npm | cargo | github-release | appimage | deb | nix | repo
version: {id} --version          # prints the installed version
# version_regex: 'v(\d+\.\d+\.\d+)'
# check: github:owner/{id}       # or npm:pkg, crates:pkg, or a shell command
install: |
  echo "TODO: install {id}" && exit 1
# pre_install: …                # optional; runs before install (Install only)
# setup: …                      # optional; after install/update (e.g. npm install in a clone)
# update: …                     # defaults to install
uninstall: |
  echo "TODO: uninstall {id}" && exit 1
# post_install: …               # optional; after PATH refresh on Install
# purge: …                      # removes leftover data; only with --purge
# sudo: false
---
# {id}

Notes, links and tips for humans and agents.
"#
    )
}

/// Helper used by frontends: is `path` inside `root`?
pub fn is_within(path: &Path, root: &Path) -> bool {
    path.starts_with(root)
}

/// Normalize a set of ids (dedupe, keep order).
pub fn unique(ids: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    ids.iter()
        .filter(|i| seen.insert((*i).clone()))
        .cloned()
        .collect()
}

#[cfg(test)]
mod fingerprint_tests {
    use crate::testutil::Fx;

    #[test]
    fn stale_plan_detected_after_lock() {
        let fx = Fx::new();
        fx.app("a", false, "");
        let sx = fx.open();
        let plan = sx.plan_enable(&["a".to_string()]).unwrap();
        assert_eq!(plan.enable, vec!["a"]);
        // another process pins / enables while we were waiting for confirmation
        let f = fx.tmp.path().join("s/apps/a/a.md");
        let t = std::fs::read_to_string(&f).unwrap();
        std::fs::write(&f, crate::frontmatter::set_pin(&t, Some("1.0")).unwrap()).unwrap();
        let e = sx.lock_checked().unwrap_err();
        assert!(
            e.to_string()
                .contains("changed while this command was planning"),
            "{e}"
        );
        let mut sx = sx;
        sx.reload().unwrap();
        assert!(sx.lock_checked().is_ok());
    }
}
