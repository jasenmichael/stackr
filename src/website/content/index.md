---
seo:
  title: stackr
  description: stackr installs, updates, and removes the tools on your machine from a folder of Markdown files.
---

::u-page-hero
#title
Your tools, as [Markdown files]{.text-primary}.

#description
stackr installs, updates, and removes programs from a folder of small Markdown files in your home directory. One CLI. A Linux window that runs that CLI.

#links
  :::u-button
  ---
  size: xl
  to: /docs/guide
  trailing-icon: i-lucide-arrow-right
  ---
  Get started
  :::

  :::u-button
  ---
  color: neutral
  size: xl
  to: /docs/apps
  variant: outline
  icon: i-lucide-boxes
  ---
  Browse core apps
  :::

#default
  :::code-group
  ```bash [shell]
  curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh
  ```

  ```bash [npm]
  npm i -g @jasenmichael/stackr
  ```

  ```bash [cargo]
  cargo install stackr-cli
  ```
  :::
::

::u-page-section
#title
How it works

#features
  :::u-page-feature
  ---
  icon: i-lucide-file-text
  ---
  #title
  One file per tool

  #description
  An app is a Markdown file with a little YAML on top. Enable it and stackr installs it into your home directory. No sudo for the tools that can live there.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-search-check
  ---
  #title
  Installed means on your PATH

  #description
  stackr checks the commands an app exposes in a fresh shell. It does not trust a state file to say what is installed.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-git-branch
  ---
  #title
  Stacks from git

  #description
  Share a set of apps as a git repo. `stackr stack add` pulls it in, and `stackr stack sync` keeps it current.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-app-window
  to: /docs/guide/desktop
  ---
  #title
  The window is the CLI

  #description
  `stackr gui` downloads the Linux desktop from the same release and opens it. The window runs `stackr`. It does not install tools by itself.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-sparkles
  to: /docs/guide/skills
  ---
  #title
  Agent skills

  #description
  Bundled skills teach a coding agent to add and improve stackr apps. `stackr skills install` puts them where your agent looks.
  :::

  :::u-page-feature
  ---
  icon: i-lucide-shield-check
  to: /docs/guide/release
  ---
  #title
  Signed releases

  #description
  Every release file is signed. `install.sh` and `stackr update stackr` refuse a file whose signature does not match.
  :::
::
