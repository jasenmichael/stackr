# Proposed body for draft release PR #34 (`development` → `main`, title `release v0.6.1`)

**Do not paste into the live PR until Brobot says E2E is done and `fix/cli-archive-guards` + `docs/v0.6.1-doc-audit` have merged into `development`.** Refresh the commit list to tip after those merges.

## Summary

- **fix:** Lock CLI release assets to short names only (`stackr-<arch>-linux|darwin.tar.gz`). `rename-cli-archives.sh` refuses leftover **CLI** rust-triple / `stackr-cli-*` archives (leftover globs do not match package archives such as `stackr-mcp-…-apple-darwin.tar.gz`); requires all four short CLI archives via shared `scripts/cli-archive-names.sh` before publish; `install.sh`, npm, and `stackr update stackr` share `Platform::cli_archive_name`; `check-cli-archive-contract.sh` + npm/Rust/install_sh tests run in `mise run lint`.
- Pre-short-name binaries must reinstall once via `install.sh` / npm / cargo (v0.6.0 assets are already short; cutoff is v0.4.x and older).
- Synced `main` (v0.6.0) into `development` before this cut.
- Docs audit on `docs/v0.6.1-doc-audit`: tip-accurate changelog/SPEC/ROADMAP/docs/agents/skills/AGENTS for the v0.6.1 ship set (MCP `status` documented as list-equivalent; no `stackr status` CLI).

## Merge when

Local E2E (Brobot / Founder) is green, Flint M1/M2 (`fix/cli-archive-guards`) and the docs audit branch are on `development`, and you want Actions + the Version/Release jobs. Prefer a **merge commit**. Keep the `fix:` lines below so `.github/workflows/version.yml` bumps.

## Local E2E (copy-paste)

```sh
# quick
./tests/e2e/core-apps/run.sh
# full
E2E_FULL=1 ./tests/e2e/core-apps/run.sh
```

## Test plan

- [ ] **Local E2E quick**
- [ ] **Local E2E full**
- [x] `mise run lint` / `mise run test` (pre-push on development)
- [ ] After merge: release assets are short names only (no CLI `*-unknown-linux-musl` / `stackr-cli-*`); package archives may keep cargo-dist names; all four `stackr-<arch>-linux|darwin.tar.gz` present
- [ ] Flint M1/M2 merged (`e96a8506`, `1b594c9c` or successors)
- [ ] Docs audit merged (`docs/v0.6.1-doc-audit`)

## Changelog

### Fixed

- fix(release): lock short CLI archive names end-to-end (`rename` refuse leftovers; install/npm/self-update contract + lint tests)
- fix(release): rewrite GitHub notes after short CLI archive names
- fix(release): anchor leftover CLI archive check to CLI names (package archives keep cargo-dist names) — **pending** `fix/cli-archive-guards` M1
- fix(release): require all four short CLI archives after rename (`cli-archive-names.sh`) — **pending** `fix/cli-archive-guards` M2

### Docs (audit; not release-bumping alone)

- Seal 0.5.0 / 0.6.0 changelog sections; Unreleased = v0.6.1 only; tip-accuracy → PR #34
- Match stack add/sync flags, E2E_FULL app set, mise lint vs CI lint, cargo `--manifest-path`, troubleshoot (no fake `stackr status`), MCP status ↔ `list`

## Commits

### On `origin/development` tip `23311c43` (since `v0.6.0`)

- 23311c43 merge(main): sync v0.6.0 into development
- e0bd88e4 fix(release): lock short CLI archive names end-to-end
- 81d758de fix(release): lock short CLI archive names end-to-end
- dcefe647 docs(decisions): note release-notes rewrite for short CLI names
- 9655374c fix(release): rewrite GitHub notes after short CLI archive names
- dc9d6168 merge(main): sync v0.5.0 into development
- f5b153ac merge(main): resolve squash conflicts; keep Node version-bump
- 43d15c8b fix(release): move version bump to Node; drop stackr release
- 7bf99160 fix(release): detect feat/fix in GitHub squash bodies
- 4cb6a55f ci: block push until lint and unit tests pass
- 2d74917b fix(core): merge identical skills-block if arms for clippy
- 99155881 style: rustfmt for CI lint job
- 14adfb1c docs(e2e): sync changelog and testing notes to tip
- b791f0d3 fix(e2e): adopt unowned apps from doctor output
- c6ae1427 chore(e2e): print PASS/FAIL at end of run
- 9ca14396 fix(e2e): doctor only scopes keep-set; drop jq adopt
- bc5eec5f fix(e2e): scope enabled apps; adopt unowned PATH
- 98ffc14a fix(e2e): replace-all sync + stop cascade on fail
- 9e1a13a3 fix(cursor): probe agent --version, not AppImage
- 8fb00e91 chore(core-apps): drop fzf lazygit neovim tmux
- 3ca4f35e fix(cursor): use Cursor agent installer, not xAI Grok
- b3fa7d5a docs(skills): drop crate symlink; skills live at repo root
- 4a4d7e37 fix(nix): use nix profile add instead of deprecated install
- 4e7e9937 docs: close remaining skills: / embed wording gaps
- 8d5679c9 docs: finish tip hygiene for skills + Settings wording
- 54043818 docs(release): sync tip bookkeeping for skills + Flint UI
- 2cbf8819 chore(change): archive 0024; accept ADR 0005
- 1a52fa39 ui: flint interface pass (webui mobile + density) (#26)
- d77e7f2e refactor(skills): manage via npx skills + stackr.yml (#25)
- 73903ef2 fix(release): drop -cli from short GitHub CLI archive names
- d40cc09c fix(release): short CLI archive names stackr-cli-<arch>-linux|darwin
- *(earlier v0.5.0-era commits on the same PR history — keep full list from `git log v0.6.0..development` at paste time)*

### Pending merge before paste (refresh tip)

**Flint `fix/cli-archive-guards`:**

- 1b594c9c fix(release): require all four short CLI archives after rename
- e96a8506 fix(release): anchor leftover CLI archive check to CLI names

**Docs `docs/v0.6.1-doc-audit` (refresh with `git log origin/development..HEAD --oneline`; last listed tip may lag by one bookkeeping commit):**

- c34147b5 docs(release): refresh proposed PR #34 docs commit list
- 8f59ece0 docs(release): Flint M1/M2 changelog + tip PR #34 body
- 58fa5426 docs(development): say what mise run lint runs and that CI lint is fmt+clippy only
- 684c03fc docs(change): archive shipped flint interface pass as 0025
- 439540fb docs(agents): point the tip-accuracy rule at the current release PR, not #23
- 54d4ec55 docs(testing): list the real E2E_FULL app set instead of "every sudo-free app"
- 4e4db67c docs(skills): drop nonexistent `stackr status` from troubleshoot flow
- 9e84b8a1 docs: give repo-root cargo commands --manifest-path src/Cargo.toml
- 987ef1d1 docs(decisions): list flatpak in the nix core-app catalog row
- ba567c2a docs(release): name v0.4.x as the pre-short-name cutoff; fix docker pin example
- 33b47d7d docs(roadmap): last tag v0.6.0; tip is the v0.6.1 cut
- 0c01d179 docs(changelog): seal 0.5.0 and 0.6.0; Unreleased holds only v0.6.1 work
- 597efc1e docs(cli): match stack add/sync flags to the CLI
