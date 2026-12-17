# stackr 1.0 multi-provider engine (Linux)

- Change: `0040-1-0-multi-provider-engine` · Issue: #40 · Type: feat
- Branch: `1.0.0`
- Status: Approved
- Created: 2026-12-12
- Review: Claude APPROVE-WITH-FIXES · Cursor DISAGREE→patched · Forge FIX-PLAN-FIRST→patched (2026-12-12)

## Summary

Linux-first multi-provider declarative engine on branch `1.0.0`: harden loopback mutate + stop false adopt claims first; then Provider trait; then host scan / prefs / cache / non-package apps / apt repos; plus source install with pinned ref. macOS/Windows later.

**Versioning note:** schemas land as additive on the `1.0.0` branch. Published tags stay on the 0.x line (`0.7`/`0.8`/`0.9`) until schemas soak; a real `v1.0.0` cut is an explicit later ship step (override `version-bump` 0.x major rule then).

## Problem

1. `Platform` is only os+arch; no distro/manager awareness or first-run defaults.
2. Sources are a hardcoded enum; adding managers requires touching every match site.
3. `adopt` claims `Kind::Unknown` as managed (#29 M0) so apt-owned tools get nix check/update.
4. Download cache is basename-keyed beside the app md — unsafe across VMs/containers.
5. Non-package layouts (folder, Compose) are second-class shell hacks.
6. Loopback webui mutate + mcp-server have no auth/Origin/Host checks; many mutate routes beyond `/api/run`; webui accepts `sudoPassword` over HTTP/WS.
7. `install.sh` only installs release binaries — no source/branch path.
8. Core apps `nix.md` / `cursor.md` still use `curl | sh`.

## Goals

- R1–R14 on Linux.
- Keep: one Markdown app file, probed installed-ness, core returns plans / never prompts, surgical frontmatter edits.

## Non-goals

- macOS / Windows providers (later).
- Renaming product to APM.
- Fuzzy cross-manager name resolution (Repology).
- Auto-bootstrap of missing managers under `--yes` without `--bootstrap`.
- #29 M3 opt-in auto-adopt (backlog after R6; named so it is not silent-dropped).

## Locked decisions

1. Name stays `stackr` / `stackr-core`.
2. Ship lane is `development` (former `1.0.0` tip fast-forwarded); the single PR into `main` stays draft until Flint reviews.
3. Forge implements; Flint reviews.
4. Adopted uninstall = release claim only (forever default).
5. `--yes` may run `sudo apt-get --only-upgrade` only when `apt ∈ providers.allow_sudo` **and** loopback mutate auth (R2) has shipped.
6. **No `curl | sh` in any core app** (managers and non-managers). Exceptions need an ADR.
7. `--yes` never bootstraps absent managers unless `--bootstrap <list>`.
8. Overrides in `config/apps/<id>.yml` only; allowlisted; **no shell** in override YAML.
9. Folder source type id: `dir`.
10. Host facts → `$STACKR_DIR/cache/host.json` (`0600`) keyed by machine id fingerprint; prefs → `stackr.yml` `providers:`.
11. Explicit per-provider coordinates; no silent cross-manager / cross-tier fallback.
12. Rootful Docker / `docker` group = root-equivalent; Compose lint **hard-fails** (not warn).
13. Source install requires resolved git SHA printed; prefer `STACKR_REF` pin; HTTPS-only clone; unsigned warning.
14. One integrator owns `CHANGELOG.md` / `plan.md` / `status.md` merges — parallel lanes do not edit those files.

## Requirements

### Security foundation (ship first)

- R2 Every mutating webui surface requires per-boot bearer token + loopback Host + Origin checks: `/api/run`, WS `/ws/run`, SSE/`run-stream`, **and** `stackr-yml.put`, `user-config.put`, `config/mcp-server.*`, `services/*`, any other non-GET `/api/**` and `/ws/**`. Prefer one Nitro middleware. Token via launcher-readable `0600` file under `$STACKR_DIR/run/`; **no unauthenticated token-mint HTTP endpoint** that any loopback client can call. mcp-server: same token/Host rules; bounded request read; size cap. `sudoPassword`: not in plain HTTP POST body after this change — WS-only with token+Origin, never logged/persisted. Per-command flag allowlists (no arbitrary `--flag`).
- R3 `adopt` refuses `Kind::Unknown` on claim **and** reinstall-without-proof paths; state untouched; doctor Release clears false `installed_by_stackr`. Interim: script/repo/apt stay Unknown → refuse claim; point users to `--reinstall` (recipe path) or wait for R6/`--allow-unmanaged` (R13).
- R14 Replace `curl | sh` in `nix.md` and `cursor.md` (and any other core app) with pinned download + SHA-256 verify (through cache once R10 exists).

### Install

- R1 `install.sh` release path unchanged by default. Source mode: `STACKR_SOURCE=1`, `STACKR_BRANCH` (default `main`), optional `STACKR_REPO` (HTTPS only), optional `STACKR_REF` (commit SHA pin). Print resolved SHA; warn unsigned; CLI only (no gui archive). **Depends on R2+R3 landing first** (or same release train after G0).

### Engine

- R4 `Provider` trait in `provider/` with at least: `id`, `kind`, `trust_tier`, `capabilities`, `supports_host`, `detect_manager`, `validate`, `plan_ops` → same `Cmd`/`Resolved` as today, `probe_installed`, `check_latest`, `detect_owner` (optional), `cache_descriptors`, `requires_sudo`. All 10 current `Source` variants wrap behind it; YAML schema 1 unchanged. Acceptance: golden `plan --json` / resolved commands snapshot for core fixture apps before/after. A new fixture provider must not require planner/check/exec `match` edits.
- R5 `state.json` schema 2: keep writing `installed_by_stackr` for old readers; add `how: installed|adopted|legacy-unknown`, `owner: { provider, package, ref? }`. Unknown newer schema → read-only. Migrate v1 → `how: legacy-unknown` until redetected. Never auto recipe-uninstall `legacy-unknown`. JSON consumers: CLI, gui, webui, MCP — stay compatible.
- R6 apt + nix `detect_owner` + owner-routed check/update; adopted uninstall = release only; absolute PM argv; package name charset validated. Split: detect+check before sudo update if needed.
- R13 Bare-bin / unmanaged adopt (`--allow-unmanaged`) = #29 M2 (after R6). Auto-adopt (#29 M3) stays backlog/non-goal for this change.

### Host / prefs / wizard

- R7 `HostProfile` fields: `os`, `arch`, `distro{id,id_like,version_id,codename}`, `libc`, `env` (bare|container|wsl|vm), `desktop`, `system_manager`, `managers{}`, `machine_key`, `scanned_at`. Rescan when `machine_key` mismatches. Commands: `stackr host scan [--json]`; compact host header on `stackr list` or new `stackr status` (pick one in T6; do not duplicate `list`).
- R8 `providers:{enabled,prefer,allow_sudo,min_trust}` + schema-2 optional `sources:` map beside legacy `source:`. Resolution: per-app override → prefer list → recipe order; filter by enabled + host + min_trust; **no silent fallback**. Non-interactive defaults: detected user-level managers only, `allow_sudo: []`, cache on.
- R9 `stackr init` writes `providers:` (ADR exception to “CLI doesn’t write stackr.yml” beyond skills). Distinct from `stackr setup` (app enablement). Verified nix bootstrap uses R10 cache; `--bootstrap` required for absent managers.

### Cache

- R10 `$STACKR_CACHE_DIR` CAS: `blobs/sha256/<ab>/<hash>`, index URL/pkg → digest + `HostAbi`, atomic temp+fsync+rename, `0600`, size cap, https-only redirects, verify on write **and** read. Shared/`:ro` mounts supported. Trust: recipe checksum required for shared-cache admission; else local-only. Wire: direct downloads first, then npm/cargo env cache dirs + nix `file://` substituter (else VM-rerun goal fails). CLI: `stackr cache status|verify|prune`. Land before R9 bootstrap and before R12 downloaders.

### Non-package + Linux PMs

- R11 `dir` (probe: path exists + exposes/version); `compose` (probe: compose file + `compose config`; services via stackr-services; lint hard-fail: privileged, docker.sock, host net/pid/ipc, dangerous binds); extend existing `repo` with runtime presets (`npm ci --ignore-scripts` default). Overrides: `provider|local|external` only. `stackr app add` args defined in task T9.
- R12 Exact 1.0 Linux system providers: **apt (done), dnf, pacman, apk**. One task per manager after host scan. Apt repo/keyring (#28) **separate task**: fingerprint pin, `/etc/apt/keyrings` + `signed-by`, reject `trusted=yes`/http unsigned, no `apt-key`, ref-counted state, never add repo under bare `--yes`.

## Acceptance criteria

- [ ] R2: every mutate route rejects missing token / bad Host / bad Origin; tests per route class; no public token-mint endpoint.
- [ ] R3: apt-like path + nix recipe → adopt refuses; state unchanged; doctor Release works.
- [ ] R14: `nix.md` / `cursor.md` have no pipe-to-sh; pin+hash path tested.
- [ ] R1: source install with `STACKR_REF` prints SHA; HTTPS enforced; release path untouched.
- [ ] R4: suite green + golden plan snapshots unchanged for fixtures.
- [ ] R5–R6: adopt apt-owned → owner apt; update plan apt; uninstall forgets only; v1 state migrates.
- [ ] R7–R9: host scan JSON; init writes prefs; `--yes` alone does not bootstrap nix.
- [ ] R10: tamper refused; `:ro` hydrate; nix/npm cache reuse documented+tested at least for direct+npm or nix.
- [ ] R11: dir/compose add+validate; Compose privileged hard-fail; override badge.
- [ ] R12: dnf/pacman/apk fixture tests; apt repo fingerprint mismatch refuses.

## Design notes

### Provider trait (contract for T4)

```rust
pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    fn kind(&self) -> ProviderKind;
    fn trust_tier(&self) -> TrustTier;
    fn capabilities(&self) -> ProviderCaps;
    fn supports_host(&self, host: &HostProfile) -> bool;
    fn detect_manager(&self, host: &HostProfile, ctx: &ProbeCtx) -> ManagerStatus;
    fn bootstrap_app(&self, host: &HostProfile) -> Option<&'static str> { None }
    fn detect_owner(&self, realpath: &Path, ctx: &ProbeCtx) -> Option<Owner> { None }
    fn validate(&self, spec: &ProviderSpec<'_>) -> Vec<String>;
    fn plan_ops(&self, spec: &ProviderSpec<'_>, ctx: &PlanCtx) -> Result<ResolvedOps>;
    fn probe_installed(&self, spec: &ProviderSpec<'_>, ctx: &ProbeCtx) -> Result<ProbeResult>;
    fn check_latest(&self, spec: &ProviderSpec<'_>, client: &dyn RegistryClient) -> Result<Option<String>>;
    fn cache_descriptors(&self, spec: &ProviderSpec<'_>, host: &HostProfile) -> Vec<CacheDescriptor> { vec![] }
    fn requires_sudo(&self, spec: &ProviderSpec<'_>, action: Action, host: &HostProfile) -> bool;
}
```

### Security gates

- **G0:** R2 + R3 green before merge of R1/R4 feature work into `1.0.0`.
- **G1:** R4 pure refactor + R1 with SHA pin.
- **G2:** R5/R6 + R10 before R9 bootstrap and R12.
- **G3:** R14 + R9 + R11 Compose lint.
- **G4:** R12 apt repos.
- **G5:** Flint full-branch review + SPEC merge.

## Impact on SPEC.md

§1 glossary; §2 layout; §3 providers/cache; §4.3 providers + dir/compose; §5 state v2; §6 planner; §7 doctor; new host/init/cache commands; §11/§16 security + root policy; ADR for init writing `providers:` and for any curl|sh exception.

## Open questions

None — reviewer fixes applied above.
