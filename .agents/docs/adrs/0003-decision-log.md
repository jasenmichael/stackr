# 3. Keep the decision log; new decisions are ADRs

- Status: Accepted
- Date: 2026-11-30
- Change: `.agents/docs/changes/0001-adopt-workspace`

## Context

Before the workspace layout, stackr recorded every choice the spec left open in one file,
[`.agents/docs/decisions.md`](../decisions.md): sources and install methods, security review
follow-ups, the release key, sudo handling, and more. Code comments, docs and SPEC.md link to it.

## Decision

Keep `decisions.md` whole as the record of everything decided up to the 0.1.0 release. New
decisions with lasting consequences are written as ADRs in this folder.

## Consequences

Existing references keep working. Readers check both: the log for history up to 0.1.0, ADRs after.

## Alternatives considered

- Split `decisions.md` into one ADR per entry: many broken references and no new information.
