# 0006. Init may write provider preferences

- Status: Proposed
- Date: 2026-12-12
- Change: `.agents/docs/changes/0040-1-0-multi-provider-engine` · Issue #40

## Context

Provider selection depends on host capabilities and user policy. Keeping detected
defaults only in memory would make first-run behavior vary without leaving an
inspectable, editable policy. The CLI otherwise avoids writing `stackr.yml`, except
for surgical `skills:` edits.

## Decision

`stackr init` may surgically create or replace only the top-level `providers:` block
in `stackr.yml`. It preserves all unrelated settings and comments. Non-interactive
`--yes` initialization enables only detected user-level managers, leaves
`allow_sudo: []`, and never installs a missing manager.

Installing Nix during initialization requires explicit `--bootstrap nix`. Bootstrap
uses the existing core Nix app and normal install planner, including its pinned
checksum verification; `init` does not add another network installer.

## Consequences

- Provider policy is explicit and reproducible after initialization.
- `stackr init --yes` cannot silently opt into a system package manager or sudo.
- Future CLI config writers need another explicit decision and surgical editor.

## Alternatives considered

### Keep detected defaults only in memory

Rejected: behavior would change with PATH and host detection without an editable
record in `stackr.yml`.

### Bootstrap missing managers during `--yes`

Rejected: a non-interactive default must not install software or invoke sudo.
