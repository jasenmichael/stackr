# Desired-state package manager (Pop Shop style)

- Change: `0041-desired-state-package-manager` · Issue: #41 · Type: feat
- Branch: `feat/0041-desired-state-package-manager`
- Status: Approved
- Created: 2026-12-16
- Base: `1.0.0` (multi-provider engine)

## Summary

Stackr becomes an all-in-one package front door: a portable desired-state list of package names in settings, a sortable preferred package-manager order, search/install via host PMs without mandatory recipes, optional custom recipes only when a package is not in any PM search, plus interactive and headless apply for first setup / VM / Docker.

## Problem

Today almost every install needs a Markdown recipe. Users want Pop Shop–style discovery and a single portable config that brings a machine (or container) to a desired package set after installing stackr.

## Goals

- Desired-state package names in user settings (default empty).
- Preferred PMs as an ordered, user-editable list; apply walks that order.
- Search and install ordinary packages via available PMs without writing a recipe.
- Optional recipes only for custom packages that do not appear in PM search.
- Interactive pick/install and headless `apply`/`setup --yes` for first boot.
- May bootstrap a missing preferred PM (e.g. Nix) during apply when allowed.
- Settings files are portable across machines.

## Non-goals

- Requiring a recipe for every ordinary PM package.
- Silent-only product (no interactive path).
- Recipe catalog as the only discovery path.
- Full Pop Shop GUI parity in the first vertical slice (CLI + settings first; UI surfaces follow).
- Fuzzy cross-distro name databases (Repology) as a hard dependency for v1 of this change.

## Requirements

- R1 Settings grow a `packages:` desired-state list (names); default empty; surgical CLI read/write; portable with `stackr.yml`.
- R2 `providers.prefer` is the authoritative ordered PM preference list; CLI can show and reorder it; apply uses that order.
- R3 `stackr search <query>` returns matches from:
  - **Host system PMs** when already present (apt, and other distro PMs like dnf/pacman/apk when detected).
  - **Portable / bootstrapable PMs** that stackr can install as core apps even if not on PATH yet (nix, brew, npm, cargo, flatpak, and other viable managers with a searchable API or index).
  - **Custom recipe apps** that match the query (how non-PM packages appear).
  Results show source/PM and whether that manager is currently installed.
- R4 `stackr install-package <name>` (or equivalent) resolves via prefer order (first PM that can provide wins); installs without creating a recipe; records ownership in state.
- R5 `stackr apply` (headless with `--yes`) installs every desired-state package; interactive first-setup path uses the same apply core.
- R6 During apply, if a preferred PM is missing and bootstrap is allowed for that PM (nix first), install the PM then continue.
- R7 Custom recipe apps remain installable and appear in search when the query matches; they are how non-PM packages show up.
- R8 Existing recipe-based `install <app-id>` continues to work unchanged for apps that have recipes.

## Acceptance criteria

- [ ] R1: empty default; `packages add/remove` round-trips `stackr.yml` surgically; other keys preserved.
- [ ] R2: reordering prefer changes which PM wins for a name that exists in two PMs (fixture test).
- [ ] R3: search returns structured JSON with query fixtures (no live network in unit tests; adapters mocked or recorded).
- [ ] R4: install-package for a fixture npm/cargo name plans/runs without an apps/*.md file.
- [ ] R5: apply with two desired names installs both under `--yes` / dry-run plan.
- [ ] R6: apply with nix preferred and nix absent + bootstrap allowed plans nix bootstrap then package install.
- [ ] R7: custom recipe id matching query appears in search results tagged as recipe/custom.
- [ ] R8: `stackr install jq` with core recipe still works.

## Design notes

- Reuse `providers.prefer` / `set_providers_yaml` (ADR 0006); add `packages:` surgical helper similar to skills.
- New thin module for package search/resolve/apply; Provider trait used where possible.
- State schema: record installs from desired-state with owner provider + package name (`how: installed`).
- CLI verbs (initial): `packages list|add|remove`, `search`, `apply`; prefer reorder via `init`/providers edit or `providers prefer`.
- Headless: `stackr apply --yes` (and wire setup path later if needed).

## Impact on SPEC.md

- §1 product definition: desired-state + PM search as first-class beside recipes.
- §3 `stackr.yml`: document `packages:` and prefer as ordered install policy.
- §7 commands: `search`, `packages`, `apply`.
- §15 design decisions: recipes optional for ordinary PM packages.

## Open questions

_(none — owner confirmed intent 2026-12-16)_
