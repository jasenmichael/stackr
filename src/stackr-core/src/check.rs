//! Latest-version lookups (§8.3): registry client, cache, check results.

use crate::error::Result;
use crate::fsutil::write_atomic;
use crate::source::CheckSpec;
use crate::state::InstallHow;
use crate::version::{self, Comparison};
use crate::{Stackr, parallel_map, probe, runner};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;
use ureq::ResponseExt;

/// Timeout for checks.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(60);
/// Download timeouts: connect, first response, and idle time between reads.
/// There is deliberately no overall cap, so big assets on slow links still finish.
pub const DL_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const DL_RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);
pub const DL_READ_TIMEOUT: Duration = Duration::from_secs(60);

/// A GitHub release asset.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

/// A GitHub release.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// Network access used by checks and built-in installers. Mock it in tests.
pub trait RegistryClient: Send + Sync + std::fmt::Debug {
    /// `GET /repos/{repo}/releases/latest` (tag = None) or `/releases/tags/{tag}`.
    fn github_release(&self, repo: &str, tag: Option<&str>)
    -> std::result::Result<Release, String>;
    /// Latest version of an npm package.
    fn npm_latest(&self, package: &str) -> std::result::Result<String, String>;
    /// Latest stable version of a crate.
    fn crates_latest(&self, package: &str) -> std::result::Result<String, String>;
    /// Latest version of a nixpkgs package on nixhub.io.
    fn nixhub_latest(&self, package: &str) -> std::result::Result<String, String> {
        Err(format!(
            "nixhub lookup for '{package}' is not supported here"
        ))
    }
    /// Download a (small) URL into memory.
    fn download(&self, url: &str) -> std::result::Result<Vec<u8>, String>;
    /// Stream a URL into `out`; returns the byte count.
    fn download_to(
        &self,
        url: &str,
        out: &mut dyn std::io::Write,
    ) -> std::result::Result<u64, String> {
        let b = self.download(url)?;
        out.write_all(&b).map_err(|e| format!("{url}: {e}"))?;
        Ok(b.len() as u64)
    }
}

/// Real HTTP client (ureq + rustls).
#[derive(Debug, Clone)]
pub struct HttpRegistry {
    pub github_api: String,
    pub npm_registry: String,
    pub crates_api: String,
    pub nixhub_api: String,
    pub github_token: Option<String>,
    agent: ureq::Agent,
    dl_agent: ureq::Agent,
}

fn trim_base(s: &str) -> String {
    s.trim_end_matches('/').to_string()
}

impl HttpRegistry {
    /// Defaults, overridable with `STACKR_GITHUB_API`, `STACKR_NPM_REGISTRY`,
    /// `STACKR_CRATES_API`, `STACKR_NIXHUB_API`. The token comes from the env var named by `github_token_env`.
    pub fn from_env(github_token_env: &str) -> HttpRegistry {
        let var = |k: &str, d: &str| trim_base(&std::env::var(k).unwrap_or_else(|_| d.to_string()));
        let mut r = HttpRegistry::new(
            &var("STACKR_GITHUB_API", "https://api.github.com"),
            &var("STACKR_NPM_REGISTRY", "https://registry.npmjs.org"),
            &var("STACKR_CRATES_API", "https://crates.io"),
            std::env::var(github_token_env)
                .ok()
                .filter(|t| !t.is_empty()),
        );
        r.nixhub_api = var("STACKR_NIXHUB_API", "https://search.devbox.sh");
        r
    }

    pub fn new(github: &str, npm: &str, crates: &str, token: Option<String>) -> HttpRegistry {
        let ua = format!(
            "stackr/{} (+https://github.com/jasenmichael/stackr)",
            crate::coresync::STACKR_VERSION
        );
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(CHECK_TIMEOUT))
            .user_agent(ua.clone())
            .save_redirect_history(true)
            .build();
        let dl_config = ureq::Agent::config_builder()
            .timeout_connect(Some(DL_CONNECT_TIMEOUT))
            .timeout_recv_response(Some(DL_RESPONSE_TIMEOUT))
            .timeout_per_read(Some(DL_READ_TIMEOUT))
            .user_agent(ua)
            .save_redirect_history(true)
            .build();
        HttpRegistry {
            github_api: trim_base(github),
            npm_registry: trim_base(npm),
            crates_api: trim_base(crates),
            nixhub_api: "https://search.devbox.sh".into(),
            github_token: token,
            agent: ureq::Agent::new_with_config(config),
            dl_agent: ureq::Agent::new_with_config(dl_config),
        }
    }

    /// The GitHub token is only ever sent over https.
    fn token_for(&self, url: &str) -> Option<&str> {
        self.github_token
            .as_deref()
            .filter(|_| url.starts_with("https://"))
    }

    fn get_json(&self, url: &str, github: bool) -> std::result::Result<serde_json::Value, String> {
        crate::download::validate_download_url(url)?;
        let mut req = self.agent.get(url).header("Accept", "application/json");
        if github {
            req = req
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28");
            if let Some(t) = self.token_for(url) {
                req = req.header("Authorization", &format!("Bearer {t}"));
            }
        }
        let mut resp = req.call().map_err(|e| describe(url, e))?;
        validate_response_urls(url, &resp)?;
        resp.body_mut()
            .read_json()
            .map_err(|e| format!("{url}: bad JSON: {e}"))
    }
}

/// Percent-encode a URL path segment (tags come from user pins).
pub fn url_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn describe(url: &str, e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403 | 429) => {
            format!("{url}: rate limited (HTTP 403/429); set GITHUB_TOKEN (see github_token_env)")
        }
        ureq::Error::StatusCode(c) => format!("{url}: HTTP {c}"),
        other => format!("{url}: {other}"),
    }
}

fn validate_response_urls(
    url: &str,
    response: &ureq::http::Response<ureq::Body>,
) -> Result<(), String> {
    crate::download::validate_download_url(url)?;
    let started_https = url.starts_with("https://");
    let redirects = response
        .get_redirect_history()
        .unwrap_or_else(|| std::slice::from_ref(response.get_uri()));
    for redirect in redirects {
        let redirect = redirect.to_string();
        crate::download::validate_download_url(&redirect)?;
        if started_https && !redirect.starts_with("https://") {
            return Err(format!(
                "refusing HTTPS downgrade redirect: {url} -> {redirect}"
            ));
        }
    }
    Ok(())
}

impl RegistryClient for HttpRegistry {
    fn github_release(
        &self,
        repo: &str,
        tag: Option<&str>,
    ) -> std::result::Result<Release, String> {
        if !crate::registry::valid_repo(repo) {
            return Err(format!(
                "invalid GitHub repo '{repo}' (expected owner/repo)"
            ));
        }
        let tag = tag.map(url_segment);
        let tag = tag.as_deref();
        let url = match tag {
            None => format!("{}/repos/{repo}/releases/latest", self.github_api),
            Some(t) => format!("{}/repos/{repo}/releases/tags/{t}", self.github_api),
        };
        let v = self.get_json(&url, true)?;
        serde_json::from_value(v).map_err(|e| format!("{url}: unexpected release JSON: {e}"))
    }

    fn npm_latest(&self, package: &str) -> std::result::Result<String, String> {
        let url = format!("{}/{package}/latest", self.npm_registry);
        let v = self.get_json(&url, false)?;
        v.get("version")
            .and_then(|x| x.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("{url}: no version field"))
    }

    fn crates_latest(&self, package: &str) -> std::result::Result<String, String> {
        let url = format!("{}/api/v1/crates/{package}", self.crates_api);
        let v = self.get_json(&url, false)?;
        let c = v
            .get("crate")
            .ok_or_else(|| format!("{url}: no crate field"))?;
        c.get("max_stable_version")
            .and_then(|x| x.as_str())
            .or_else(|| c.get("newest_version").and_then(|x| x.as_str()))
            .map(str::to_string)
            .ok_or_else(|| format!("{url}: no version field"))
    }

    fn nixhub_latest(&self, package: &str) -> std::result::Result<String, String> {
        let url = format!(
            "{}/v2/resolve?name={}&version=latest",
            self.nixhub_api,
            url_segment(package)
        );
        let v = self.get_json(&url, false)?;
        v.get("version")
            .and_then(|x| x.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("{url}: no version field"))
    }

    fn download(&self, url: &str) -> std::result::Result<Vec<u8>, String> {
        let mut v = Vec::new();
        self.download_to(url, &mut v)?;
        Ok(v)
    }

    fn download_to(
        &self,
        url: &str,
        out: &mut dyn std::io::Write,
    ) -> std::result::Result<u64, String> {
        crate::download::validate_download_url(url)?;
        let mut req = self.dl_agent.get(url);
        if url.starts_with(&self.github_api)
            && let Some(t) = self.token_for(url)
        {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
        let mut resp = req.call().map_err(|e| describe(url, e))?;
        validate_response_urls(url, &resp)?;
        let mut r = resp.body_mut().with_config().limit(u64::MAX).reader();
        std::io::copy(&mut r, out).map_err(|e| format!("{url}: {e}"))
    }
}

/// One cached lookup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CacheEntry {
    pub spec: String,
    pub latest: String,
    pub checked_at: chrono::DateTime<chrono::Utc>,
}

/// `cache/checks.json`: app id -> entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckCache {
    #[serde(default)]
    pub apps: BTreeMap<String, CacheEntry>,
}

impl CheckCache {
    pub fn load(path: &Path) -> CheckCache {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let b = serde_json::to_vec_pretty(self).map_err(|e| crate::Error::Other(e.to_string()))?;
        write_atomic(path, &b)
    }
    /// Fresh entry for (id, spec) within ttl.
    pub fn fresh(&self, id: &str, spec: &str, ttl: Duration) -> Option<&CacheEntry> {
        let e = self.apps.get(id)?;
        let age = chrono::Utc::now().signed_duration_since(e.checked_at);
        (e.spec == spec && age.num_seconds() >= 0 && (age.num_seconds() as u64) < ttl.as_secs())
            .then_some(e)
    }
}

/// Outcome of checking one app.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckStatus {
    UpToDate,
    UpdateAvailable,
    /// Not semver-comparable and different.
    Differs,
    /// Installed version is newer than latest.
    Ahead,
    /// current matches pin: skipped.
    Pinned,
    NotInstalled,
    /// Installed but its version couldn't be read.
    UnknownVersion,
    NoCheck,
    Failed,
}

/// Result for one app.
#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    pub id: String,
    pub current: Option<String>,
    pub latest: Option<String>,
    pub pin: Option<String>,
    pub status: CheckStatus,
    pub cached: bool,
    pub message: Option<String>,
}

impl CheckResult {
    /// Whether `update` should act on this result.
    pub fn has_update(&self) -> bool {
        matches!(
            self.status,
            CheckStatus::UpdateAvailable | CheckStatus::Differs
        )
    }
}

/// Look up the latest version for a spec (network or shell).
pub fn lookup(
    spec: &CheckSpec,
    client: &dyn RegistryClient,
    shell: &str,
    cwd: &Path,
    env: &runner::Env,
    custom_regex: Option<&str>,
) -> std::result::Result<String, String> {
    match spec {
        CheckSpec::Github(repo) => client
            .github_release(repo, None)
            .map(|r| version::from_tag(&r.tag_name)),
        CheckSpec::Npm(p) => client.npm_latest(p).map(|v| version::normalize(&v)),
        CheckSpec::Crates(p) => client.crates_latest(p).map(|v| version::normalize(&v)),
        CheckSpec::Nixhub(p) => client.nixhub_latest(p).map(|v| version::normalize(&v)),
        CheckSpec::Shell(script) => {
            let (prog, args) = runner::shell_args(shell, script);
            let argv: Vec<&str> = args.iter().map(String::as_str).collect();
            let c = runner::capture(&prog, &argv, Some(cwd), env, Some(CHECK_TIMEOUT))
                .map_err(|e| format!("check command: {e}"))?;
            if c.timed_out {
                return Err("check command timed out".into());
            }
            if !c.success() {
                return Err(format!("check command exited with {:?}", c.code));
            }
            version::extract(&c.stdout, &c.stderr, custom_regex)
                .ok_or_else(|| "check command printed no version".to_string())
        }
    }
}

/// GitHub repo of stackr itself (`stackr check stackr`).
pub const STACKR_REPO: &str = "jasenmichael/stackr";
/// Reserved id.
pub const SELF_ID: &str = crate::app::RESERVED_ID;

impl Stackr {
    /// `stackr check stackr`: running version vs latest GitHub release.
    pub fn check_self(&self) -> CheckResult {
        let current = crate::coresync::STACKR_VERSION.to_string();
        let mut r = CheckResult {
            id: SELF_ID.into(),
            current: Some(current.clone()),
            latest: None,
            pin: None,
            status: CheckStatus::Failed,
            cached: false,
            message: None,
        };
        match self.client.github_release(STACKR_REPO, None) {
            Ok(rel) => {
                let latest = version::from_tag(&rel.tag_name);
                r.status = match version::compare(&current, &latest) {
                    Comparison::UpToDate => CheckStatus::UpToDate,
                    Comparison::UpdateAvailable => CheckStatus::UpdateAvailable,
                    Comparison::Ahead => CheckStatus::Ahead,
                    Comparison::Differs => CheckStatus::Differs,
                };
                r.latest = Some(latest);
            }
            Err(e) => r.message = Some(format!("check failed: {e}")),
        }
        r
    }

    fn cache_path(&self) -> std::path::PathBuf {
        self.layout.cache().join("checks.json")
    }

    /// Latest version from the cache only (any age).
    pub fn cached_latest(&self, id: &str) -> Option<String> {
        let app = self.registry.apps.get(id)?;
        let key = match self
            .state
            .apps
            .get(id)
            .filter(|record| record.how == InstallHow::Adopted)
            .and_then(|record| record.owner.as_ref())
        {
            Some(owner) => {
                crate::provider::by_id(&owner.provider)
                    .and_then(|provider| provider.validate_owner(owner).ok())?;
                format!("owner:{}:{}", owner.provider, owner.package)
            }
            None => self.resolve_app_def(id, &app.def).ok()?.check?.key(),
        };
        let cache = CheckCache::load(&self.cache_path());
        cache
            .apps
            .get(id)
            .filter(|entry| entry.spec == key)
            .map(|e| e.latest.clone())
    }

    /// Check apps. Empty `ids` = enabled + installed apps.
    pub fn check(&self, ids: &[String], refresh: bool) -> Result<Vec<CheckResult>> {
        self.check_with(ids, refresh, false)
    }

    /// Like [`Stackr::check`]; `ignore_pin` also checks apps sitting on their pin.
    pub fn check_with(
        &self,
        ids: &[String],
        refresh: bool,
        ignore_pin: bool,
    ) -> Result<Vec<CheckResult>> {
        let explicit = !ids.is_empty();
        let candidates: Vec<String> = if explicit {
            for id in ids {
                self.app(id)?;
            }
            ids.to_vec()
        } else {
            self.registry
                .apps
                .values()
                .filter(|a| a.def.enabled)
                .map(|a| a.id.clone())
                .collect()
        };
        let mut cache = CheckCache::load(&self.cache_path());
        let ttl = self.settings.check_ttl;
        let ctx = self.probe_ctx();
        let client = self.client();
        let cache_ro = cache.clone();
        let results: Vec<(CheckResult, Option<CacheEntry>)> =
            parallel_map(&candidates, self.settings.jobs, |id| {
                self.check_one(
                    id,
                    refresh,
                    ignore_pin,
                    &cache_ro,
                    ttl,
                    &ctx,
                    client.as_ref(),
                )
            });
        let mut out = Vec::new();
        for (r, entry) in results {
            if let Some(e) = entry {
                cache.apps.insert(r.id.clone(), e);
            }
            if !explicit && r.status == CheckStatus::NotInstalled {
                continue;
            }
            out.push(r);
        }
        if std::fs::create_dir_all(self.layout.cache()).is_ok() {
            let _ = cache.save(&self.cache_path());
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn check_one(
        &self,
        id: &str,
        refresh: bool,
        ignore_pin: bool,
        cache: &CheckCache,
        ttl: Duration,
        ctx: &probe::ProbeCtx,
        client: &dyn RegistryClient,
    ) -> (CheckResult, Option<CacheEntry>) {
        let mut res = CheckResult {
            id: id.to_string(),
            current: None,
            latest: None,
            pin: None,
            status: CheckStatus::NotInstalled,
            cached: false,
            message: None,
        };
        let Some(app) = self.registry.apps.get(id) else {
            res.status = CheckStatus::Failed;
            res.message = Some("invalid app definition".into());
            return (res, None);
        };
        res.pin = app.def.pin.clone();
        let r = match self.resolve_app_def(id, &app.def) {
            Ok(resolved) => resolved,
            Err(error) => {
                res.status = CheckStatus::Failed;
                res.message = Some(error.to_string());
                return (res, None);
            }
        };
        let adopted_owner = self
            .state
            .apps
            .get(id)
            .filter(|record| record.how == InstallHow::Adopted)
            .and_then(|record| record.owner.clone());
        let installed = if adopted_owner.is_some() {
            probe::exposes_installed(app, ctx)
        } else {
            probe::is_installed(app, &r, ctx)
        };
        if !installed {
            return (res, None);
        }
        let owner_provider = match adopted_owner.as_ref() {
            Some(owner) => match crate::provider::by_id(&owner.provider) {
                Some(provider) => {
                    if let Err(error) = provider.validate_owner(owner) {
                        res.status = CheckStatus::Failed;
                        res.message = Some(format!("check failed: {error}"));
                        return (res, None);
                    }
                    Some(provider)
                }
                None => {
                    res.status = CheckStatus::Failed;
                    res.message = Some(format!(
                        "check failed: unknown owner provider '{}'",
                        owner.provider
                    ));
                    return (res, None);
                }
            },
            None => None,
        };
        res.current = match (adopted_owner.as_ref(), owner_provider) {
            (Some(owner), Some(provider)) => match provider.current_version(owner, ctx) {
                Ok(Some(version)) => Some(version),
                Ok(None) => probe::probe_version(app, &r, ctx).version,
                Err(error) => {
                    res.status = CheckStatus::Failed;
                    res.message = Some(format!("check failed: {error}"));
                    return (res, None);
                }
            },
            _ => probe::probe_version(app, &r, ctx).version,
        };
        // pinned and current == pin: skip, no network
        if let (Some(cur), Some(pin), false) = (&res.current, &app.def.pin, ignore_pin)
            && version::matches_pin(cur, pin)
        {
            res.status = CheckStatus::Pinned;
            return (res, None);
        }
        let spec = if adopted_owner.is_none() {
            match r.check.clone() {
                Some(spec) => Some(spec),
                None => {
                    res.status = CheckStatus::NoCheck;
                    return (res, None);
                }
            }
        } else {
            None
        };
        let key = match adopted_owner.as_ref() {
            Some(owner) => format!("owner:{}:{}", owner.provider, owner.package),
            None => spec.as_ref().map(CheckSpec::key).unwrap_or_default(),
        };
        let mut new_entry = None;
        let latest = match (!refresh).then(|| cache.fresh(id, &key, ttl)).flatten() {
            Some(e) => {
                res.cached = true;
                e.latest.clone()
            }
            None => {
                let env = runner::Env {
                    path: ctx.path.clone(),
                    vars: runner::app_env(
                        &ctx.stackr_dir,
                        &app.id,
                        &app.dir,
                        app.def.pin.as_deref(),
                        None,
                    ),
                };
                let checked = match (adopted_owner.as_ref(), owner_provider, spec.as_ref()) {
                    (Some(owner), Some(provider), _) => provider.check_latest(owner, ctx, client),
                    (None, _, Some(spec)) => lookup(
                        spec,
                        client,
                        &ctx.shell,
                        &app.dir,
                        &env,
                        app.def.version_regex.as_deref(),
                    )
                    .map(Some),
                    _ => Ok(None),
                };
                match checked {
                    Ok(Some(v)) => {
                        new_entry = Some(CacheEntry {
                            spec: key,
                            latest: v.clone(),
                            checked_at: chrono::Utc::now(),
                        });
                        v
                    }
                    Ok(None) => {
                        res.status = CheckStatus::NoCheck;
                        return (res, None);
                    }
                    Err(e) => {
                        res.status = CheckStatus::Failed;
                        res.message = Some(format!("check failed: {e}"));
                        return (res, None);
                    }
                }
            }
        };
        res.latest = Some(latest.clone());
        res.status = match &res.current {
            None => CheckStatus::UnknownVersion,
            Some(cur) => match version::compare(cur, &latest) {
                Comparison::UpToDate => CheckStatus::UpToDate,
                Comparison::UpdateAvailable => CheckStatus::UpdateAvailable,
                Comparison::Ahead => CheckStatus::Ahead,
                Comparison::Differs => CheckStatus::Differs,
            },
        };
        (res, new_entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_ttl_and_spec() {
        let mut c = CheckCache::default();
        c.apps.insert(
            "a".into(),
            CacheEntry {
                spec: "npm:a".into(),
                latest: "1.0.0".into(),
                checked_at: chrono::Utc::now(),
            },
        );
        assert!(c.fresh("a", "npm:a", Duration::from_secs(60)).is_some());
        assert!(c.fresh("a", "npm:b", Duration::from_secs(60)).is_none());
        assert!(c.fresh("a", "npm:a", Duration::from_secs(0)).is_none());
        c.apps.get_mut("a").unwrap().checked_at = chrono::Utc::now() - chrono::Duration::hours(7);
        assert!(
            c.fresh("a", "npm:a", Duration::from_secs(6 * 3600))
                .is_none()
        );
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("checks.json");
        c.save(&p).unwrap();
        assert_eq!(CheckCache::load(&p), c);
    }

    async fn server() -> wiremock::MockServer {
        use wiremock::matchers::{header, method, path};
        use wiremock::{Mock, ResponseTemplate};
        let s = wiremock::MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/o/r/releases/latest"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "tag_name": "v1.4.0",
                "assets": [{"name": "r-linux.tar.gz", "browser_download_url": format!("{}/dl/r-linux.tar.gz", s.uri())}]
            })))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/repos/o/limited/releases/latest"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/@scope/pkg/latest"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"version": "2.0.14"})),
            )
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/crates/ripgrep"))
            .and(header("user-agent", format!("stackr/{} (+https://github.com/jasenmichael/stackr)", crate::coresync::STACKR_VERSION).as_str()))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"crate": {"max_stable_version": "14.1.1", "newest_version": "15.0.0-rc1"}})))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/dl/r-linux.tar.gz"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"bytes".to_vec()))
            .mount(&s)
            .await;
        s
    }

    #[test]
    fn token_only_over_https_and_tags_encoded() {
        let c = HttpRegistry::new("https://api.github.com", "x", "x", Some("tok".into()));
        assert_eq!(c.token_for("https://api.github.com/repos/o/r"), Some("tok"));
        assert_eq!(c.token_for("http://api.github.com/repos/o/r"), None);
        assert_eq!(url_segment("v1.2.3"), "v1.2.3");
        assert_eq!(url_segment("../x?y"), "..%2Fx%3Fy");
        let e = c.github_release("o/r/../../x", None).unwrap_err();
        assert!(e.contains("invalid GitHub repo"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn http_registry_against_mock() {
        let s = server().await;
        let uri = s.uri();
        let res = tokio::task::spawn_blocking(move || {
            let c = HttpRegistry::new(&uri, &uri, &uri, Some("tok".into()));
            let rel = c.github_release("o/r", None).unwrap();
            let lim = c.github_release("o/limited", None).unwrap_err();
            let npm = c.npm_latest("@scope/pkg").unwrap();
            let crates = c.crates_latest("ripgrep").unwrap();
            let missing = c.npm_latest("nope").unwrap_err();
            let dl = c.download(&rel.assets[0].browser_download_url).unwrap();
            (rel, lim, npm, crates, missing, dl)
        })
        .await
        .unwrap();
        assert_eq!(res.0.tag_name, "v1.4.0");
        assert!(res.1.contains("rate limited"));
        assert_eq!(res.2, "2.0.14");
        assert_eq!(res.3, "14.1.1");
        assert!(res.4.contains("HTTP 404"));
        assert_eq!(res.5, b"bytes");
    }
}
