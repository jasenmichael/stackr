# stackr 1.0 multi-provider engine (Linux)

- Change: `0040-1-0-multi-provider-engine` · Issue: #40 · Type: feat
- Branch: `1.0.0`
- Status: Approved
- Created: 2026-12-12

## Summary

Turn stackr into a Linux-first multi-provider declarative engine on branch `1.0.0`: host scan and provider preferences, content-addressed artifact cache, first-class non-package apps (`dir` / `compose` / `repo`), adopt-by-detected-owner (#29), apt repos/keys (#28), hardened loopback APIs, and `install.sh` source+branch install. macOS and Windows providers wait for a later change.

## Problem

1. `Platform` is only os+arch; no distro/manager awareness or first-run defaults.
2. Sources are a hardcoded enum; adding managers requires touching every match site.
3. `adopt` claims `Kind::Unknown` as managed (#29 M0 bug) so apt-owned tools get nix check/update.
4. Download cache is basename-keyed beside the app md — unsafe to share across VMs/containers.
5. Non-package layouts (folder, Compose) are second-class shell hacks.
6. Loopback webui mutate + mcp-server have no auth/Origin/Host checks; webui accepts `sudoPassword` over HTTP.
7. `install.sh` only installs release binaries — no way to curl-install from a git branch (e.g. `1.0.0`).

## Goals

- R1–R12 below on Linux.
- Keep: one Markdown app file, probed installed-ness, core returns plans / never prompts, surgical frontmatter edits.

## Non-goals

- macOS / Windows providers and `TargetOs` backends (later).
- Renaming the product to APM / allpm.
- Fuzzy package-name resolution across managers (Repology-style).
- Auto-bootstrap of missing managers under `--yes` without `--bootstrap`.

## Locked decisions

1. Name stays `stackr` / `stackr-core`.
2. Work lands on branch `1.0.0` (PRs into `1.0.0` stay draft until Forge reviews).
3. Flint implements; Forge reviews (security + code).
4. Adopted uninstall = release claim only (default forever).
5. `--yes` may run `sudo apt-get --only-upgrade` only when `apt ∈ providers.allow_sudo`.
6. No `curl | sh` for built-in manager bootstraps; pin version + SHA-256 (+ signature when upstream provides).
7. `--yes` never bootstraps absent managers unless `--bootstrap <list>`.
8. Overrides live in `config/apps/<id>.yml`; allowlisted fields only; **no shell** in override YAML.
9. Folder source type id: `dir`.
10. Host facts → `$STACKR_DIR/cache/host.json` (`0600`, git-ignored); prefs → `stackr.yml` `providers:`.
11. Explicit per-provider package coordinates; no silent cross-manager / cross-tier fallback.
12. Rootful Docker / `docker` group = root-equivalent privilege in plans and Compose lint.

## Requirements

- R1 `install.sh` (and website docs) support release install (default) **or** source install via `STACKR_SOURCE=1` with `STACKR_BRANCH` (default `main`) and optional `STACKR_REPO`.
- R2 Loopback mutate APIs (`stackr-webui` `/api/run`, WS/SSE run, `stackr-mcp-server`) require a per-boot bearer token and reject bad `Host` / `Origin`.
- R3 `adopt` refuses when ownership cannot be proven (`Kind::Unknown`); doctor offers Release for bad historical claims.
- R4 Extract a `Provider` trait + registry; wrap all existing `Source` variants with zero user-visible behavior change.
- R5 `state.json` schema 2: `how: installed|adopted`, `owner: { provider, package, ref? }`; migrate v1 forward-compatible.
- R6 apt + nix `detect_owner` + owner-routed check/update (#29 M1); adopted uninstall releases claim only.
- R7 `HostProfile` scan + `stackr host scan` / `stackr status`; minimized `cache/host.json`.
- R8 `stackr.yml` `providers:{enabled,prefer,allow_sudo,min_trust}` + schema-2 multi-`sources:` map + resolution engine.
- R9 First-run `stackr init` wizard (CLI); non-interactive safe defaults; verified nix bootstrap (no pipe-to-sh).
- R10 Content-addressed `$STACKR_CACHE_DIR` with SHA-256 verify on write/read; `stackr cache status|verify|prune`; wire direct downloads first.
- R11 Providers `dir`, `compose`, `repo`(+runtime) + override modes `provider|local|external` in `config/apps/<id>.yml`.
- R12 Linux system providers (dnf, pacman, apk as needed) + declarative apt repo/keyring (#28).

## Acceptance criteria

- [ ] R1: `STACKR_SOURCE=1 STACKR_BRANCH=1.0.0` builds and installs CLI to `~/.local/bin` on Linux when cargo+git present; unset source keeps release path.
- [ ] R2: Cross-origin / missing-token mutate requests fail; unit/integration tests cover reject paths.
- [ ] R3: apt jq + nix recipe → adopt refuses; state unchanged; regression test.
- [ ] R4: Full existing suite green after Provider refactor.
- [ ] R5–R6: adopt apt-owned tool → owner apt; check/update plan is apt; uninstall forgets only.
- [ ] R7–R9: host scan JSON; wizard writes providers prefs; `--yes` alone does not bootstrap nix.
- [ ] R10: tampered blob refused; `:ro` cache mount hydrates.
- [ ] R11: `stackr app add` for dir/compose; override badge in list/info; Compose privileged mounts hard-fail validate.
- [ ] R12: apt `.sources` + fingerprint-pinned keyring idempotent; ref-counted cleanup.

## Design notes

See team plan in issue #40 and conversation 2026-12-11. Provider trait lives in `src/stackr-core/src/provider/`. Cache at `$STACKR_CACHE_DIR` or `~/.cache/stackr`. Parallel lanes A–I with clear file ownership.

## Impact on SPEC.md

- §1 glossary (Provider, Host Profile, Override, Cache, Bootstrap, Non-package App)
- §2 layout (`cache/host.json`, `$STACKR_CACHE_DIR`)
- §3 `stackr.yml` `providers:` / `cache:`
- §4.3 sources → providers; add `dir`, `compose`; multi-`sources:`
- §5 `state.json` schema 2
- §6 planner provider selection + bootstrap injection
- §7 doctor host/provider issues
- New: host scan / init / cache commands
- §16 open questions: resolve root-refuse + Linux-first 1.0

## Open questions

None — all locked above.
