---
seo:
  title: stackr
  description: Search, install, update, and remove tools from desired-state package names and optional app recipes. CLI, Linux window, web UI, and MCP for agents — one versioned release.
---

::u-page-hero
#title
stackr

#description
Search package managers, keep a desired-state `packages:` list, and install without a recipe for ordinary packages. Recipes stay for custom tools. One CLI, plus a Linux window, web UI, and MCP. This cut: **v1.0.0**.

#links
  :::u-button
  ---
  size: xl
  to: /docs/guide
  trailing-icon: i-lucide-arrow-right
  ---
  Read the guide
  :::

  :::u-button
  ---
  color: neutral
  size: xl
  to: /docs/guide/agents
  variant: outline
  icon: i-lucide-bot
  ---
  Agents & MCP
  :::

  :::u-button
  ---
  color: neutral
  size: xl
  to: /docs/guide/changelog
  variant: outline
  ---
  v1.0.0 changelog
  :::

#default
:::div{class="w-fit max-w-full mx-auto text-left"}
```bash
curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh

# Or build the CLI from git (requires git and cargo)
curl -fsSL https://jasenmichael.github.io/stackr/install.sh |
  STACKR_SOURCE=1 STACKR_BRANCH=main sh
```
:::
::

::div{class="px-4 sm:px-6 lg:px-8 -mt-4 mb-12 max-w-3xl mx-auto"}
  :::div
  :shot{src="/images/cli.svg" alt="stackr CLI installing jq"}
  :::
::

::u-page-section
#title
Search, list, apply

#description
Desired-state package names live in `stackr.yml`. Core apps still copy in disabled for recipe-based tools.

:::div{class="max-w-3xl mx-auto"}
```bash
stackr search ripgrep
stackr packages add ripgrep
stackr apply --yes
```
:::

#features
  :::u-page-feature
  ---
  icon: i-lucide-terminal
  to: /docs/guide/cli
  ---
  #title
  CLI

  #description
  Every install and update goes through `stackr`. Prefer `--json` when an agent parses output.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-app-window
  to: /docs/guide/desktop
  ---
  #title
  Desktop

  #description
  `stackr gui` pulls the Linux window from the same release and runs the CLI for you.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-globe
  to: /docs/guide/webui
  ---
  #title
  Web UI

  #description
  `stackr webui` — release binary, or bun/pnpm against source while you develop.
  :::
::

::u-page-section
#title
See it

#description
CLI and desktop. Agents attach through MCP the same way.

:::div{class="grid gap-6 md:grid-cols-2 max-w-4xl mx-auto items-stretch"}
  :::div
  :shot{src="/images/gui.svg" alt="stackr desktop window"}
  :::

  :::div
  :shot{src="/images/agents.svg" alt="Agents drive stackr via MCP"}
  :::
:::
::

::u-page-section
#title
Agents drive stackr

#description
Skills author apps. MCP lists, searches, and applies packages. Services keep long-running processes. All mutate through the CLI.

#features
  :::u-page-feature
  ---
  icon: i-lucide-sparkles
  to: /docs/guide/skills
  ---
  #title
  Skills

  #description
  `stackr skills sync` — teach Cursor or Claude to add and improve app files.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-bot
  to: /docs/guide/agents
  ---
  #title
  MCP

  #description
  `stackr mcp` (stdio) or `stackr mcp-server` (HTTP on loopback) for tool calling.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-server
  to: /docs/guide/services
  ---
  #title
  Services

  #description
  `stackr services` starts and stops processes. Stopping the manager does not kill them.
  :::
::

::u-page-section
#title
Docs by topic

#links
  :::u-button
  ---
  to: /docs/guide
  variant: soft
  ---
  Getting started
  :::
  :::u-button
  ---
  to: /docs/guide/cli
  variant: soft
  ---
  CLI reference
  :::
  :::u-button
  ---
  to: /docs/guide/apps
  variant: soft
  ---
  App files
  :::
  :::u-button
  ---
  to: /docs/guide/packages
  variant: soft
  ---
  Packages
  :::
  :::u-button
  ---
  to: /docs/guide/agents
  variant: soft
  ---
  Agents & MCP
  :::
  :::u-button
  ---
  to: /docs/apps
  variant: soft
  ---
  Core apps
  :::
  :::u-button
  ---
  to: /docs/guide/development
  variant: soft
  ---
  Develop & contribute
  :::
  :::u-button
  ---
  to: /docs/guide/docker
  variant: soft
  ---
  Docker
  :::
::

::u-page-section
#title
Also

#features
  :::u-page-feature
  ---
  icon: i-lucide-file-text
  to: /docs/guide/apps
  ---
  #title
  One file per tool

  #description
  Markdown + YAML frontmatter with a structured `exposes` catalog. Enable a line; stackr installs into your home directory.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-boxes
  to: /docs/guide/apps
  ---
  #title
  Sources that fit the tool

  #description
  `nix`, `npm`, `cargo`, `github-release`, `appimage`, `deb`, `flatpak`, and `apt` when the recipe needs them — see app files.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-search-check
  ---
  #title
  Installed means on PATH

  #description
  Fresh login shell. No trusting a state file to pretend a tool is there.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-package
  to: /docs/guide/release
  ---
  #title
  Short CLI archives

  #description
  Releases publish `stackr-<arch>-linux|darwin.tar.gz` (since v0.5.0). `install.sh`, npm, and self-update share the same names.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-shield-check
  to: /docs/guide/release
  ---
  #title
  Signed releases

  #description
  `install.sh` and `stackr update stackr` verify the release signature before replacing binaries.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-scale
  to: https://github.com/jasenmichael/stackr/blob/main/LICENSE
  ---
  #title
  GPL-3.0-only

  #description
  One license file at the repo root. Crates and the npm package match.
  :::
::
