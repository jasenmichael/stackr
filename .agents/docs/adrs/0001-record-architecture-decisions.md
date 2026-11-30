# 0001. Record architecture decisions

- Status: Accepted
- Date: 2026-11-30

## Context

Decisions with lasting consequences get lost in chat logs and PR threads. People and agents joining later repeat old debates or undo choices without knowing why they were made.

## Decision

Record each such decision as an ADR in `.agents/docs/adrs/NNNN-title.md`, using `.agents/docs/templates/adr.md`. Create one with `node scripts/workspace/change.mjs adr "<title>"`.

An accepted ADR is never rewritten. To change a decision, write a new ADR that supersedes it and set the old one's status to `Superseded by NNNN`.

## Consequences

- Specs link the ADRs they depend on; plans include a task to write an ADR when a change makes such a decision.
- Small, reversible choices do not need an ADR.
