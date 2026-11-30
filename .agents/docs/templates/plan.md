# Plan: {{title}}

Spec: [spec.md](spec.md) · Issue: {{issue}} · Branch: `{{branch}}` · PR: —

<!--
Task line format. scripts/workspace/change.mjs parses it, so keep the shape:

  - [ ] T<n> [tag] [tag] Title — skills: a, b — review: c — verify: command — depends: T<n>

Tags choose skills (AGENTS.md → Skill routing): ui, a11y, copy, motion, api, security, perf, data, docs, infra.
Copy the tag's "load" skills into skills: and its "run before done" skills into review:.
One task = one commit. A task should be reviewable in one sitting and leave main releasable.
Reference requirement ids from the spec in the title where it helps (R2).
-->

## Phase 1: <name>

- [ ] T1 <first task> — skills: incremental-implementation, test-driven-development — verify: mise run test

## Close-out

- [ ] T2 [docs] Merge the spec into SPEC.md, record ADRs, archive this change — skills: workspace-changes
