# Body for release PR #34 (`development` → `main`, title `release v0.6.1`)

Tip: `b33c4bf3015709e159fce8344e40686bcb056f28` (includes this bookkeeping commit). Compare: [v0.6.0...development](https://github.com/jasenmichael/stackr/compare/v0.6.0...development).

## Summary

- **fix:** Lock CLI release assets to short names only (`stackr-<arch>-linux|darwin.tar.gz`). `rename-cli-archives.sh` refuses leftover **CLI** rust-triple / `stackr-cli-*` archives (leftover globs do not match package archives such as `stackr-mcp-…-apple-darwin.tar.gz`); requires all four short CLI archives via shared `scripts/cli-archive-names.sh` before publish; `install.sh`, npm, and `stackr update stackr` share `Platform::cli_archive_name`; `check-cli-archive-contract.sh` + npm/Rust/install_sh tests run in `mise run lint`.
- Pre-short-name binaries must reinstall once via `install.sh` / npm / cargo (v0.6.0 assets are already short; cutoff is v0.4.x and older).
- Synced `main` (v0.6.0) into `development` before this cut.
- Landed `fix/cli-archive-guards` (M1 `e96a8506`, M2 `1b594c9c`) and `docs/v0.6.1-doc-audit` onto `development`.
- Docs audit: tip-accurate changelog/SPEC/ROADMAP/docs/agents/skills/AGENTS for the v0.6.1 ship set. Website landing signals v0.6.1 and post-0.4.2 guide topics (skills via npx, short CLI archives, structured exposes, nix/flatpak/apt).

## Merge when

Local E2E (Brobot / Founder) is green, CI on this tip is green, and Flint thumbs up. Prefer a **merge commit**. Keep the `fix:` lines below so `.github/workflows/version.yml` bumps. Founder merges; do not merge from agents.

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
- [x] `mise run lint` / `mise run test`
- [ ] After merge: release assets are short names only (no CLI `*-unknown-linux-musl` / `stackr-cli-*`); package archives may keep cargo-dist names; all four `stackr-<arch>-linux|darwin.tar.gz` present
- [x] Flint M1/M2 on `development` (`e96a8506`, `1b594c9c` via merge `9916c72`)
- [x] Docs audit on `development`

## Changelog

### Fixed

- fix(release): lock short CLI archive names end-to-end (`rename` refuse leftovers; install/npm/self-update contract + lint tests)
- fix(release): rewrite GitHub notes after short CLI archive names
- fix(release): anchor leftover CLI archive check to CLI names (package archives keep cargo-dist names)
- fix(release): require all four short CLI archives after rename (`cli-archive-names.sh`)

### Docs (audit; not release-bumping alone)

- Seal 0.5.0 / 0.6.0 changelog sections; Unreleased = v0.6.1 only; tip-accuracy → PR #34
- Match stack add/sync flags, E2E_FULL app set, mise lint vs CI lint, cargo `--manifest-path`, troubleshoot (no fake `stackr status`), MCP status ↔ `list`
- Website: v0.6.1 signal + post-0.4.2 guide topics on the landing page

## Commits

### On `origin/development` since `v0.6.0` (`550136cd`)

- b33c4bf docs(release): refresh PR #34 body after docs land
- 614c49e merge: land docs/v0.6.1-doc-audit onto development
- 002fe59 docs(website): signal v0.6.1 and surface post-0.4.2 guide topics
- e4770aa docs(changelog): mark M1/M2 archive-guard fixes as landed on development
- 55c4c91 docs(release): include tip SHA in proposed PR #34 docs list
- aa909d7 docs(release): refresh proposed PR #34 docs commit list
- 4b9dc41 docs(release): Flint M1/M2 changelog + tip PR #34 body
- 7246e0e docs(development): say what mise run lint runs and that CI lint is fmt+clippy only
- 48a232f docs(change): archive shipped flint interface pass as 0025
- d0acb2a docs(agents): point the tip-accuracy rule at the current release PR, not #23
- ed5a2ff docs(testing): list the real E2E_FULL app set instead of "every sudo-free app"
- e2e9d0c docs(skills): drop nonexistent `stackr status` from troubleshoot flow
- cfce62e docs: give repo-root cargo commands --manifest-path src/Cargo.toml
- 0f11794 docs(decisions): list flatpak in the nix core-app catalog row
- 77a569a docs(release): name v0.4.x as the pre-short-name cutoff; fix docker pin example
- 9a30f32 docs(roadmap): last tag v0.6.0; tip is the v0.6.1 cut
- 04f23fa docs(changelog): seal 0.5.0 and 0.6.0; Unreleased holds only v0.6.1 work
- abf9af9 docs(cli): match stack add/sync flags to the CLI
- 9916c72 merge: land CLI archive guards (M1/M2) onto development
- 1b594c9 fix(release): require all four short CLI archives after rename
- e96a850 fix(release): anchor leftover CLI archive check to CLI names
- 23311c4 merge(main): sync v0.6.0 into development
- e0bd88e fix(release): lock short CLI archive names end-to-end
- 81d758d fix(release): lock short CLI archive names end-to-end
- dcefe64 docs(decisions): note release-notes rewrite for short CLI names
- 9655374 fix(release): rewrite GitHub notes after short CLI archive names
- dc9d616 merge(main): sync v0.5.0 into development
- f5b153a merge(main): resolve squash conflicts; keep Node version-bump
- 43d15c8 fix(release): move version bump to Node; drop stackr release
- 7bf9916 fix(release): detect feat/fix in GitHub squash bodies
- 4cb6a55 ci: block push until lint and unit tests pass
- 2d74917 fix(core): merge identical skills-block if arms for clippy
- 9915588 style: rustfmt for CI lint job
- 14adfb1 docs(e2e): sync changelog and testing notes to tip
- b791f0d fix(e2e): adopt unowned apps from doctor output
- c6ae142 chore(e2e): print PASS/FAIL at end of run
- 9ca1439 fix(e2e): doctor only scopes keep-set; drop jq adopt
- bc5eec5 fix(e2e): scope enabled apps; adopt unowned PATH
- 98ffc14 fix(e2e): replace-all sync + stop cascade on fail
- 9e1a13a fix(cursor): probe agent --version, not AppImage
- 8fb00e9 chore(core-apps): drop fzf lazygit neovim tmux
- 3ca4f35 fix(cursor): use Cursor agent installer, not xAI Grok
- b3fa7d5 docs(skills): drop crate symlink; skills live at repo root
- 4a4d7e3 fix(nix): use nix profile add instead of deprecated install
- 4e7e993 docs: close remaining skills: / embed wording gaps
- 8d5679c docs: finish tip hygiene for skills + Settings wording
- 5404381 docs(release): sync tip bookkeeping for skills + Flint UI
- 2cbf881 chore(change): archive 0024; accept ADR 0005
- 1a52fa3 ui: flint interface pass (webui mobile + density) (#26)
- d77e7f2 refactor(skills): manage via npx skills + stackr.yml (#25)
- 73903ef fix(release): drop -cli from short GitHub CLI archive names
- d40cc09 fix(release): short CLI archive names stackr-cli-<arch>-linux|darwin
- e692e73 docs(changelog): defer Unreleased commit links to PR #23
- 952e4a5 docs(changelog): point Unreleased commits at PR #23 / compare
- 830b4b3 docs(changelog): include tip sha on Unreleased commit list
- 8517812 docs(changelog): sync Unreleased commit list to tip
- aa87f7c docs(release): close every doc/agent accuracy gap for the v0.5.0 cut
- cac5cbf docs(changelog): include tip commit on Unreleased list for v0.5.0
- d006b65 docs(release): refresh Unreleased commits and roadmap for v0.5.0 cut
- 1121b7f docs(agents): standardize release cut PR title/body for development agents
- a118f41 docs(release): drop PR title convention from release guide
- a5f24f0 docs(release): standardize development→main PR title as release vX.Y.Z
- a9228c7 fix(release): name CLI GitHub archives stackr-<target>, not stackr-cli-*
- 00f6bf4 feat(skills): add create-issue and migrate-apps for agents using stackr
- 3cf3b52 docs: structured exposes everywhere; plain attention copy; site Commands fix
- e3da600 chore(workspace): skills hygiene — continue, assets allow, changelog 0.4.x
- feb1ff2 ci: run long CI only for non-draft PRs into main
- 0fd855c feat: typed flatpak and apt sources; core app flatpak
- c705a38 feat: roadmap later batch — troubleshoot, checksum, health, webui live log
- 2e8d047 feat: brew, typed sources, fish/doctor/mcp, secure webui sudo
- a4aef65 refactor: replace Devbox with source:nix (nix profile)
- 95c73d7 feat(apps): structured exposes catalog; PATH+version installed probe
- f550ad2 feat: adopt PATH installs with provenance checks
- b115233 feat(apps): link exposes to services; download-aware docs
- d8d6d02 feat: add stackr download cache; modernize cursor core app
- 1a8bec1 fix(webui): bind localhost and print a usable URL
