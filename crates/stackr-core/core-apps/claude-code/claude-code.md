---
schema: 1
label: Claude Code
enabled: false
description: Anthropic's agentic coding CLI
category: ai
repo: https://github.com/anthropics/claude-code
website: https://claude.com/claude-code
docs: [https://docs.claude.com/en/docs/claude-code/setup]
depends: [node]
exposes: [claude]
source: { type: npm, package: "@anthropic-ai/claude-code" }
purge: rm -rf "$HOME/.claude" "$HOME/.claude.json"
---
# Claude Code

Installed as a global npm package (`@anthropic-ai/claude-code`) using the
user-level Node from the `node` app.

`--purge` deletes `~/.claude` and `~/.claude.json` — that includes settings,
skills and session history.
