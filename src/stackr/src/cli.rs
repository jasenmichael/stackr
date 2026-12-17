//! Command-line definition.

use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "stackr",
    version,
    about = "Declarative, user-level tool manager",
    long_about = "stackr installs, updates, checks, diagnoses and removes tools (\"apps\") described by one Markdown file each in $STACKR_DIR/apps/<id>/<id>.md."
)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Args, Clone, Default)]
pub struct Global {
    /// stackr directory (default: $STACKR_DIR, then ~/.stackr).
    #[arg(long, global = true, value_name = "PATH")]
    pub dir: Option<String>,
    /// Assume yes for every prompt
    #[arg(short = 'y', long, global = true)]
    pub yes: bool,
    /// Print the plan and exit without changing anything
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Machine-readable JSON output
    #[arg(long, global = true)]
    pub json: bool,
    /// More output
    #[arg(short, long, global = true)]
    pub verbose: bool,
    /// Less output
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// Disable colors (also respects NO_COLOR)
    #[arg(long, global = true)]
    pub no_color: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize provider preferences for this host
    Init {
        /// Explicitly install an absent manager (currently: nix)
        #[arg(long, value_delimiter = ',', value_name = "MANAGERS")]
        bootstrap: Vec<String>,
    },
    /// List apps with probed status
    List {
        #[arg(long, group = "filter")]
        enabled: bool,
        #[arg(long, group = "filter")]
        disabled: bool,
        #[arg(long, group = "filter")]
        installed: bool,
    },
    /// Show an app: summary, resolved commands, path and docs
    Info { id: String },
    /// Set this machine's allowlisted provider/path override for an app
    Override {
        id: String,
        #[arg(long, value_enum)]
        mode: OverrideModeArg,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        reason: Option<String>,
    },
    /// Enable apps (and their dependencies)
    Enable {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Install right away
        #[arg(long)]
        install: bool,
    },
    /// Disable apps
    Disable {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Also uninstall now
        #[arg(long)]
        uninstall: bool,
        /// Also purge data (implies --uninstall)
        #[arg(long)]
        purge: bool,
        /// Include enabled apps that depend on these
        #[arg(long)]
        cascade: bool,
        /// Uninstall even if stackr didn't install it
        #[arg(long)]
        force: bool,
    },
    /// Interactive setup wizard
    Setup {
        /// Non-interactive selection: the apps that should be enabled (comma-separated)
        #[arg(long, value_delimiter = ',', value_name = "IDS")]
        apps: Option<Vec<String>>,
        /// Non-interactive: also purge these newly disabled apps (comma-separated)
        #[arg(long, value_delimiter = ',', value_name = "IDS")]
        purge: Vec<String>,
    },
    /// Install enabled apps (or the given apps, enabling them)
    Install {
        ids: Vec<String>,
        /// Reinstall even if already installed
        #[arg(long)]
        force: bool,
    },
    /// Claim ownership of apps already on PATH (or --reinstall with stackr)
    Adopt {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Uninstall foreign/existing layout and install with stackr
        #[arg(long)]
        reinstall: bool,
        /// Claim a bare/unmanaged binary (check-only; no package-manager owner)
        #[arg(long)]
        allow_unmanaged: bool,
    },
    /// Uninstall apps and disable them
    Uninstall {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Also run the purge command
        #[arg(long)]
        purge: bool,
        /// Include enabled apps that depend on these
        #[arg(long)]
        cascade: bool,
        /// Uninstall even if stackr didn't install it
        #[arg(long)]
        force: bool,
    },
    /// Compare installed versions with the latest
    Check {
        ids: Vec<String>,
        /// Ignore the cache
        #[arg(long)]
        refresh: bool,
        /// Exit 10 when updates are available
        #[arg(long)]
        exit_code: bool,
    },
    /// Update apps that have newer versions
    Update {
        ids: Vec<String>,
        /// Update pinned apps too
        #[arg(long)]
        ignore_pin: bool,
        /// Ignore the check cache
        #[arg(long)]
        refresh: bool,
    },
    /// Diagnose problems (read-only unless --fix)
    Doctor {
        /// Offer/apply fixes
        #[arg(long)]
        fix: bool,
    },
    /// Inspect host facts used for provider selection
    Host {
        #[command(subcommand)]
        cmd: HostCmd,
    },
    /// Inspect and maintain the shared download cache
    Cache {
        #[command(subcommand)]
        cmd: CacheCmd,
    },
    /// Core app management
    Core {
        #[command(subcommand)]
        cmd: CoreCmd,
    },
    /// External stacks: app collections from a directory or git repo
    Stack {
        #[command(subcommand)]
        cmd: StackCmd,
    },
    /// App file helpers
    App {
        #[command(subcommand)]
        cmd: AppCmd,
    },
    /// Download a URL through the content-addressed cache into the app dir.
    ///
    /// Needs `STACKR_APP_DIR` (set during install/update) or `--app-dir`. Does not
    /// take the stackr lock.
    Download {
        /// URL to fetch (HTTPS redirects followed; SHA-256 is the cache key)
        url: String,
        /// App directory that holds the markdown file (default: `$STACKR_APP_DIR`)
        #[arg(long)]
        app_dir: Option<PathBuf>,
        /// Re-download and replace the URL-to-digest mapping
        #[arg(long)]
        force: bool,
    },
    /// Print the resolved stackr directory and exit. Does not create it.
    Dir,
    /// Print the JSON Schema for app frontmatter
    Schema,
    /// Manage agent skills (`stackr.yml` skills: + npx skills)
    Skills {
        #[command(subcommand)]
        cmd: SkillsCmd,
    },
    /// Manage desired-state packages (`stackr.yml` packages:)
    Packages {
        #[command(subcommand)]
        cmd: PackagesCmd,
    },
    /// Manage provider policy (`stackr.yml` providers:)
    Providers {
        #[command(subcommand)]
        cmd: ProvidersCmd,
    },
    /// Search package managers and custom recipes for a package name
    Search {
        /// Query string (package name fragment)
        query: String,
    },
    /// Install a package by name via preferred PMs (no recipe required)
    InstallPackage {
        /// Package name (e.g. ripgrep, cowsay)
        name: String,
        /// Use only this package manager (e.g. the provider a search hit came from)
        /// instead of the prefer order.
        #[arg(long)]
        provider: Option<String>,
    },
    /// Install every desired-state package from `stackr.yml` packages:
    Apply,
    /// Open the desktop window. Installs stackr-gui first when it is not installed.
    Gui,
    /// Start the local web UI (`stackr-webui` on PATH, or `npm run dev` in src/stackr-webui when developing).
    Webui,
    /// Run the stdio MCP CLI (`stackr-mcp`). For agents that spawn an MCP server.
    Mcp {
        /// Extra args forwarded to stackr-mcp
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run the HTTP MCP server (`stackr-mcp-server`) on loopback.
    McpServer {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run the services manager (`stackr-services`).
    Services {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum CoreCmd {
    /// Sync embedded core apps into apps/
    Sync {
        /// Replace every changed core app
        #[arg(long, conflicts_with = "keep_all")]
        replace_all: bool,
        /// Keep every changed core app
        #[arg(long)]
        keep_all: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum HostCmd {
    /// Rescan the host and replace cache/host.json
    Scan,
}

#[derive(Debug, Subcommand)]
pub enum CacheCmd {
    /// Show CAS and package-manager mirror usage
    Status,
    /// Hash every CAS blob and validate every index
    Verify,
    /// Remove unreferenced local CAS blobs
    Prune,
}

#[derive(Debug, Subcommand)]
pub enum AppCmd {
    /// Scaffold a new app file
    New { id: String },
    /// Validate app files
    Validate { ids: Vec<String> },
    /// Diff against the embedded core version (ignores enabled/pin)
    Diff { id: String },
    /// Replace with the embedded core version (keeps enabled/pin, writes .bak)
    Reset { id: String },
    /// Open in $EDITOR
    Edit { id: String },
    /// Print the app file path
    Path { id: String },
    /// Set or clear the pinned version
    Pin {
        id: String,
        /// Version to pin; omit with --clear
        version: Option<String>,
        #[arg(long, conflicts_with = "version")]
        clear: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PackagesCmd {
    /// List desired-state package names
    List,
    /// Add a package name to `packages:`
    Add {
        /// Package name (e.g. ripgrep, jq)
        name: String,
    },
    /// Remove a package name from `packages:`
    Remove {
        /// Package name
        name: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum ProvidersCmd {
    /// Show or set the ordered preferred package-manager list
    Prefer {
        /// New preference order (e.g. npm cargo nix). Omit to list current order.
        #[arg(num_args = 0..)]
        order: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum SkillsCmd {
    /// Reconcile `skills:` → npx skills install + agent sync (alias of sync)
    Install,
    /// Same as install: ensure config packages are installed and synced
    Sync,
    /// List desired (`skills:`) and note installed state
    List,
    /// Add a package to `skills:` and run npx skills add
    Add {
        /// Package ref (`jasenmichael/stackr`, `owner/repo`, URL, …)
        package: String,
    },
    /// Remove a package from `skills:` and run npx skills remove
    Remove {
        /// Package ref or skill name
        package: String,
    },
    /// Update installed skills (optional names)
    Update {
        /// Skill names; omit for all
        names: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, Default, clap::ValueEnum)]
pub enum ConflictArg {
    /// Refuse and change nothing (default)
    #[default]
    Refuse,
    /// Leave existing files (and their owner) alone
    Keep,
    /// Take them over (backup written, enabled/pin kept)
    Replace,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum OverrideModeArg {
    Provider,
    Local,
    External,
}

#[derive(Debug, Subcommand)]
pub enum StackCmd {
    /// Add a stack from a directory or git URL (`<url>#<ref>:<subdir>`)
    Add {
        /// Local path or git URL
        source: String,
        /// Git branch, tag or commit
        #[arg(long = "ref", value_name = "REF")]
        git_ref: Option<String>,
        /// Stack root inside the source
        #[arg(long)]
        subdir: Option<String>,
        /// Stack name (default: stack.yml name, else derived from the source)
        #[arg(long)]
        name: Option<String>,
        /// Enable apps: `all`, `default` (stack.yml) or a comma-separated id list
        #[arg(long, value_name = "all|default|IDS")]
        enable: Option<String>,
        /// Also install the enabled apps
        #[arg(long, requires = "enable")]
        install: bool,
        /// What to do when the stack provides ids that already exist
        #[arg(long, value_enum, default_value_t)]
        on_conflict: ConflictArg,
        #[arg(long, conflicts_with = "keep_all")]
        replace_all: bool,
        #[arg(long)]
        keep_all: bool,
    },
    /// List stacks
    List,
    /// Re-fetch stacks and sync their apps (all external stacks by default)
    Sync {
        names: Vec<String>,
        #[arg(long, value_enum, default_value_t)]
        on_conflict: ConflictArg,
        #[arg(long, conflicts_with = "keep_all")]
        replace_all: bool,
        #[arg(long)]
        keep_all: bool,
    },
    /// Stop tracking a stack
    Remove {
        name: String,
        /// Also delete the stack's app dirs (enabled/installed apps are kept)
        #[arg(long)]
        purge_files: bool,
    },
}
