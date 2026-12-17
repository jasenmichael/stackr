//! stackr desktop window. It runs the `stackr` CLI. It does not link stackr-core.

mod assets;
mod desktop;

mod kill;
mod present;
mod run;
mod services;
mod setup;
mod stacks;

use anyhow::{Context, Result};
use assets::{
    Assets, REPO_URL, SIDEBAR_DEFAULT, SIDEBAR_ICON, SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_SNAP_OPEN,
    brand_mark,
};
use gpui::{
    App, Application, Bounds, Context as Cx, FocusHandle, ImageSource, KeyDownEvent, MouseButton,
    MouseMoveEvent, ObjectFit, RenderImage, ScrollHandle, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size, svg,
};
use present::{
    AppInfo, AppRow, CacheCard, CardAction, DoctorIssue, GuiSettings, HostCard, HostServiceDraft,
    HostSvcFocus, McpServerDraft, PkgHit, SortKey, StackrYmlDraft, StatusFilter, UserConfigDraft,
    UserFocus, attention, can_install, card_actions, card_error, caret_text, categories,
    command_line, confirm_blurb, counts, delete_host_service, delete_word, detail_lines,
    editor_program, empty_user_config_draft, finish_line, hit_install_args, host_svc_focus_value,
    host_svc_focus_value_mut, info_lines, load_host_service_draft, load_mcp_server_draft,
    load_settings, load_stackr_yml_draft, load_user_config_draft, missing_count, one_line,
    parse_cache_status, parse_doctor, parse_host_json, parse_info, parse_list, parse_search_hits,
    paste_line, pin_button, pin_label, pin_version_arg, plan_lines, plan_step_count, platform_note,
    preview_error, progress_lines, save_host_service_draft, save_mcp_server_draft, save_settings,
    save_stackr_yml_draft, save_user_config_draft, settings_path, sudo_needed, sudo_reply,
    update_available, update_count, user_focus_value, user_focus_value_mut, valid_search_query,
    version_label, view_rows, wants_plan,
};
use run::{LineKind, Outcome, Run, elapsed_label};
use services::{ServiceRow, parse_services};
use stacks::{
    AddForm, Conflict, EnableChoice, StackFilter, StackRow, add_args, parse_stacks, stack_lines,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// Shown on Settings. Keep in step with `on_key`.
const KEYS: &[(&str, &str)] = &[
    (
        "Ctrl+1 … 7",
        "Dashboard, Apps, Setup, Stacks, Services, Doctor, Settings",
    ),
    ("Ctrl+F", "search apps"),
    ("Ctrl+R", "reload the app list"),
    ("Tab, Shift+Tab", "next or previous field on the page"),
    ("Enter", "run the plan on screen, or submit the field"),
    (
        "Escape",
        "cancel a plan, close a finished run, clear the search",
    ),
    (
        "Ctrl+V, Ctrl+W, Ctrl+U",
        "paste one line, delete a word, clear the field",
    ),
];

/// Live theme for free button helpers (dark default). Updated with Settings toggle.
static LIGHT_THEME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn light_theme() -> bool {
    LIGHT_THEME.load(std::sync::atomic::Ordering::Relaxed)
}

fn set_light_theme(on: bool) {
    LIGHT_THEME.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Brand accent: ginger #D9621C (matches app mark + webui/website).
/// Alert / attention: turquoise #2EC4B6 (stack middle; replaces amber/yellow).
fn c_accent() -> u32 {
    0xd9621c
}
fn c_accent_c_bg() -> u32 {
    if light_theme() { 0xfde8db } else { 0x341508 }
}
fn c_bg() -> u32 {
    if light_theme() { 0xfaf6f3 } else { 0x09090b }
}
fn c_panel() -> u32 {
    if light_theme() { 0xf3ebe6 } else { 0x0c0c0e }
}
fn c_card() -> u32 {
    if light_theme() { 0xffffff } else { 0x18181b }
}
fn c_card_hover() -> u32 {
    if light_theme() { 0xf3c6b6 } else { 0x27272a }
}
fn c_border() -> u32 {
    if light_theme() { 0xe8d5cb } else { 0x27272a }
}
fn c_text() -> u32 {
    if light_theme() { 0x18181b } else { 0xfafafa }
}
fn c_muted() -> u32 {
    if light_theme() { 0x52525b } else { 0xa1a1aa }
}
fn c_turquoise() -> u32 {
    if light_theme() { 0x0f766e } else { 0x2ec4b6 }
}
fn c_turquoise_c_bg() -> u32 {
    if light_theme() { 0xccfbf1 } else { 0x083532 }
}
fn c_red() -> u32 {
    if light_theme() { 0xb91c1c } else { 0xf87171 }
}
fn c_red_c_bg() -> u32 {
    if light_theme() { 0xfee2e2 } else { 0x450a0a }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Apps,
    Setup,
    Stacks,
    Services,
    Doctor,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    Password,
    Editor,
    Pin,
    StackSource,
    StackRef,
    StackSubdir,
    StackName,
    StackrShell,
    StackrJobs,
    StackrCheckTtl,
    StackrGithubToken,
    StackrPathRefresh,
    StackrStepTimeout,
    StackrRequireChecksum,
    ProvidersEnabled,
    ProvidersPrefer,
    ProvidersAllowSudo,
    ProvidersMinTrust,
    PackageName,
    PackageSearch,
    McpHost,
    McpPort,
    UserConfig,
    HostSvc,
}

enum Msg {
    /// A note for the footer log (not process output).
    Line(String),
    /// One line from the running stackr process.
    Out(String),
    List(String),
    ListFailed(String),
    Info(String, Result<String, String>),
    Finished(String, Option<i32>),
    Doctor(u64, Result<String, String>),
    Preview(u64, Result<String, String>),
    Dir(String),
    Stacks(u64, Result<String, String>),
    Services(u64, Result<String, String>),
    Host(Result<String, String>),
    /// `stackr search --json` result for a ticket (stale tickets are dropped).
    PkgSearch(u64, Result<String, String>),
    Cache(Result<String, String>),
}

struct StackrWindow {
    dir: Option<String>,
    page: Page,
    rows: Vec<AppRow>,
    /// `stackr list --json` has answered at least once.
    list_loaded: bool,
    /// Why the last `stackr list --json` failed, shown in place of the list.
    list_error: Option<String>,
    query: String,
    filter: StatusFilter,
    sort: SortKey,
    category: Option<String>,
    expanded: Option<String>,
    infos: HashMap<String, Result<AppInfo, String>>,
    info_loading: HashSet<String>,
    /// Whether each app has a purge command, from `stackr info --json`. Kept across list
    /// reloads; cleared by Refresh.
    has_purge: HashMap<String, bool>,
    log: Vec<String>,
    running: Option<String>,
    /// pid of the running stackr, for Stop.
    child_pid: Option<u32>,
    /// The running process, or the last one, as the run view shows it.
    run: Option<Run>,
    /// The run view replaces the page until the user closes it.
    show_run: bool,
    run_started: Option<Instant>,
    run_elapsed: Option<Duration>,
    /// Steps in the plan on screen, handed to the run when it starts.
    plan_steps: Option<usize>,
    issues: Vec<DoctorIssue>,
    doctor_loading: bool,
    doctor_error: Option<String>,
    doctor_gen: u64,
    confirm: Option<Vec<String>>,
    plan_ticket: u64,
    plan_loading: bool,
    /// The dry run failed. The command cannot run from this plan.
    plan_error: Option<String>,
    plan_preview: Option<Vec<String>>,
    sudo_for: Option<String>,
    password: String,
    pin_draft: String,
    user_cfg: UserConfigDraft,
    user_focus: UserFocus,
    field: Field,
    settings: GuiSettings,
    settings_path: std::path::PathBuf,
    /// In-window draft of `$STACKR_DIR/stackr.yml` (Save writes the file).
    stackr_yml: StackrYmlDraft,
    /// Package name typed in Settings → Packages.
    package_draft: String,
    /// Settings → Packages search: query, in-flight ticket, results.
    pkg_query: String,
    pkg_ticket: u64,
    pkg_searching: bool,
    pkg_searched: String,
    pkg_hits: Vec<PkgHit>,
    pkg_error: Option<String>,
    /// In-window draft of `$STACKR_DIR/mcp-server.yml`.
    mcp_draft: McpServerDraft,
    /// Expanded standalone service id on Services (not Apps `expanded`).
    svc_expanded: Option<String>,
    /// True while Add service form is open and nothing is on disk yet.
    host_svc_is_new: bool,
    host_svc_id: String,
    host_svc: HostServiceDraft,
    host_svc_focus: HostSvcFocus,
    /// Second click confirms delete of this standalone id.
    host_svc_delete_confirm: bool,
    host_card: HostCard,
    cache_card: CacheCard,
    status: SharedString,
    stack_dir: String,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    stdin: Option<std::process::ChildStdin>,
    focus: FocusHandle,
    did_focus: bool,
    /// The window is narrower than the layout's comfortable width.
    narrow: bool,
    output_scroll: ScrollHandle,
    stacks: Vec<StackRow>,
    stack_filter: StackFilter,
    stacks_loading: bool,
    stacks_error: Option<String>,
    stacks_gen: u64,
    add_form: AddForm,
    add_error: Option<&'static str>,
    services: Vec<ServiceRow>,
    services_loading: bool,
    services_error: Option<String>,
    services_gen: u64,
    /// Setup: the apps that should end up enabled.
    setup_sel: BTreeSet<String>,
    setup_purge: BTreeSet<String>,
    /// The selection was edited, so a list reload does not reset it.
    setup_dirty: bool,
    /// Sidebar width in px; ≤ SIDEBAR_ICON shows icons only.
    sidebar_width: f32,
    /// Drag origin: (pointer x, width at press).
    sidebar_drag: Option<(f32, f32)>,
    /// Colorful stack mark (top-left), same crop as webui `/icon.png`.
    brand: Arc<RenderImage>,
}

impl StackrWindow {
    fn new(dir: Option<String>, cx: &mut Cx<Self>) -> Self {
        let (tx, rx) = mpsc::channel();
        let focus = cx.focus_handle();
        let settings_path = settings_path();
        let mut win = Self {
            dir,
            page: Page::Dashboard,
            rows: Vec::new(),
            list_loaded: false,
            list_error: None,
            query: String::new(),
            filter: StatusFilter::All,
            sort: SortKey::Name,
            category: None,
            expanded: None,
            infos: HashMap::new(),
            info_loading: HashSet::new(),
            has_purge: HashMap::new(),
            log: Vec::new(),
            running: None,
            child_pid: None,
            run: None,
            show_run: false,
            run_started: None,
            run_elapsed: None,
            plan_steps: None,
            issues: Vec::new(),
            doctor_loading: false,
            doctor_error: None,
            doctor_gen: 0,
            confirm: None,
            plan_ticket: 0,
            plan_loading: false,
            plan_error: None,
            plan_preview: None,
            sudo_for: None,
            password: String::new(),
            pin_draft: String::new(),
            user_cfg: UserConfigDraft::default(),
            user_focus: UserFocus::Cwd,
            field: Field::Search,
            settings: load_settings(&settings_path),
            settings_path,
            stackr_yml: StackrYmlDraft::default(),
            package_draft: String::new(),
            pkg_query: String::new(),
            pkg_ticket: 0,
            pkg_searching: false,
            pkg_searched: String::new(),
            pkg_hits: Vec::new(),
            pkg_error: None,
            mcp_draft: McpServerDraft::default(),
            svc_expanded: None,
            host_svc_is_new: false,
            host_svc_id: String::new(),
            host_svc: HostServiceDraft::default(),
            host_svc_focus: HostSvcFocus::Start,
            host_svc_delete_confirm: false,
            host_card: HostCard::default(),
            cache_card: CacheCard::default(),
            status: "Loading apps…".into(),
            stack_dir: String::new(),
            rx,
            tx: tx.clone(),
            stdin: None,
            focus,
            did_focus: false,
            narrow: false,
            output_scroll: ScrollHandle::new(),
            stacks: Vec::new(),
            stack_filter: StackFilter::All,
            stacks_loading: false,
            stacks_error: None,
            stacks_gen: 0,
            add_form: AddForm::default(),
            add_error: None,
            services: Vec::new(),
            services_loading: false,
            services_error: None,
            services_gen: 0,
            setup_sel: BTreeSet::new(),
            setup_purge: BTreeSet::new(),
            setup_dirty: false,
            sidebar_width: SIDEBAR_DEFAULT,
            sidebar_drag: None,
            brand: brand_mark(),
        };
        set_light_theme(win.settings.light());
        win.refresh(cx);
        win.load_dir();
        win.load_stacks();
        win.load_services();
        win.arm(cx);
        win
    }

    fn load_dir(&mut self) {
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match run_collect(&dir, &["dir"]) {
                Ok(out) => Msg::Dir(out.trim().to_string()),
                Err(e) => {
                    let _ = tx.send(Msg::Line(format!("dir: {e:#}")));
                    Msg::Dir("Directory unknown: stackr dir failed".into())
                }
            };
            let _ = tx.send(msg);
        });
    }

    /// Learn which enabled or installed apps have a purge command, one `stackr info` at a
    /// time in the background, so cards only offer Purge when it does something.
    fn scan_purge(&mut self) {
        let ids: Vec<String> = self
            .rows
            .iter()
            .filter(|r| (r.enabled || r.installed) && !self.has_purge.contains_key(&r.id))
            .map(|r| r.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for id in ids {
                let body =
                    run_collect(&dir, &["info", &id, "--json"]).map_err(|e| format!("{e:#}"));
                if tx.send(Msg::Info(id, body)).is_err() {
                    break;
                }
            }
        });
    }

    fn refresh(&mut self, cx: &mut Cx<Self>) {
        self.has_purge.clear();
        self.start_list_load();
        self.load_doctor();
        self.load_stacks();
        self.load_services();
        self.load_host_and_cache();
        cx.notify();
    }

    fn load_host_and_cache(&mut self) {
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let host = match run_collect(&dir, &["host", "scan", "--json"]) {
                Ok(out) => Msg::Host(Ok(out)),
                Err(e) => Msg::Host(Err(format!("{e:#}"))),
            };
            let _ = tx.send(host);
            let cache = match run_collect(&dir, &["cache", "status", "--json"]) {
                Ok(out) => Msg::Cache(Ok(out)),
                Err(e) => Msg::Cache(Err(format!("{e:#}"))),
            };
            let _ = tx.send(cache);
        });
    }

    fn start_list_load(&mut self) {
        self.infos.clear();
        self.info_loading.clear();
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || match run_collect(&dir, &["list", "--json"]) {
            Ok(out) => {
                let _ = tx.send(Msg::List(out));
            }
            Err(e) => {
                let _ = tx.send(Msg::ListFailed(format!("{e:#}")));
            }
        });
    }

    fn arm(&mut self, cx: &mut Cx<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if this
                    .update(cx, |win, cx| {
                        win.drain();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn drain(&mut self) {
        let mut reload = None;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::List(json) => match parse_list(&json) {
                    Ok(rows) => {
                        let (n, en, ins) = counts(&rows);
                        self.status = format!("{n} apps · {en} enabled · {ins} installed").into();
                        self.rows = rows;
                        self.list_loaded = true;
                        self.list_error = None;
                        reload = self.expanded.clone();
                        if !self.setup_dirty {
                            self.reset_setup();
                        }
                        self.scan_purge();
                    }
                    Err(e) => {
                        self.list_loaded = true;
                        self.list_error = Some(format!("could not read stackr list --json: {e:#}"));
                        self.status = "App list unavailable".into();
                    }
                },
                Msg::ListFailed(e) => {
                    self.list_loaded = true;
                    self.list_error = Some(e);
                    self.status = "App list unavailable".into();
                }
                Msg::Info(id, body) => {
                    self.info_loading.remove(&id);
                    if let Ok(json) = &body
                        && let Ok(info) = parse_info(json)
                    {
                        self.has_purge.insert(id.clone(), info.purge.is_some());
                        if self.expanded.as_deref() == Some(id.as_str()) {
                            self.reload_user_cfg(&id, &info.service_list);
                        }
                    }
                    self.infos.insert(
                        id.clone(),
                        body.and_then(|json| parse_info(&json).map_err(|e| format!("{e:#}"))),
                    );
                }
                Msg::Line(line) => {
                    if !line.is_empty() {
                        self.push_log(line);
                    }
                }
                Msg::Out(line) => {
                    if let Some(id) = sudo_needed(&line) {
                        self.sudo_for = Some(id.to_string());
                        self.password.clear();
                        self.field = Field::Password;
                        let note = format!("sudo needed for {id}");
                        if let Some(run) = self.run.as_mut() {
                            run.push(&note);
                        }
                        self.push_log(note);
                    } else if !line.is_empty() {
                        if let Some(run) = self.run.as_mut() {
                            run.push(&line);
                        }
                        self.push_log(line);
                    }
                    self.output_scroll.scroll_to_bottom();
                }
                Msg::Finished(cmd, code) => {
                    self.child_pid = None;
                    if cmd.starts_with("setup ") {
                        self.setup_dirty = false;
                    }
                    self.running = None;
                    if let Some(run) = self.run.as_mut() {
                        run.finish(code);
                    }
                    self.run_elapsed = self.run_started.take().map(|t| t.elapsed());
                    self.output_scroll.scroll_to_bottom();
                    self.stdin = None;
                    self.sudo_for = None;
                    self.password.clear();
                    if self.field == Field::Password {
                        self.field = Field::Search;
                    }
                    self.push_log(finish_line(&cmd, code));
                    if cmd.starts_with("packages ") {
                        self.reload_packages();
                    }
                    self.start_list_load();
                    self.load_doctor();
                    self.load_stacks();
                    self.load_services();
                    self.load_host_and_cache();
                }
                Msg::Doctor(ticket, body) => {
                    if ticket == self.doctor_gen {
                        self.doctor_loading = false;
                        match body
                            .and_then(|json| parse_doctor(&json).map_err(|e| format!("{e:#}")))
                        {
                            Ok(issues) => {
                                self.issues = issues;
                                self.doctor_error = None;
                            }
                            Err(e) => self.doctor_error = Some(e),
                        }
                    }
                }
                Msg::Dir(path) => {
                    self.stack_dir = path;
                    self.load_config_drafts();
                    self.load_host_and_cache();
                }
                Msg::Stacks(ticket, body) => {
                    if ticket == self.stacks_gen {
                        self.stacks_loading = false;
                        match body
                            .and_then(|json| parse_stacks(&json).map_err(|e| format!("{e:#}")))
                        {
                            Ok(rows) => {
                                self.stacks = rows;
                                self.stacks_error = None;
                            }
                            Err(e) => self.stacks_error = Some(e),
                        }
                    }
                }
                Msg::Services(ticket, body) => {
                    if ticket == self.services_gen {
                        self.services_loading = false;
                        match body
                            .and_then(|text| parse_services(&text).map_err(|e| format!("{e:#}")))
                        {
                            Ok(rows) => {
                                self.services = rows;
                                self.services_error = None;
                            }
                            Err(e) => self.services_error = Some(e),
                        }
                    }
                }
                Msg::PkgSearch(ticket, body) => {
                    if ticket == self.pkg_ticket {
                        self.pkg_searching = false;
                        match body
                            .and_then(|json| parse_search_hits(&json).map_err(|e| format!("{e:#}")))
                        {
                            Ok(hits) => {
                                self.pkg_hits = hits;
                                self.pkg_error = None;
                            }
                            Err(e) => {
                                self.pkg_hits.clear();
                                self.pkg_error = Some(e);
                            }
                        }
                    }
                }
                Msg::Host(body) => match body
                    .and_then(|json| parse_host_json(&json).map_err(|e| format!("{e:#}")))
                {
                    Ok(card) => self.host_card = card,
                    Err(e) => self.push_log(format!("host scan: {e}")),
                },
                Msg::Cache(body) => match body
                    .and_then(|json| parse_cache_status(&json).map_err(|e| format!("{e:#}")))
                {
                    Ok(card) => self.cache_card = card,
                    Err(e) => self.push_log(format!("cache status: {e}")),
                },
                Msg::Preview(ticket, body) => {
                    if ticket == self.plan_ticket && self.confirm.is_some() {
                        self.plan_loading = false;
                        let refresh_versions = self
                            .confirm
                            .as_ref()
                            .is_some_and(|args| args.first().is_some_and(|a| a == "update"));
                        self.plan_steps = body.as_ref().ok().and_then(|t| plan_step_count(t));
                        let followup = self.confirm.as_deref().and_then(stacks::add_followup);
                        self.plan_preview = Some(match body {
                            Ok(text) => {
                                let mut lines = plan_lines(&text);
                                lines.extend(followup);
                                lines
                            }
                            Err(e) => {
                                self.plan_error = Some(preview_error(&e));
                                Vec::new()
                            }
                        });
                        if refresh_versions {
                            self.start_list_load();
                        }
                    }
                }
            }
        }
        if let Some(id) = reload {
            self.load_info(&id);
        }
    }

    fn load_doctor(&mut self) {
        self.doctor_gen = self.doctor_gen.wrapping_add(1);
        let ticket = self.doctor_gen;
        self.doctor_loading = true;
        self.doctor_error = None;
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match run_collect(&dir, &["doctor", "--json"]) {
                Ok(out) => Msg::Doctor(ticket, Ok(out)),
                Err(e) => Msg::Doctor(ticket, Err(format!("{e:#}"))),
            };
            let _ = tx.send(msg);
        });
    }

    fn load_stacks(&mut self) {
        self.stacks_gen = self.stacks_gen.wrapping_add(1);
        let ticket = self.stacks_gen;
        self.stacks_loading = true;
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match run_collect(&dir, &["stack", "list", "--json"]) {
                Ok(out) => Msg::Stacks(ticket, Ok(out)),
                Err(e) => Msg::Stacks(ticket, Err(format!("{e:#}"))),
            };
            let _ = tx.send(msg);
        });
    }

    fn load_services(&mut self) {
        self.services_gen = self.services_gen.wrapping_add(1);
        let ticket = self.services_gen;
        self.services_loading = true;
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match run_collect(&dir, &["services", "list"]) {
                Ok(out) => Msg::Services(ticket, Ok(out)),
                Err(e) => Msg::Services(ticket, Err(format!("{e:#}"))),
            };
            let _ = tx.send(msg);
        });
    }

    fn reset_setup(&mut self) {
        self.setup_sel = setup::current_selection(&self.rows);
        self.setup_purge.clear();
        self.setup_dirty = false;
    }

    fn toggle_setup(&mut self, id: &str) {
        if !self.setup_sel.remove(id) {
            self.setup_sel.insert(id.to_string());
            self.setup_purge.remove(id);
        }
        self.setup_dirty = true;
        // Purge needs to know whether the app has a purge command.
        if let Some(row) = self.rows.iter().find(|r| r.id == id)
            && row.enabled
            && row.installed
            && !self.setup_sel.contains(id)
        {
            self.load_info(id);
        }
    }

    fn submit_setup(&mut self) {
        let d = setup::diff(&self.rows, &self.setup_sel);
        self.ask(setup::setup_args(&self.setup_sel, &self.setup_purge, &d));
    }

    fn submit_add(&mut self) {
        match add_args(&self.add_form) {
            Ok(args) => {
                self.add_error = None;
                self.ask(args);
            }
            Err(why) => self.add_error = Some(why),
        }
    }

    fn load_info(&mut self, id: &str) {
        if self.infos.contains_key(id) || self.info_loading.contains(id) {
            return;
        }
        self.info_loading.insert(id.to_string());
        let dir = self.dir.clone();
        let id = id.to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match run_collect(&dir, &["info", &id, "--json"]) {
                Ok(out) => Msg::Info(id, Ok(out)),
                Err(e) => Msg::Info(id, Err(format!("{e:#}"))),
            };
            let _ = tx.send(msg);
        });
    }

    fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 200 {
            let drop_n = self.log.len() - 200;
            self.log.drain(0..drop_n);
        }
    }

    fn ask(&mut self, args: Vec<String>) {
        self.confirm = Some(args.clone());
        self.sudo_for = None;
        self.plan_preview = None;
        self.plan_loading = false;
        self.plan_steps = None;
        self.plan_error = None;
        if !wants_plan(&args) {
            return;
        }
        self.plan_ticket = self.plan_ticket.wrapping_add(1);
        let ticket = self.plan_ticket;
        self.plan_loading = true;
        let mut preview = args;
        preview.extend(["--dry-run".into(), "--json".into(), "--no-color".into()]);
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match run_text(&dir, &preview) {
                Ok(out) => Msg::Preview(ticket, Ok(out)),
                Err(e) => Msg::Preview(ticket, Err(format!("{e:#}"))),
            };
            let _ = tx.send(msg);
        });
    }

    fn run_confirmed(&mut self) {
        let Some(args) = self.confirm.take() else {
            return;
        };
        self.spawn(&args);
    }

    fn spawn(&mut self, args: &[String]) {
        if self.running.is_some() {
            self.push_log("wait for the current stackr command to finish".into());
            return;
        }
        let label = args.join(" ");
        match start_command(&self.dir, args) {
            Ok((stdin, mut child, stdout, stderr)) => {
                self.running = Some(label.clone());
                self.child_pid = Some(child.id());
                self.run = Some(Run::new(args.to_vec(), self.plan_steps.take()));
                self.show_run = true;
                self.run_started = Some(Instant::now());
                self.run_elapsed = None;
                self.stdin = Some(stdin);
                self.push_log(format!("$ stackr {label}"));
                self.output_scroll.scroll_to_bottom();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let tx_out = tx.clone();
                    let stdout_thread = std::thread::spawn(move || {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            if tx_out.send(Msg::Out(line)).is_err() {
                                break;
                            }
                        }
                    });
                    let tx_err = tx.clone();
                    let stderr_thread = std::thread::spawn(move || {
                        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                            if tx_err.send(Msg::Out(line)).is_err() {
                                break;
                            }
                        }
                    });
                    let code = child.wait().ok().and_then(|status| status.code());
                    let _ = stdout_thread.join();
                    let _ = stderr_thread.join();
                    let _ = tx.send(Msg::Finished(label, code));
                });
            }
            Err(e) => self.push_log(format!("{e:#}")),
        }
    }

    fn submit_password(&mut self) {
        if self.sudo_for.is_none() {
            return;
        }
        if let Some(stdin) = self.stdin.as_mut() {
            let line = sudo_reply(&self.password);
            let _ = stdin.write_all(line.as_bytes());
            let _ = stdin.flush();
        }
        self.password.clear();
        self.sudo_for = None;
        self.field = Field::Search;
    }

    fn save_editor(&mut self) {
        self.settings.editor = self.settings.editor.trim().to_string();
        match save_settings(&self.settings_path, &self.settings) {
            Ok(()) => self.push_log(format!("saved editor ({})", editor_program(&self.settings))),
            Err(e) => self.push_log(format!("could not save settings: {e:#}")),
        }
    }

    fn toggle_theme(&mut self) {
        let next = !self.settings.light();
        self.settings.set_light(next);
        set_light_theme(next);
        match save_settings(&self.settings_path, &self.settings) {
            Ok(()) => self.push_log(format!("theme {}", if next { "light" } else { "dark" })),
            Err(e) => self.push_log(format!("could not save theme: {e:#}")),
        }
    }

    fn load_config_drafts(&mut self) {
        let Some(root) = self.stack_root() else {
            return;
        };
        self.stackr_yml = load_stackr_yml_draft(&root);
        self.mcp_draft = load_mcp_server_draft(&root);
    }

    /// Re-read only `packages:` after `stackr packages add|remove`, so unsaved edits in
    /// the other stackr.yml fields survive.
    fn reload_packages(&mut self) {
        if let Some(root) = self.stack_root() {
            self.stackr_yml.packages = load_stackr_yml_draft(&root).packages;
        }
    }

    /// Typed package name, or a log hint when empty.
    fn package_name(&mut self) -> Option<String> {
        let name = self.package_draft.trim().to_string();
        if name.is_empty() {
            self.push_log("enter a package name, for example ripgrep".into());
            self.field = Field::PackageName;
            return None;
        }
        Some(name)
    }

    fn add_package(&mut self) {
        if let Some(name) = self.package_name() {
            self.package_draft.clear();
            self.ask(vec!["packages".into(), "add".into(), name]);
        }
    }

    /// Run `stackr search <q> --json` off the UI thread. Registry lookups can be slow.
    fn search_packages(&mut self) {
        let q = self.pkg_query.trim().to_string();
        if !valid_search_query(&q) {
            self.pkg_error = Some(
                "Enter a package name: letters, digits, and . _ + @ / - (no leading dash or dot)."
                    .into(),
            );
            self.field = Field::PackageSearch;
            return;
        }
        self.pkg_ticket = self.pkg_ticket.wrapping_add(1);
        let ticket = self.pkg_ticket;
        self.pkg_searching = true;
        self.pkg_error = None;
        self.pkg_searched = q.clone();
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let body = run_collect(&dir, &["search", &q, "--json"]).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::PkgSearch(ticket, body));
        });
    }

    fn install_package_now(&mut self) {
        if let Some(name) = self.package_name() {
            self.ask(vec!["install-package".into(), name]);
        }
    }

    fn save_stackr_yml(&mut self) {
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot save stackr.yml".into());
            return;
        };
        match save_stackr_yml_draft(&root, &self.stackr_yml) {
            Ok(()) => {
                self.push_log(format!("saved {}", root.join("stackr.yml").display()));
                self.stackr_yml = load_stackr_yml_draft(&root);
            }
            Err(e) => self.push_log(format!("could not save stackr.yml: {e:#}")),
        }
    }

    fn save_mcp_yml(&mut self) {
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot save mcp-server.yml".into());
            return;
        };
        match save_mcp_server_draft(&root, &self.mcp_draft) {
            Ok(()) => {
                self.push_log(format!("saved {}", root.join("mcp-server.yml").display()));
                self.mcp_draft = load_mcp_server_draft(&root);
            }
            Err(e) => self.push_log(format!("could not save mcp-server.yml: {e:#}")),
        }
    }

    fn open_config(&mut self, id: &str) {
        let dir = self.dir.clone();
        let editor = editor_program(&self.settings);
        let tx = self.tx.clone();
        let id = id.to_string();
        std::thread::spawn(move || match run_collect(&dir, &["app", "path", &id]) {
            Ok(path) => open_in_editor(&editor, path.trim(), &tx),
            Err(e) => {
                let _ = tx.send(Msg::Line(format!("app path: {e:#}")));
            }
        });
    }

    /// `$STACKR_DIR/config/apps/<id>.yml` — create empty file if missing, then open.
    fn reload_user_cfg(&mut self, id: &str, services: &[present::InfoService]) {
        if let Some(root) = self.stack_root() {
            self.user_cfg = load_user_config_draft(&root, id, services);
        } else {
            self.user_cfg = empty_user_config_draft(services);
        }
        self.user_focus = UserFocus::Cwd;
    }

    fn save_user_cfg(&mut self) {
        let Some(id) = self.expanded.clone() else {
            return;
        };
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot save user config".into());
            return;
        };
        for (i, s) in self.user_cfg.services.iter().enumerate() {
            if !s.port.trim().is_empty() && s.port.trim().parse::<u16>().is_err() {
                self.push_log(format!("Port for {} must be a number (row {i}).", s.id));
                return;
            }
        }
        match save_user_config_draft(&root, &id, &self.user_cfg) {
            Ok(path) => {
                self.push_log(format!("saved {}", path.display()));
                let services = self
                    .infos
                    .get(&id)
                    .and_then(|r| r.as_ref().ok())
                    .map(|i| i.service_list.clone())
                    .unwrap_or_default();
                self.reload_user_cfg(&id, &services);
            }
            Err(e) => self.push_log(format!("user config save: {e:#}")),
        }
    }

    fn open_user_config(&mut self, id: &str) {
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot open user config".into());
            return;
        };
        let path = root.join("config").join("apps").join(format!("{id}.yml"));
        if let Some(parent) = path.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            self.push_log(format!("user config dir: {e}"));
            return;
        }
        if !path.is_file()
            && let Err(e) = std::fs::write(
                &path,
                "# cwd, service_env, services overrides — see docs/apps.md\n",
            )
        {
            self.push_log(format!("user config create: {e}"));
            return;
        }
        let editor = editor_program(&self.settings);
        let tx = self.tx.clone();
        let shown = path.display().to_string();
        std::thread::spawn(move || open_in_editor(&editor, &shown, &tx));
    }

    /// `$STACKR_DIR/services/<id>/service.yml` in the preferred editor.
    fn open_service_yml(&mut self, id: &str) {
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot open service.yml".into());
            return;
        };
        let path = root.join("services").join(id).join("service.yml");
        if !path.is_file() {
            self.push_log(format!("missing {}", path.display()));
            return;
        }
        let editor = editor_program(&self.settings);
        let tx = self.tx.clone();
        let shown = path.display().to_string();
        std::thread::spawn(move || open_in_editor(&editor, &shown, &tx));
    }

    fn open_host_svc_editor(&mut self, id: &str) {
        self.host_svc_is_new = false;
        self.host_svc_delete_confirm = false;
        self.svc_expanded = Some(id.to_string());
        self.host_svc_id = id.to_string();
        self.host_svc_focus = HostSvcFocus::Start;
        self.field = Field::HostSvc;
        if let Some(root) = self.stack_root() {
            self.host_svc = load_host_service_draft(&root, id);
        } else {
            self.host_svc = HostServiceDraft::default();
            self.push_log("stack directory unknown; cannot load service.yml".into());
        }
    }

    fn close_host_svc_editor(&mut self) {
        self.svc_expanded = None;
        self.host_svc_is_new = false;
        self.host_svc_id.clear();
        self.host_svc = HostServiceDraft::default();
        self.host_svc_delete_confirm = false;
        if matches!(self.field, Field::HostSvc) {
            self.field = Field::Search;
        }
    }

    /// Open empty Add service form — nothing written until Save.
    fn begin_add_service(&mut self) {
        self.host_svc_is_new = true;
        self.host_svc_delete_confirm = false;
        self.svc_expanded = None;
        self.host_svc_id.clear();
        self.host_svc = HostServiceDraft::default();
        self.host_svc_focus = HostSvcFocus::Id;
        self.field = Field::HostSvc;
    }

    fn save_host_svc(&mut self) {
        let id = self.host_svc_id.trim().to_string();
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot save service.yml".into());
            return;
        };
        if self.host_svc_is_new {
            let path = root.join("services").join(&id).join("service.yml");
            if path.is_file() {
                self.push_log(format!("service {id:?} already exists — pick another id"));
                return;
            }
        }
        match save_host_service_draft(&root, &id, &self.host_svc) {
            Ok(path) => {
                self.push_log(format!("saved {}", path.display()));
                self.host_svc_is_new = false;
                self.host_svc_id = id.clone();
                self.svc_expanded = Some(id.clone());
                self.host_svc = load_host_service_draft(&root, &id);
                self.host_svc_delete_confirm = false;
                self.load_services();
            }
            Err(e) => self.push_log(format!("could not save service.yml: {e:#}")),
        }
    }

    fn delete_host_svc(&mut self) {
        if self.host_svc_is_new {
            self.close_host_svc_editor();
            return;
        }
        let id = self.host_svc_id.trim().to_string();
        if id.is_empty() {
            self.push_log("no service selected".into());
            return;
        }
        if !self.host_svc_delete_confirm {
            self.host_svc_delete_confirm = true;
            self.push_log(format!(
                "click Confirm Delete to remove services/{id}/ (cannot undo)"
            ));
            return;
        }
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown; cannot delete service".into());
            return;
        };
        match delete_host_service(&root, &id) {
            Ok(()) => {
                self.push_log(format!("deleted services/{id}/"));
                self.close_host_svc_editor();
                self.load_services();
            }
            Err(e) => {
                self.host_svc_delete_confirm = false;
                self.push_log(format!("could not delete service: {e:#}"));
            }
        }
    }

    fn mcp_run_status(&self) -> (bool, String) {
        let Some(root) = self.stack_root() else {
            return (false, "stack dir unknown".into());
        };
        let path = root.join("run").join("mcp-server.yml");
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (false, "stopped — configure on Settings".into());
        };
        let mut pid: Option<u32> = None;
        let mut host = "127.0.0.1".to_string();
        let mut port: Option<u16> = None;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("pid:") {
                pid = rest.trim().parse().ok();
            } else if let Some(rest) = line.strip_prefix("host:") {
                host = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("port:") {
                port = rest.trim().parse().ok();
            }
        }
        let running = pid.is_some_and(|p| std::path::Path::new(&format!("/proc/{p}")).exists());
        if running {
            let url = port
                .map(|p| format!("http://{host}:{p}/mcp"))
                .unwrap_or_default();
            (true, format!("running — {url}"))
        } else {
            (false, "stopped — configure / start on Settings".into())
        }
    }

    fn stack_root(&self) -> Option<std::path::PathBuf> {
        if !self.stack_dir.is_empty() {
            return Some(std::path::PathBuf::from(&self.stack_dir));
        }
        if let Some(d) = &self.dir {
            return Some(std::path::PathBuf::from(d));
        }
        if let Ok(d) = std::env::var("STACKR_DIR") {
            let t = d.trim();
            if !t.is_empty() {
                return Some(std::path::PathBuf::from(t));
            }
        }
        // Match CLI default when gui launched without --dir (no stackr-core link).
        std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(std::path::PathBuf::from)
            .map(|h| h.join(".stackr"))
    }

    /// Open a path under `$STACKR_DIR`. Files can be created with a stub when missing.
    fn open_stack_path(&mut self, rel: &str, create_if_missing: bool, as_dir: bool) {
        let Some(root) = self.stack_root() else {
            self.push_log("stack directory unknown".into());
            return;
        };
        let path = root.join(rel);
        if !path.exists() {
            if !create_if_missing {
                self.push_log(format!("missing {}", path.display()));
                return;
            }
            if as_dir {
                if let Err(e) = std::fs::create_dir_all(&path) {
                    self.push_log(format!("could not create {}: {e}", path.display()));
                    return;
                }
            } else {
                if let Some(parent) = path.parent()
                    && let Err(e) = std::fs::create_dir_all(parent)
                {
                    self.push_log(format!("could not create {}: {e}", parent.display()));
                    return;
                }
                let stub = match rel {
                    "stackr.yml" => {
                        "shell: bash\njobs: 8\ncheck_ttl: 6h\npath_refresh_timeout: 10s\nstep_timeout: 1h\n"
                    }
                    "mcp-server.yml" => "host: 127.0.0.1\nport: 3921\n",
                    "webui.yml" => "# optional web UI overrides\n",
                    "env.sh" => "# shell env lines for installed apps (stackr appends here)\n",
                    _ => "",
                };
                if let Err(e) = std::fs::write(&path, stub) {
                    self.push_log(format!("could not create {}: {e}", path.display()));
                    return;
                }
            }
        }
        let editor = editor_program(&self.settings);
        let tx = self.tx.clone();
        let shown = path.display().to_string();
        std::thread::spawn(move || open_in_editor(&editor, &shown, &tx));
    }

    fn open_log(&mut self) {
        let Some(path) = self.run.as_ref().and_then(|r| r.log_file.clone()) else {
            return;
        };
        let editor = editor_program(&self.settings);
        let tx = self.tx.clone();
        std::thread::spawn(move || open_in_editor(&editor, &path, &tx));
    }

    /// Stop the running stackr and every process it started. The run shows as Stopped.
    fn stop_run(&mut self) {
        let Some(pid) = self.child_pid else {
            return;
        };
        let Some(run) = self
            .run
            .as_mut()
            .filter(|r| r.is_running() && !r.stop_requested)
        else {
            return;
        };
        run.stop_requested = true;
        self.sudo_for = None;
        self.password.clear();
        self.stdin = None;
        self.push_log(format!("stopping stackr (pid {pid})"));
        std::thread::spawn(move || kill::stop_tree(pid));
    }

    /// Leave the run view for the page underneath. A running process keeps it up.
    fn close_run(&mut self) {
        if self.running.is_none() {
            self.show_run = false;
        }
    }

    /// Open one app's card on Apps. Search is set to its id so a filter cannot hide it.
    fn show_app(&mut self, id: String) {
        self.filter = StatusFilter::All;
        self.stack_filter = StackFilter::All;
        self.category = None;
        self.query = id.clone();
        self.go(Page::Apps);
        self.load_info(&id);
        self.expanded = Some(id);
    }

    fn show_updates(&mut self) {
        self.filter = StatusFilter::Updates;
        self.stack_filter = StackFilter::All;
        self.category = None;
        self.query.clear();
        self.go(Page::Apps);
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.close_run();
        if matches!(page, Page::Doctor) {
            self.load_doctor();
        }
        if matches!(page, Page::Stacks) {
            self.load_stacks();
        }
        if matches!(page, Page::Services) {
            self.load_services();
        }
        if self.sudo_for.is_some() {
            self.field = Field::Password;
        } else if matches!(page, Page::Stacks) {
            self.field = Field::StackSource;
        } else if matches!(page, Page::Settings) {
            self.load_config_drafts();
            self.load_services();
            self.load_host_and_cache();
            self.field = Field::StackrShell;
        } else {
            self.field = Field::Search;
        }
    }

    fn cancel_confirm(&mut self) {
        self.confirm = None;
        self.plan_error = None;
        self.plan_preview = None;
        self.plan_loading = false;
    }

    fn submit_pin(&mut self) {
        let Some(id) = self.expanded.clone() else {
            return;
        };
        let Some(version) = pin_version_arg(&self.pin_draft) else {
            return;
        };
        self.ask(vec!["app".into(), "pin".into(), id, version]);
    }

    /// Run is offered once the plan is on screen and the dry run did not fail.
    fn can_accept(&self) -> bool {
        self.confirm.is_some() && !self.plan_loading && self.plan_error.is_none()
    }

    fn accept_confirm(&mut self) {
        if !self.can_accept() {
            return;
        }
        self.plan_preview = None;
        self.plan_loading = false;
        self.run_confirmed();
    }

    /// Text fields on screen now, in Tab order. Keys only ever edit one of these, so
    /// typing on a page without a field does nothing.
    fn fields_on_screen(&self) -> Vec<Field> {
        if self.sudo_for.is_some() {
            return vec![Field::Password];
        }
        if self.run_visible() || self.confirm.is_some() {
            return Vec::new();
        }
        match self.page {
            Page::Apps if self.expanded.is_some() => {
                vec![Field::Search, Field::Pin, Field::UserConfig]
            }
            Page::Apps => vec![Field::Search],
            Page::Stacks => vec![
                Field::StackSource,
                Field::StackRef,
                Field::StackSubdir,
                Field::StackName,
            ],
            Page::Settings => vec![
                Field::StackrShell,
                Field::StackrJobs,
                Field::StackrCheckTtl,
                Field::StackrGithubToken,
                Field::StackrPathRefresh,
                Field::StackrStepTimeout,
                Field::StackrRequireChecksum,
                Field::ProvidersEnabled,
                Field::ProvidersPrefer,
                Field::ProvidersAllowSudo,
                Field::ProvidersMinTrust,
                Field::PackageName,
                Field::PackageSearch,
                Field::McpHost,
                Field::McpPort,
                Field::Editor,
            ],
            Page::Services if self.svc_expanded.is_some() || self.host_svc_is_new => {
                vec![Field::HostSvc]
            }
            Page::Dashboard | Page::Setup | Page::Services | Page::Doctor => Vec::new(),
        }
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Cx<Self>) {
        let key = ev.keystroke.key.as_str();
        let mods = ev.keystroke.modifiers;
        if key == "escape" && self.sudo_for.is_none() && self.confirm.is_some() {
            self.cancel_confirm();
            return;
        }
        if key == "escape" && self.show_run && self.running.is_none() {
            self.close_run();
            return;
        }
        let busy = self.confirm.is_some() || self.running.is_some();
        // Window shortcuts: Ctrl+1..7 pages, Ctrl+F search, Ctrl+R reload.
        if mods.control && !mods.alt && !mods.platform && !busy {
            let page = match key {
                "1" => Some(Page::Dashboard),
                "2" => Some(Page::Apps),
                "3" => Some(Page::Setup),
                "4" => Some(Page::Stacks),
                "5" => Some(Page::Services),
                "6" => Some(Page::Doctor),
                "7" => Some(Page::Settings),
                _ => None,
            };
            if let Some(page) = page {
                self.go(page);
                return;
            }
            if key == "f" {
                self.go(Page::Apps);
                self.close_run();
                self.field = Field::Search;
                return;
            }
            if key == "r" {
                self.refresh(cx);
                return;
            }
        }
        let fields = self.fields_on_screen();
        if fields.is_empty() {
            if key == "enter" && self.confirm.is_some() && self.running.is_none() {
                self.accept_confirm();
            }
            return;
        }
        if !fields.contains(&self.field) {
            self.field = fields[0];
        }
        if key == "tab" {
            let i = fields.iter().position(|f| *f == self.field).unwrap_or(0);
            let n = fields.len();
            self.field = fields[if mods.shift {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            }];
            return;
        }
        if key == "escape" {
            match self.field {
                Field::Search if !self.query.is_empty() => self.query.clear(),
                Field::Pin => self.field = Field::Search,
                _ => {}
            }
            return;
        }
        if key == "enter" {
            match self.field {
                Field::Editor => self.save_editor(),
                Field::Password => self.submit_password(),
                Field::Pin => self.submit_pin(),
                Field::StackSource | Field::StackRef | Field::StackSubdir | Field::StackName => {
                    self.submit_add()
                }
                Field::StackrShell
                | Field::StackrJobs
                | Field::StackrCheckTtl
                | Field::StackrGithubToken
                | Field::StackrPathRefresh
                | Field::StackrStepTimeout
                | Field::StackrRequireChecksum
                | Field::ProvidersEnabled
                | Field::ProvidersPrefer
                | Field::ProvidersAllowSudo
                | Field::ProvidersMinTrust => self.save_stackr_yml(),
                Field::McpHost | Field::McpPort => self.save_mcp_yml(),
                Field::PackageName => self.add_package(),
                Field::PackageSearch => self.search_packages(),
                Field::UserConfig => self.save_user_cfg(),
                Field::HostSvc => self.save_host_svc(),
                Field::Search => {}
            }
            return;
        }
        if self.field == Field::UserConfig {
            let focus = self.user_focus;
            if let Some(target) = user_focus_value_mut(&mut self.user_cfg, focus) {
                if mods.control && !mods.alt && !mods.platform {
                    match key {
                        "v" => {
                            if let Some(item) = cx.read_from_clipboard()
                                && let Some(text) = item.text()
                                && let Some(text) = paste_line(&text)
                            {
                                target.push_str(&text);
                            }
                        }
                        "u" => target.clear(),
                        "w" => {
                            delete_word(target);
                        }
                        _ => {}
                    }
                } else {
                    match key {
                        "backspace" => {
                            target.pop();
                        }
                        "space" => target.push(' '),
                        other if other.chars().count() == 1 && !mods.modified() => {
                            target.push_str(other);
                        }
                        _ => {}
                    }
                }
            }
            return;
        }
        if self.field == Field::HostSvc {
            let focus = self.host_svc_focus;
            if matches!(focus, HostSvcFocus::Id) && !self.host_svc_is_new {
                return;
            }
            let target = host_svc_focus_value_mut(&mut self.host_svc, &mut self.host_svc_id, focus);
            if mods.control && !mods.alt && !mods.platform {
                match key {
                    "v" => {
                        if let Some(item) = cx.read_from_clipboard()
                            && let Some(text) = item.text()
                            && let Some(text) = paste_line(&text)
                        {
                            target.push_str(&text);
                        }
                    }
                    "u" => target.clear(),
                    "w" => delete_word(target),
                    _ => {}
                }
            } else {
                match key {
                    "backspace" => {
                        target.pop();
                    }
                    "space" => target.push(' '),
                    other if other.chars().count() == 1 && !mods.modified() => {
                        target.push_str(other);
                    }
                    _ => {}
                }
            }
            return;
        }
        let target = match self.field {
            Field::Password => &mut self.password,
            Field::Editor => &mut self.settings.editor,
            Field::Pin => &mut self.pin_draft,
            Field::StackSource => &mut self.add_form.source,
            Field::StackRef => &mut self.add_form.git_ref,
            Field::StackSubdir => &mut self.add_form.subdir,
            Field::StackName => &mut self.add_form.name,
            Field::StackrShell => &mut self.stackr_yml.shell,
            Field::StackrJobs => &mut self.stackr_yml.jobs,
            Field::StackrCheckTtl => &mut self.stackr_yml.check_ttl,
            Field::StackrGithubToken => &mut self.stackr_yml.github_token_env,
            Field::StackrPathRefresh => &mut self.stackr_yml.path_refresh_timeout,
            Field::StackrStepTimeout => &mut self.stackr_yml.step_timeout,
            Field::StackrRequireChecksum => &mut self.stackr_yml.require_checksum,
            Field::ProvidersEnabled => &mut self.stackr_yml.providers_enabled,
            Field::ProvidersPrefer => &mut self.stackr_yml.providers_prefer,
            Field::ProvidersAllowSudo => &mut self.stackr_yml.providers_allow_sudo,
            Field::ProvidersMinTrust => &mut self.stackr_yml.providers_min_trust,
            Field::PackageName => &mut self.package_draft,
            Field::PackageSearch => &mut self.pkg_query,
            Field::McpHost => &mut self.mcp_draft.host,
            Field::McpPort => &mut self.mcp_draft.port,
            Field::Search => &mut self.query,
            Field::UserConfig | Field::HostSvc => unreachable!("handled above"),
        };
        if mods.control && !mods.alt && !mods.platform {
            match key {
                "v" => {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(text) = item.text()
                        && let Some(text) = paste_line(&text)
                    {
                        target.push_str(&text);
                    }
                }
                "u" => target.clear(),
                "w" => delete_word(target),
                _ => {}
            }
            return;
        }
        match key {
            "backspace" => {
                target.pop();
            }
            "space" => target.push(' '),
            other if other.chars().count() == 1 && !mods.modified() => {
                target.push_str(other);
            }
            _ => {}
        }
    }
}

impl Render for StackrWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Cx<Self>) -> impl IntoElement {
        if !self.did_focus {
            self.did_focus = true;
            window.focus(&self.focus);
        }
        let viewport = window.viewport_size();
        self.narrow = viewport.width < px(960.);
        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.header(cx));
        div()
            .id("shell")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                this.on_key(ev, cx);
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if let Some((origin_x, origin_w)) = this.sidebar_drag {
                    let dx = f32::from(ev.position.x) - origin_x;
                    this.sidebar_width = (origin_w + dx).clamp(SIDEBAR_MIN, SIDEBAR_MAX);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.sidebar_drag.take().is_some() {
                        // Snap out of the label-wrap dead zone.
                        if this.sidebar_width <= SIDEBAR_ICON {
                            this.sidebar_width = SIDEBAR_MIN;
                        } else if this.sidebar_width < SIDEBAR_SNAP_OPEN {
                            this.sidebar_width = SIDEBAR_DEFAULT;
                        }
                        cx.notify();
                    }
                }),
            )
            .flex()
            .w(viewport.width)
            .h(viewport.height)
            .overflow_hidden()
            .bg(rgb(c_bg()))
            .text_color(rgb(c_text()))
            .child(self.sidebar(cx))
            .child(self.sidebar_resizer(cx))
            .child(
                main.child(
                    div()
                        .id("pane")
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .child(self.body(cx)),
                )
                .child(self.footer(cx)),
            )
    }
}

impl StackrWindow {
    fn sidebar_icon_only(&self) -> bool {
        self.sidebar_width <= SIDEBAR_ICON
    }

    fn sidebar_resizer(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let origin_w = self.sidebar_width;
        // Thin grab strip after the sidebar — do not overlap nav hit targets.
        div()
            .id("sidebar-resizer")
            .w(px(4.))
            .flex_shrink_0()
            .cursor_col_resize()
            .hover(|s| s.bg(rgb(c_accent())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    this.sidebar_drag = Some((f32::from(ev.position.x), origin_w));
                    cx.notify();
                }),
            )
    }

    fn sidebar(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let icons = self.sidebar_icon_only();
        let mut col = div()
            .flex()
            .flex_col()
            .w(px(self.sidebar_width))
            .flex_shrink_0()
            .bg(rgb(c_panel()))
            .border_r_1()
            .border_color(rgb(c_border()))
            .when(icons, |el| el.px(px(4.)).py(px(10.)).items_center())
            .when(!icons, |el| el.p(px(16.)))
            .gap(px(6.))
            .overflow_hidden();
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap(px(if icons { 6. } else { 10. }))
                .pb(px(8.))
                .when(icons, |el| el.flex_col().w_full().items_center())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .when(icons, |el| el.justify_center())
                        .when(!icons, |el| el.w_full())
                        .child(
                            // Sync BGRA frames — do NOT use img("icon.png"): gpui 0.2.2
                            // treats that string as a URI, so the mark never loads.
                            // Asset is already rounded; extra .rounded() AA'd a pale rim.
                            gpui::img(ImageSource::Render(self.brand.clone()))
                                .id("brand-mark")
                                .size(px(28.))
                                .object_fit(ObjectFit::Contain)
                                .flex_shrink_0(),
                        )
                        .when(!icons, |el| {
                            el.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child("stackr"),
                            )
                        })
                        .when(!icons, |el| el.child(self.sidebar_toggle_btn(cx))),
                )
                .when(icons, |el| el.child(self.sidebar_toggle_btn(cx))),
        );
        // Path lives in the footer (same as webui), not under the brand.
        col = col
            .child(nav_btn(
                "icons/dashboard.svg",
                "Dashboard",
                icons,
                matches!(self.page, Page::Dashboard),
                None,
                cx,
                |this, cx| {
                    this.go(Page::Dashboard);
                    cx.notify();
                },
                |_, _| {},
            ))
            .child(nav_btn(
                "icons/apps.svg",
                "Apps",
                icons,
                matches!(self.page, Page::Apps),
                Some(update_count(&self.rows)).filter(|n| *n > 0),
                cx,
                |this, cx| {
                    this.go(Page::Apps);
                    cx.notify();
                },
                |this, cx| {
                    this.show_updates();
                    cx.notify();
                },
            ))
            .child(nav_btn(
                "icons/setup.svg",
                "Setup",
                icons,
                matches!(self.page, Page::Setup),
                None,
                cx,
                |this, cx| {
                    this.go(Page::Setup);
                    cx.notify();
                },
                |_, _| {},
            ))
            .child(nav_btn(
                "icons/stacks.svg",
                "Stacks",
                icons,
                matches!(self.page, Page::Stacks),
                None,
                cx,
                |this, cx| {
                    this.go(Page::Stacks);
                    cx.notify();
                },
                |_, _| {},
            ))
            .child(nav_btn(
                "icons/services.svg",
                "Services",
                icons,
                matches!(self.page, Page::Services),
                Some(self.services.iter().filter(|s| s.running()).count()).filter(|n| *n > 0),
                cx,
                |this, cx| {
                    this.go(Page::Services);
                    cx.notify();
                },
                |_, _| {},
            ))
            .child(nav_btn(
                "icons/doctor.svg",
                "Doctor",
                icons,
                matches!(self.page, Page::Doctor),
                Some(self.issues.len()).filter(|n| *n > 0),
                cx,
                |this, cx| {
                    this.go(Page::Doctor);
                    cx.notify();
                },
                |this, cx| {
                    this.go(Page::Doctor);
                    cx.notify();
                },
            ))
            .child(div().flex_1())
            .child(nav_btn(
                "icons/settings.svg",
                "Settings",
                icons,
                matches!(self.page, Page::Settings),
                None,
                cx,
                |this, cx| {
                    this.go(Page::Settings);
                    cx.notify();
                },
                |_, _| {},
            ))
            .child(nav_btn(
                "icons/github.svg",
                "GitHub",
                icons,
                false,
                None,
                cx,
                |this, cx| {
                    this.open_url(REPO_URL);
                    cx.notify();
                },
                |_, _| {},
            ));
        if !icons {
            col = col.child(
                div()
                    .px(px(10.))
                    .pt(px(8.))
                    .pb(px(4.))
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child(if self.stack_dir.is_empty() {
                        "Resolving directory…".to_string()
                    } else {
                        self.stack_dir.clone()
                    }),
            );
        }
        col = col.child(
            div()
                .text_xs()
                .text_color(rgb(c_muted()))
                .when(icons, |el| el.hidden())
                .child(self.status.clone()),
        );
        col
    }

    fn sidebar_toggle_btn(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        div()
            .id("sidebar-toggle")
            .flex()
            .items_center()
            .justify_center()
            .size(px(32.))
            .rounded(px(8.))
            .flex_shrink_0()
            .text_color(rgb(c_muted()))
            .hover(|s| s.bg(rgb(c_card_hover())).text_color(rgb(c_text())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.sidebar_width = if this.sidebar_icon_only() {
                        SIDEBAR_DEFAULT
                    } else {
                        SIDEBAR_MIN
                    };
                    cx.notify();
                }),
            )
            .child(
                svg()
                    .path("icons/collapse.svg")
                    .size(px(18.))
                    .text_color(rgb(c_muted())),
            )
    }

    fn open_url(&mut self, url: &str) {
        let url = url.to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let status = Command::new("xdg-open").arg(&url).status();
            match status {
                Ok(s) if s.success() => {}
                Ok(_) | Err(_) => {
                    let _ = tx.send(Msg::Line(format!(
                        "open {url} (copy from browser if needed)"
                    )));
                }
            }
        });
    }

    /// The run view is up: a process is running, or the last one has not been closed.
    fn run_visible(&self) -> bool {
        self.run.is_some() && (self.running.is_some() || self.show_run)
    }

    fn header(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let showing_run = self.run_visible();
        let running = if showing_run {
            self.run.as_ref().map(|r| one_line(&r.label(), 90))
        } else {
            None
        };
        let pending = self.confirm.clone();
        let title = if let Some(run) = self.run.as_ref().filter(|_| showing_run) {
            run.title()
        } else if pending.is_some() {
            "Plan"
        } else {
            match self.page {
                Page::Dashboard => "Dashboard",
                Page::Apps => "Apps",
                Page::Setup => "Setup",
                Page::Stacks => "Stacks",
                Page::Services => "Services",
                Page::Doctor => "Doctor",
                Page::Settings => "Settings",
            }
        };
        let blurb = if let Some(cmd) = &running {
            if self.running.is_some() {
                format!("stackr {cmd}. The list reloads when it finishes.")
            } else {
                format!("stackr {cmd}. Escape or Done goes back.")
            }
        } else if let Some(args) = &pending {
            let what = if self.plan_error.is_some() {
                "Escape goes back."
            } else if self.plan_loading {
                "Reading the plan. Escape cancels."
            } else {
                "Enter runs it. Escape cancels."
            };
            format!("stackr {}. {what}", one_line(&args.join(" "), 90))
        } else {
            match self.page {
                Page::Dashboard => "Overview of this machine.".to_string(),
                Page::Apps => {
                    "Each card acts. Confirm shows the plan before anything changes.".to_string()
                }
                Page::Setup => {
                    "Choose what should be enabled. The plan shows installs and uninstalls first."
                        .to_string()
                }
                Page::Stacks => {
                    "App collections from a directory or git repo, copied into apps/ disabled."
                        .to_string()
                }
                Page::Services => {
                    "App services and standalone services. Start and stop via the CLI.".to_string()
                }
                Page::Doctor => "Problems only. One fix at a time.".to_string(),
                Page::Settings => {
                    "Directory, stackr.yml, config paths, editor, and the CLI.".to_string()
                }
            }
        };
        let mut actions = div().flex().items_center().gap(px(8.));
        if showing_run
            && self.running.is_some()
            && self.run.as_ref().is_some_and(|r| !r.stop_requested)
        {
            actions = actions.child(danger_btn("Stop", cx, |this, cx| {
                this.stop_run();
                cx.notify();
            }));
        }
        if showing_run && self.running.is_none() {
            if self.run.as_ref().is_some_and(|r| r.log_file.is_some()) {
                actions = actions.child(outline_btn("Open log", cx, |this, cx| {
                    this.open_log();
                    cx.notify();
                }));
            }
            actions = actions.child(primary_btn("Done", cx, |this, cx| {
                this.close_run();
                cx.notify();
            }));
        }
        if running.is_none() && pending.is_none() && matches!(self.page, Page::Setup) {
            actions = actions
                .child(outline_btn("Reset", cx, |this, cx| {
                    this.reset_setup();
                    cx.notify();
                }))
                .child(primary_btn("Review plan", cx, |this, cx| {
                    this.submit_setup();
                    cx.notify();
                }));
        }
        if running.is_none() && pending.is_none() && matches!(self.page, Page::Stacks) {
            actions = actions.child(primary_btn("Sync all", cx, |this, cx| {
                this.ask(vec!["stack".into(), "sync".into(), "--yes".into()]);
                cx.notify();
            }));
        }
        if running.is_none() && pending.is_none() && matches!(self.page, Page::Apps) {
            actions = actions.child(self.search_box(cx));
        }
        if running.is_none()
            && pending.is_none()
            && matches!(self.page, Page::Dashboard | Page::Apps)
        {
            actions = actions.child(primary_btn("Refresh", cx, |this, cx| {
                this.refresh(cx);
            }));
        }
        div()
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .px(px(24.))
            .pt(px(28.))
            .pb(px(8.))
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(240.))
                    .gap(px(4.))
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(title),
                    )
                    .child(div().text_xs().text_color(rgb(c_muted())).child(blurb)),
            )
            .child(actions.flex_shrink_0())
    }

    fn search_box(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let focused = self.field == Field::Search;
        let query = caret_text(&self.query, "Search apps", focused);
        div()
            .w(px(if self.narrow { 200. } else { 280. }))
            .px(px(12.))
            .py(px(8.))
            .border_1()
            .border_color(rgb(if focused { c_text() } else { c_border() }))
            .rounded(px(8.))
            .bg(rgb(c_card()))
            .text_sm()
            .text_color(rgb(if focused || !self.query.is_empty() {
                c_text()
            } else {
                c_muted()
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.field = Field::Search;
                    window.focus(&this.focus);
                    cx.notify();
                }),
            )
            .child(query)
    }

    fn metrics(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let (n, enabled, installed) = counts(&self.rows);
        let missing = missing_count(&self.rows);
        let updates = update_count(&self.rows);
        let doctor = self.issues.len();
        let services_up = self.services.iter().filter(|s| s.running()).count();
        div()
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .gap(px(12.))
            .child(self.metric_btn(n, "Apps", false, cx, |this, cx| {
                this.filter = StatusFilter::All;
                this.stack_filter = StackFilter::All;
                this.go(Page::Apps);
                cx.notify();
            }))
            .child(self.metric_btn(enabled, "Enabled", false, cx, |this, cx| {
                this.filter = StatusFilter::Enabled;
                this.stack_filter = StackFilter::All;
                this.go(Page::Apps);
                cx.notify();
            }))
            .child(
                self.metric_btn(installed, "Installed", false, cx, |this, cx| {
                    this.filter = StatusFilter::Installed;
                    this.stack_filter = StackFilter::All;
                    this.go(Page::Apps);
                    cx.notify();
                }),
            )
            .child(
                self.metric_btn(missing, "Missing", missing > 0, cx, |this, cx| {
                    this.filter = StatusFilter::Enabled;
                    this.stack_filter = StackFilter::All;
                    this.go(Page::Apps);
                    cx.notify();
                }),
            )
            .child(
                self.metric_btn(updates, "Updates", updates > 0, cx, |this, cx| {
                    this.show_updates();
                    cx.notify();
                }),
            )
            .child(
                self.metric_btn(doctor, "Doctor", doctor > 0, cx, |this, cx| {
                    this.go(Page::Doctor);
                    cx.notify();
                }),
            )
            .child(
                self.metric_btn(services_up, "Services up", false, cx, |this, cx| {
                    this.go(Page::Services);
                    cx.notify();
                }),
            )
    }

    fn metric_btn(
        &self,
        n: usize,
        label: &'static str,
        alert: bool,
        cx: &mut Cx<Self>,
        on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
    ) -> impl IntoElement {
        div()
            .w(px(if self.narrow { 104. } else { 160. }))
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(if alert { c_turquoise() } else { c_border() }))
            .rounded(px(10.))
            .hover(|s| s.bg(rgb(c_card_hover())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| on(this, cx)),
            )
            .child(
                div()
                    .text_3xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(if alert { c_turquoise() } else { c_text() }))
                    .child(n.to_string()),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(label))
    }

    fn body(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        if self.run_visible() {
            return self.run_view(cx).into_any_element();
        }
        if self.confirm.is_some() {
            return self.plan_view(cx).into_any_element();
        }
        match self.page {
            Page::Dashboard => self.dashboard(cx).into_any_element(),
            Page::Apps => self.apps(cx).into_any_element(),
            Page::Setup => self.setup_page(cx).into_any_element(),
            Page::Stacks => self.stacks_page(cx).into_any_element(),
            Page::Services => self.services_page(cx).into_any_element(),
            Page::Doctor => self.doctor_page(cx).into_any_element(),
            Page::Settings => self.settings_page(cx).into_any_element(),
        }
    }

    fn plan_view(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let lines = if self.plan_loading && self.plan_preview.is_none() {
            vec!["Reading the plan…".to_string()]
        } else if let Some(lines) = &self.plan_preview {
            if lines.is_empty() {
                vec!["Nothing to do.".to_string()]
            } else {
                lines.clone()
            }
        } else if let Some(args) = &self.confirm {
            vec![confirm_blurb(args)]
        } else {
            Vec::new()
        };
        let mut buttons = div().flex().gap(px(8.));
        if self.can_accept() {
            buttons = buttons.child(primary_btn("Run", cx, |this, cx| {
                this.accept_confirm();
                cx.notify();
            }));
        }
        buttons = buttons.child(outline_btn(
            if self.plan_error.is_some() {
                "Back"
            } else {
                "Cancel"
            },
            cx,
            |this, cx| {
                this.cancel_confirm();
                cx.notify();
            },
        ));
        let mut col = div()
            .id("plan")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(24.))
            .py(px(8.))
            .gap(px(8.))
            .child(buttons);
        if let Some(err) = &self.plan_error {
            return col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(16.))
                    .bg(rgb(c_red_c_bg()))
                    .border_1()
                    .border_color(rgb(c_red()))
                    .rounded(px(10.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(c_red()))
                            .child("The dry run failed. Nothing was started."),
                    )
                    .child(div().text_sm().child(err.clone())),
            );
        }
        for line in lines {
            col = col.child(div().text_sm().child(line));
        }
        col
    }

    fn run_view(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut col = div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .pb(px(12.));
        let Some(run) = &self.run else {
            return col;
        };
        let outcome = run.outcome();
        let tone = match outcome {
            Outcome::Running => c_text(),
            Outcome::Ok => c_accent(),
            Outcome::Failed(_) => c_red(),
            Outcome::Stopped => c_turquoise(),
        };
        let elapsed = match (self.run_started, self.run_elapsed) {
            (Some(t), _) => elapsed_label(t.elapsed()),
            (None, Some(d)) => elapsed_label(d),
            (None, None) => String::new(),
        };
        let mut strip = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(8.))
            .mx(px(24.))
            .p(px(12.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(match outcome {
                Outcome::Running => c_border(),
                Outcome::Ok => c_accent(),
                Outcome::Failed(_) => c_red(),
                Outcome::Stopped => c_turquoise(),
            }))
            .rounded(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(rgb(tone))
                            .child(run.status()),
                    )
                    .child(div().text_xs().text_color(rgb(c_muted())).child(elapsed)),
            );
        if let Some(frac) = run.fraction() {
            strip = strip.child(
                div()
                    .h(px(4.))
                    .w_full()
                    .rounded(px(2.))
                    .bg(rgb(c_border()))
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(frac.clamp(0.0, 1.0)))
                            .rounded(px(2.))
                            .bg(rgb(tone)),
                    ),
            );
        }
        col = col.child(strip);
        if let Some(id) = &self.sudo_for {
            col = col.child(self.sudo_card(id, cx));
        }
        if !run.is_running() && !run.failed.is_empty() {
            let mut failed = div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(4.))
                .mx(px(24.))
                .p(px(12.))
                .bg(rgb(c_red_c_bg()))
                .rounded(px(10.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(c_red()))
                        .child("Failed steps"),
                );
            for line in &run.failed {
                failed = failed.child(
                    div()
                        .text_xs()
                        .text_color(rgb(c_text()))
                        .child(line.clone()),
                );
            }
            col = col.child(failed);
        }
        let mut lines = div().flex().flex_col().gap(px(2.)).p(px(12.));
        for line in &run.lines {
            let color = match line.kind {
                LineKind::Command => c_muted(),
                LineKind::Step => c_text(),
                LineKind::Output => 0xd4d4d8,
                LineKind::Warning => c_turquoise(),
                LineKind::Error => c_red(),
                LineKind::Summary => tone,
            };
            let mut el = div()
                .text_xs()
                .font_family(mono_font())
                .text_color(rgb(color))
                .child(line.text.clone());
            if line.kind == LineKind::Step {
                el = el.pt(px(6.)).font_weight(gpui::FontWeight::SEMIBOLD);
            }
            lines = lines.child(el);
        }
        col.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .mx(px(24.))
                .bg(rgb(c_panel()))
                .border_1()
                .border_color(rgb(c_border()))
                .rounded(px(10.))
                .child(
                    div()
                        .id("output")
                        .absolute()
                        .inset_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.output_scroll)
                        .child(lines),
                ),
        )
    }

    fn sudo_card(&self, id: &str, cx: &mut Cx<Self>) -> impl IntoElement {
        let focused = self.field == Field::Password;
        let secret = "•".repeat(self.password.chars().count());
        let shown = caret_text(&secret, "Password", focused);
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(8.))
            .mx(px(24.))
            .p(px(12.))
            .bg(rgb(c_turquoise_c_bg()))
            .border_1()
            .border_color(rgb(c_turquoise()))
            .rounded(px(10.))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(c_turquoise()))
                    .child(format!(
                        "{id} needs sudo. Enter your password to continue this run."
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child("It goes to this stackr process once. It is not stored or logged."),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(260.))
                            .px(px(12.))
                            .py(px(8.))
                            .border_1()
                            .border_color(rgb(if focused { c_text() } else { c_border() }))
                            .rounded(px(8.))
                            .bg(rgb(c_card()))
                            .text_sm()
                            .text_color(rgb(if focused || !self.password.is_empty() {
                                c_text()
                            } else {
                                c_muted()
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.field = Field::Password;
                                    window.focus(&this.focus);
                                    cx.notify();
                                }),
                            )
                            .child(shown),
                    )
                    .child(primary_btn("Continue", cx, |this, cx| {
                        this.submit_password();
                        cx.notify();
                    })),
            )
    }

    /// In place of the list: still loading, or `stackr list` failed. `None` when rows are good.
    fn list_state(&self, cx: &mut Cx<Self>) -> Option<gpui::AnyElement> {
        if let Some(err) = &self.list_error {
            return Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(16.))
                    .bg(rgb(c_red_c_bg()))
                    .border_1()
                    .border_color(rgb(c_red()))
                    .rounded(px(10.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(c_red()))
                            .child("Could not list apps"),
                    )
                    .child(div().text_xs().text_color(rgb(c_text())).child(err.clone()))
                    .child(div().text_xs().text_color(rgb(c_muted())).child(format!(
                        "The window runs `{}`. Set STACKR_BIN, or put stackr on PATH, then retry.",
                        stackr_bin()
                    )))
                    .child(div().flex().child(primary_btn("Retry", cx, |this, cx| {
                        this.refresh(cx);
                        this.load_dir();
                    })))
                    .into_any_element(),
            );
        }
        if !self.list_loaded {
            return Some(
                div()
                    .text_sm()
                    .text_color(rgb(c_muted()))
                    .child("Loading apps…")
                    .into_any_element(),
            );
        }
        None
    }

    fn dashboard(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let items = attention(&self.rows);
        let heading = if items.is_empty() {
            "Nothing waiting. Enabled apps are installed, and app files are valid.".to_string()
        } else {
            format!("{} need attention", items.len())
        };
        let mut col = div()
            .id("dash")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(24.))
            .gap(px(8.))
            .pb(px(16.));
        if let Some(state) = self.list_state(cx) {
            return col.child(state);
        }
        // Same order as webui Dashboard: Versions → metrics → attention.
        col = col
            .child(self.versions_panel(cx))
            .child(self.metrics(cx))
            .child({
                let missing = missing_count(&self.rows);
                let mut head = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(8.))
                    .child(div().text_sm().text_color(rgb(c_muted())).child(heading));
                if missing > 0 {
                    head = head.child(primary_btn("Install missing", cx, |this, cx| {
                        this.ask(vec!["install".into(), "--yes".into()]);
                        cx.notify();
                    }));
                }
                head
            });
        for row in items {
            let id = row.id.clone();
            let install_id = id.clone();
            let why = card_error(row).unwrap_or_else(|| {
                platform_note(row)
                    .unwrap_or("enabled, not installed")
                    .to_string()
            });
            let why_color = if !row.valid {
                c_red()
            } else if !row.platform_ok {
                c_turquoise()
            } else {
                c_muted()
            };
            let install = can_install(row);
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py(px(6.))
                    .hover(|s| s.bg(rgb(c_card_hover())))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.show_app(id.clone());
                            cx.notify();
                        }),
                    )
                    .child(div().text_sm().child(row.label.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(div().text_xs().text_color(rgb(why_color)).child(why))
                            .when(install, |el| {
                                el.child(
                                    div()
                                        .px(px(10.))
                                        .py(px(4.))
                                        .rounded(px(8.))
                                        .text_xs()
                                        .bg(rgb(c_text()))
                                        .text_color(rgb(c_bg()))
                                        .hover(|s| s.bg(rgb(0xe4e4e7)))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.ask(vec![
                                                    "install".into(),
                                                    install_id.clone(),
                                                    "--yes".into(),
                                                ]);
                                                cx.notify();
                                            }),
                                        )
                                        .child("Install"),
                                )
                            }),
                    ),
            );
        }
        col
    }

    fn apps(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut shown = view_rows(
            &self.rows,
            &self.query,
            self.filter,
            self.sort,
            self.category.as_deref(),
        );
        shown.retain(|r| self.stack_filter.matches(&self.stacks, &r.id));
        let n = shown.len();
        let mut list = div().flex().flex_col();
        if let Some(state) = self.list_state(cx) {
            list = list.child(div().px(px(24.)).py(px(8.)).child(state));
        } else if self.rows.is_empty() {
            list = list.child(
                div()
                    .px(px(24.))
                    .py(px(16.))
                    .text_color(rgb(c_muted()))
                    .child(
                        "No app files yet. Add a stack on the Stacks page, or run stackr app new.",
                    ),
            );
        } else if shown.is_empty() {
            let msg = match self.filter {
                StatusFilter::Updates => {
                    "No cached updates. Refresh versions looks up every enabled app."
                }
                StatusFilter::Pinned => "No pinned apps.",
                _ if self.stack_filter == StackFilter::User => {
                    "No apps outside a stack. Apps you add with stackr app new show up here."
                }
                _ => "No apps match.",
            };
            list = list.child(
                div()
                    .px(px(24.))
                    .py(px(16.))
                    .text_color(rgb(c_muted()))
                    .child(msg),
            );
        }
        for row in shown {
            list = list.child(self.app_row(row, cx));
        }
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.toolbar(n, cx))
            .child(
                div().relative().flex_1().min_h_0().child(
                    div()
                        .id("apps")
                        .absolute()
                        .inset_0()
                        .overflow_y_scroll()
                        .child(list),
                ),
            )
    }

    fn toolbar(&self, n: usize, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut filters = div().flex().flex_wrap().items_center().gap(px(8.));
        for f in StatusFilter::all() {
            let active = self.filter == f;
            filters = filters.child(chip(f.label(), active, cx, move |this, cx| {
                this.filter = f;
                cx.notify();
            }));
        }
        let pending = update_count(&self.rows);
        filters = filters
            .child(outline_btn("Refresh versions", cx, |this, cx| {
                this.ask(vec!["check".into(), "--refresh".into()]);
                cx.notify();
            }))
            .child(if pending > 0 {
                primary_btn("Update all", cx, |this, cx| {
                    this.ask(vec!["update".into(), "--refresh".into(), "--yes".into()]);
                    cx.notify();
                })
                .into_any_element()
            } else {
                outline_btn("Update all", cx, |this, cx| {
                    this.ask(vec!["update".into(), "--refresh".into(), "--yes".into()]);
                    cx.notify();
                })
                .into_any_element()
            })
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child(format!("{n} shown")),
            );
        let mut cats = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(div().text_xs().text_color(rgb(c_muted())).child("Category"));
        cats = cats.child(chip("All", self.category.is_none(), cx, |this, cx| {
            this.category = None;
            cx.notify();
        }));
        for cat in categories(&self.rows) {
            let active = self.category.as_deref() == Some(cat.as_str());
            let label = cat.clone();
            cats = cats.child(chip(cat, active, cx, move |this, cx| {
                this.category = Some(label.clone());
                cx.notify();
            }));
        }
        let mut sorts = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(div().text_xs().text_color(rgb(c_muted())).child("Sort"));
        for key in SortKey::all() {
            let active = self.sort == key;
            sorts = sorts.child(chip(key.label(), active, cx, move |this, cx| {
                this.sort = key;
                cx.notify();
            }));
        }
        if !self.stacks.is_empty() {
            sorts = sorts
                .child(div().w(px(16.)))
                .child(div().text_xs().text_color(rgb(c_muted())).child("Stack"))
                .child(chip(
                    "All",
                    self.stack_filter == StackFilter::All,
                    cx,
                    |this, cx| {
                        this.stack_filter = StackFilter::All;
                        cx.notify();
                    },
                ));
            for row in &self.stacks {
                let f = StackFilter::Stack(row.name.clone());
                let active = self.stack_filter == f;
                sorts = sorts.child(chip(row.name.clone(), active, cx, move |this, cx| {
                    this.stack_filter = f.clone();
                    cx.notify();
                }));
            }
            sorts = sorts.child(chip(
                "Yours",
                self.stack_filter == StackFilter::User,
                cx,
                |this, cx| {
                    this.stack_filter = StackFilter::User;
                    cx.notify();
                },
            ));
        }
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(8.))
            .px(px(24.))
            .pt(px(4.))
            .pb(px(8.))
            .child(filters)
            .child(cats)
            .child(sorts)
    }

    fn versions_panel(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        div()
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Versions"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "Refresh versions looks up every enabled app and does not install. Update all installs the ones that are behind, after the plan.",
            ))
            .child({
                let pending = update_count(&self.rows);
                let mut row = div().flex().flex_wrap().gap(px(8.)).child(outline_btn(
                    "Refresh versions",
                    cx,
                    |this, cx| {
                        this.ask(vec!["check".into(), "--refresh".into()]);
                        cx.notify();
                    },
                ));
                row = if pending > 0 {
                    row.child(
                        primary_btn("Update all", cx, |this, cx| {
                            this.ask(vec!["update".into(), "--refresh".into(), "--yes".into()]);
                            cx.notify();
                        })
                        .into_any_element(),
                    )
                } else {
                    row.child(
                        outline_btn("Update all", cx, |this, cx| {
                            this.ask(vec!["update".into(), "--refresh".into(), "--yes".into()]);
                            cx.notify();
                        })
                        .into_any_element(),
                    )
                };
                row.child(outline_btn("Reload", cx, |this, cx| {
                    this.refresh(cx);
                }))
            })
    }

    fn stackr_panel(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        div()
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("stackr"),
            )
            .child(
                div().text_xs().text_color(rgb(c_muted())).child(
                    "Check or update the stackr CLI. This window is stackr-gui; the CLI release does not replace it.",
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(outline_btn("Check stackr", cx, |this, cx| {
                        this.ask(vec!["check".into(), "stackr".into()]);
                        cx.notify();
                    }))
                    .child(primary_btn("Update stackr", cx, |this, cx| {
                        this.ask(vec!["update".into(), "stackr".into(), "--yes".into()]);
                        cx.notify();
                    })),
            )
    }

    fn app_row(&self, row: &AppRow, cx: &mut Cx<Self>) -> impl IntoElement {
        let open = self.expanded.as_deref() == Some(row.id.as_str());
        let id = row.id.clone();
        let enable_id = row.id.clone();
        let disable_id = row.id.clone();
        let adopt_id = row.id.clone();
        let purge_id = row.id.clone();
        let uninstall_id = row.id.clone();
        let check_id = row.id.clone();
        let update_id = row.id.clone();
        let reinstall_id = row.id.clone();
        let install_id = row.id.clone();
        let fresh = update_available(row);
        let show = card_actions(row, self.has_purge.get(&row.id).copied().unwrap_or(false));
        let mut card = div()
            .mx(px(24.))
            .mb(px(8.))
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(if fresh { c_turquoise() } else { c_border() }))
            .rounded(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(row.label.clone()),
                            )
                            .child(div().text_xs().text_color(rgb(c_muted())).child(
                                match &row.category {
                                    Some(c) => format!("{} · {c}", row.id),
                                    None => row.id.clone(),
                                },
                            ))
                            .when(!row.description.trim().is_empty(), |col| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(c_muted()))
                                        .child(one_line(&row.description, 140)),
                                )
                            })
                            .when(card_error(row).is_some(), |col| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(c_red()))
                                        .child(card_error(row).unwrap_or_default()),
                                )
                            })
                            .when(platform_note(row).is_some(), |col| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(c_turquoise()))
                                        .child(platform_note(row).unwrap_or_default()),
                                )
                            }),
                    )
                    .child(badge(row))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(if fresh { c_turquoise() } else { c_muted() }))
                                    .child(version_label(row)),
                            )
                            .when(pin_label(row).is_some(), |col| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(c_turquoise()))
                                        .child(pin_label(row).unwrap_or_default()),
                                )
                            }),
                    ),
            )
            .child({
                let mut actions = div().flex().flex_wrap().gap(px(8.)).child(outline_btn(
                    if open { "Hide Config" } else { "Config" },
                    cx,
                    move |this, cx| {
                        if this.expanded.as_deref() == Some(id.as_str()) {
                            this.expanded = None;
                            this.pin_draft.clear();
                            this.user_cfg = UserConfigDraft::default();
                            if matches!(this.field, Field::Pin | Field::UserConfig) {
                                this.field = Field::Search;
                            }
                        } else {
                            this.expanded = Some(id.clone());
                            this.pin_draft.clear();
                            this.user_cfg = UserConfigDraft::default();
                            this.user_focus = UserFocus::Cwd;
                            this.load_info(&id);
                        }
                        cx.notify();
                    },
                ));
                if show.contains(&CardAction::Enable) {
                    actions = actions.child(outline_btn("Enable", cx, move |this, cx| {
                        this.ask(vec!["enable".into(), enable_id.clone(), "--yes".into()]);
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Disable) {
                    actions = actions.child(outline_btn("Disable", cx, move |this, cx| {
                        this.ask(vec!["disable".into(), disable_id.clone(), "--yes".into()]);
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Adopt) {
                    actions = actions.child(outline_btn("Adopt", cx, move |this, cx| {
                        this.ask(vec!["adopt".into(), adopt_id.clone(), "--yes".into()]);
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Uninstall) {
                    actions = actions.child(outline_btn("Uninstall", cx, move |this, cx| {
                        this.ask(vec![
                            "uninstall".into(),
                            uninstall_id.clone(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Purge) {
                    actions = actions.child(outline_btn("Purge", cx, move |this, cx| {
                        this.ask(vec![
                            "disable".into(),
                            purge_id.clone(),
                            "--purge".into(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Check) {
                    actions = actions.child(outline_btn("Check", cx, move |this, cx| {
                        this.ask(vec!["check".into(), check_id.clone(), "--refresh".into()]);
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Update) {
                    actions = if fresh {
                        actions.child(
                            primary_btn("Update", cx, move |this, cx| {
                                this.ask(vec![
                                    "update".into(),
                                    update_id.clone(),
                                    "--refresh".into(),
                                    "--yes".into(),
                                ]);
                                cx.notify();
                            })
                            .into_any_element(),
                        )
                    } else {
                        actions.child(
                            outline_btn("Update", cx, move |this, cx| {
                                this.ask(vec![
                                    "update".into(),
                                    update_id.clone(),
                                    "--refresh".into(),
                                    "--yes".into(),
                                ]);
                                cx.notify();
                            })
                            .into_any_element(),
                        )
                    };
                }
                if show.contains(&CardAction::Reinstall) {
                    actions = actions.child(outline_btn("Reinstall", cx, move |this, cx| {
                        this.ask(vec![
                            "install".into(),
                            reinstall_id.clone(),
                            "--force".into(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    }));
                }
                if let Some((label, pin_args)) = pin_button(row) {
                    actions = actions.child(outline_btn(label, cx, move |this, cx| {
                        this.ask(pin_args.clone());
                        cx.notify();
                    }));
                }
                if show.contains(&CardAction::Install) {
                    actions = actions.child(primary_btn("Install", cx, move |this, cx| {
                        this.ask(vec!["install".into(), install_id.clone(), "--yes".into()]);
                        cx.notify();
                    }));
                }
                actions
            });
        if open {
            card = card.child(self.detail(row, cx));
        }
        card
    }

    fn detail(&self, row: &AppRow, cx: &mut Cx<Self>) -> impl IntoElement {
        let open_id = row.id.clone();
        let mut lines = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(60.))
            .py(px(12.))
            .bg(rgb(c_panel()));
        for (k, v) in detail_lines(row) {
            lines = lines.child(kv_line(k, v));
        }
        lines = lines.child(
            div()
                .pt(px(8.))
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(c_muted()))
                .child("Config"),
        );
        match self.infos.get(&row.id) {
            Some(Ok(info)) => {
                for (k, v) in info_lines(info) {
                    lines = lines.child(kv_line(k, v));
                }
            }
            Some(Err(e)) => {
                lines = lines.child(div().text_xs().text_color(rgb(c_red())).child(e.clone()));
            }
            None => {
                lines = lines.child(
                    div()
                        .text_xs()
                        .text_color(rgb(c_muted()))
                        .child("Loading config…"),
                );
            }
        }
        let focused = self.field == Field::Pin;
        let pin_text = caret_text(&self.pin_draft, "1.8.2", focused);
        lines
            .child(
                div()
                    .pt(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(160.))
                            .px(px(12.))
                            .py(px(8.))
                            .border_1()
                            .border_color(rgb(if focused { c_text() } else { c_border() }))
                            .rounded(px(8.))
                            .bg(rgb(c_card()))
                            .text_sm()
                            .text_color(rgb(if focused || !self.pin_draft.is_empty() {
                                c_text()
                            } else {
                                c_muted()
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.field = Field::Pin;
                                    window.focus(&this.focus);
                                    cx.notify();
                                }),
                            )
                            .child(pin_text),
                    )
                    .child(outline_btn("Pin version", cx, |this, cx| {
                        this.submit_pin();
                        cx.notify();
                    })),
            )
            .child(self.user_config_panel(cx))
            .child({
                let validate_id = open_id.clone();
                let enable_install_id = open_id.clone();
                let adopt_unmanaged_id = open_id.clone();
                let diff_id = open_id.clone();
                let reset_id = open_id.clone();
                let recipe_id = open_id.clone();
                let user_id = open_id;
                let show_enable_install = !row.enabled && row.valid && row.platform_ok;
                let show_adopt_unmanaged =
                    row.installed && !row.installed_by_stackr && row.valid && row.platform_ok;
                let mut extras =
                    div()
                        .pt(px(8.))
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(outline_btn("Validate", cx, move |this, cx| {
                            this.ask(vec!["app".into(), "validate".into(), validate_id.clone()]);
                            cx.notify();
                        }));
                if show_enable_install {
                    extras = extras.child(outline_btn("Enable + install", cx, move |this, cx| {
                        this.ask(vec![
                            "enable".into(),
                            enable_install_id.clone(),
                            "--install".into(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    }));
                }
                if show_adopt_unmanaged {
                    extras = extras.child(outline_btn("Adopt unmanaged", cx, move |this, cx| {
                        this.ask(vec![
                            "adopt".into(),
                            adopt_unmanaged_id.clone(),
                            "--allow-unmanaged".into(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    }));
                }
                extras
                    .child(outline_btn("Diff core", cx, move |this, cx| {
                        this.ask(vec!["app".into(), "diff".into(), diff_id.clone()]);
                        cx.notify();
                    }))
                    .child(outline_btn("Reset from core", cx, move |this, cx| {
                        this.ask(vec![
                            "app".into(),
                            "reset".into(),
                            reset_id.clone(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    }))
                    .child(outline_btn("Open recipe", cx, move |this, cx| {
                        this.open_config(&recipe_id);
                        cx.notify();
                    }))
                    .child(outline_btn("Open in Editor", cx, move |this, cx| {
                        this.open_user_config(&user_id);
                        cx.notify();
                    }))
            })
    }

    fn user_cfg_cell(
        &self,
        focus: UserFocus,
        placeholder: &str,
        width: f32,
        cx: &mut Cx<Self>,
    ) -> impl IntoElement {
        let active = self.field == Field::UserConfig && self.user_focus == focus;
        let value = user_focus_value(&self.user_cfg, focus);
        let shown = caret_text(value, placeholder, active);
        div()
            .w(px(width))
            .px(px(10.))
            .py(px(6.))
            .border_1()
            .border_color(rgb(if active { c_text() } else { c_border() }))
            .rounded(px(8.))
            .bg(rgb(c_card()))
            .text_sm()
            .text_color(rgb(if active || !value.is_empty() {
                c_text()
            } else {
                c_muted()
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.field = Field::UserConfig;
                    this.user_focus = focus;
                    window.focus(&this.focus);
                    cx.notify();
                }),
            )
            .child(shown)
    }

    fn user_config_panel(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut panel = div()
            .mt(px(10.))
            .p(px(12.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("User Config"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child("Overrides only. Recipe stays source of truth. Enter saves."),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child("Working Directory"),
            )
            .child(self.user_cfg_cell(UserFocus::Cwd, "~/… optional", 320., cx));

        panel = panel.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(c_muted()))
                        .child("Environment variables"),
                )
                .child(chip("Add Variable", false, cx, |this, cx| {
                    this.user_cfg.env_rows.push((String::new(), String::new()));
                    this.user_focus = UserFocus::EnvKey(this.user_cfg.env_rows.len() - 1);
                    this.field = Field::UserConfig;
                    cx.notify();
                })),
        );
        for i in 0..self.user_cfg.env_rows.len() {
            let idx = i;
            panel = panel.child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .child(self.user_cfg_cell(UserFocus::EnvKey(i), "KEY…", 120., cx))
                    .child(self.user_cfg_cell(UserFocus::EnvVal(i), "value…", 180., cx))
                    .child(outline_btn("Remove", cx, move |this, cx| {
                        if this.user_cfg.env_rows.len() <= 1 {
                            this.user_cfg.env_rows[0] = (String::new(), String::new());
                        } else {
                            this.user_cfg.env_rows.remove(idx);
                        }
                        this.user_focus = UserFocus::Cwd;
                        cx.notify();
                    })),
            );
        }

        panel = panel.child(div().text_xs().text_color(rgb(c_muted())).child(
            if self.user_cfg.services.is_empty() {
                "This app has no recipe services to override."
            } else {
                "Service overrides — blank keeps the recipe default."
            },
        ));
        for (i, svc) in self.user_cfg.services.iter().enumerate() {
            let port_ph = svc
                .recipe_port
                .map(|p| format!("{p}…"))
                .unwrap_or_else(|| "port…".into());
            let url_ph = svc
                .recipe_url
                .as_ref()
                .map(|u| format!("{u}…"))
                .unwrap_or_else(|| "https://…".into());
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(8.))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(8.))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(svc.label.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(c_muted()))
                                    .child(svc.id.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(self.user_cfg_cell(UserFocus::SvcPort(i), &port_ph, 90., cx))
                            .child(self.user_cfg_cell(UserFocus::SvcUrl(i), &url_ph, 220., cx))
                            .child(self.user_cfg_cell(
                                UserFocus::SvcCwd(i),
                                "~/… optional",
                                160.,
                                cx,
                            )),
                    ),
            );
        }

        panel.child(div().flex().gap(px(8.)).child(primary_btn(
            "Save User Config",
            cx,
            |this, cx| {
                this.save_user_cfg();
                cx.notify();
            },
        )))
    }

    fn doctor_page(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let heading = if self.doctor_loading {
            "Checking the stack…".to_string()
        } else {
            format!("Diagnosis · {} issues", self.issues.len())
        };
        let mut col = div()
            .id("doctor")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(24.))
            .gap(px(8.))
            .pb(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().text_color(rgb(c_muted())).child(heading))
                    .child(outline_btn("Check", cx, |this, cx| {
                        this.load_doctor();
                        cx.notify();
                    })),
            );
        if let Some(err) = &self.doctor_error {
            col = col.child(div().text_sm().text_color(rgb(c_red())).child(err.clone()));
        }
        if self.issues.is_empty() && !self.doctor_loading && self.doctor_error.is_none() {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(c_muted()))
                    .child("No issues found."),
            );
        }
        for issue in &self.issues {
            col = col.child(self.issue_card(issue, cx));
        }
        col
    }

    fn issue_card(&self, issue: &DoctorIssue, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut card = div()
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(if issue.fixes.is_empty() {
                c_border()
            } else {
                c_turquoise()
            }))
            .rounded(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_turquoise()))
                    .child(issue.kind.clone()),
            )
            .child(div().text_sm().child(issue.message.clone()));
        if let Some(app) = issue.app.clone() {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(c_muted()))
                            .child(app.clone()),
                    )
                    .child(outline_btn("Show app", cx, move |this, cx| {
                        this.show_app(app.clone());
                        cx.notify();
                    })),
            );
        }
        if !issue.detail.is_empty() {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child(issue.detail.clone()),
            );
        }
        let mut actions = div().flex().flex_wrap().gap(px(8.));
        for (j, fix) in issue.fixes.iter().enumerate() {
            let args = fix.args.clone();
            let label = fix.label.clone();
            let shown = command_line(&args);
            let button = if j == 0 {
                primary_btn(label, cx, move |this, cx| {
                    this.ask(args.clone());
                    cx.notify();
                })
                .into_any_element()
            } else {
                outline_btn(label, cx, move |this, cx| {
                    this.ask(args.clone());
                    cx.notify();
                })
                .into_any_element()
            };
            actions = actions.child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(4.))
                    .child(button)
                    .child(div().text_xs().text_color(rgb(c_muted())).child(shown)),
            );
        }
        if !issue.fixes.is_empty() {
            card = card.child(actions);
        }
        card
    }

    /// A one-line text field. Click focuses it. Typing goes to `self.field`.
    fn text_field(
        &self,
        field: Field,
        value: &str,
        placeholder: &str,
        width: f32,
        cx: &mut Cx<Self>,
    ) -> impl IntoElement {
        let focused = self.field == field;
        div()
            .w(px(width))
            .px(px(12.))
            .py(px(8.))
            .border_1()
            .border_color(rgb(if focused { c_text() } else { c_border() }))
            .rounded(px(8.))
            .bg(rgb(c_card()))
            .text_sm()
            .text_color(rgb(if focused || !value.is_empty() {
                c_text()
            } else {
                c_muted()
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.field = field;
                    window.focus(&this.focus);
                    cx.notify();
                }),
            )
            .child(caret_text(value, placeholder, focused))
    }

    fn setup_page(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut col = div()
            .id("setup")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(24.))
            .gap(px(12.))
            .pb(px(16.));
        if let Some(state) = self.list_state(cx) {
            return col.child(state);
        }
        let d = setup::diff(&self.rows, &self.setup_sel);
        col = col.child(self.setup_summary(&d, cx));
        for (cat, rows) in setup::groups(&self.rows) {
            let all: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
            let none = all.clone();
            let picked = rows
                .iter()
                .filter(|r| self.setup_sel.contains(&r.id))
                .count();
            let mut group = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .p(px(12.))
                .bg(rgb(c_card()))
                .border_1()
                .border_color(rgb(c_border()))
                .rounded(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .pb(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(format!("{cat} · {picked} of {}", rows.len())),
                        )
                        .child(chip("All", false, cx, move |this, cx| {
                            for id in &all {
                                if !this.setup_sel.contains(id) {
                                    this.toggle_setup(id);
                                }
                            }
                            cx.notify();
                        }))
                        .child(chip("None", false, cx, move |this, cx| {
                            for id in &none {
                                if this.setup_sel.contains(id) {
                                    this.toggle_setup(id);
                                }
                            }
                            cx.notify();
                        })),
                );
            for row in rows {
                group = group.child(self.setup_row(row, cx));
            }
            col = col.child(group);
        }
        col
    }

    fn setup_summary(&self, d: &setup::SetupDiff, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(if d.is_empty() {
                c_border()
            } else {
                c_turquoise()
            }))
            .rounded(px(10.));
        if d.is_empty() {
            return card.child(div().text_sm().text_color(rgb(c_muted())).child(format!(
                "{} selected, same as now. Check or uncheck apps below. Review plan also installs enabled apps that are missing.",
                self.setup_sel.len()
            )));
        }
        if !d.enable.is_empty() {
            card = card.child(kv_line("enable".into(), d.enable.join(", ")));
        }
        if !d.disable.is_empty() {
            card = card.child(kv_line("disable".into(), d.disable.join(", ")));
        }
        if !d.uninstall.is_empty() {
            card = card.child(kv_line("uninstall".into(), d.uninstall.join(", ")));
            let mut purges = div().flex().flex_wrap().items_center().gap(px(8.)).child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child("Also purge data for"),
            );
            for id in &d.uninstall {
                let label = match self.has_purge.get(id) {
                    Some(false) => {
                        purges = purges.child(
                            div()
                                .text_xs()
                                .text_color(rgb(c_muted()))
                                .child(format!("{id} (no purge command)")),
                        );
                        continue;
                    }
                    Some(true) => id.clone(),
                    None => format!("{id}…"),
                };
                let on = self.setup_purge.contains(id);
                let key = id.clone();
                purges = purges.child(chip(label, on, cx, move |this, cx| {
                    if !this.setup_purge.remove(&key) {
                        this.setup_purge.insert(key.clone());
                    }
                    cx.notify();
                }));
            }
            card = card.child(purges);
        }
        card.child(
            div()
                .text_xs()
                .text_color(rgb(c_muted()))
                .child("Dependencies are added by the plan. Nothing is pre-selected for purge."),
        )
    }

    fn setup_row(&self, row: &AppRow, cx: &mut Cx<Self>) -> impl IntoElement {
        let on = self.setup_sel.contains(&row.id);
        let id = row.id.clone();
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(6.))
            .hover(|s| s.bg(rgb(c_card_hover())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.toggle_setup(&id);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .size(px(16.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if on { c_text() } else { c_muted() }))
                    .bg(rgb(if on { c_text() } else { c_card() }))
                    .text_xs()
                    .text_color(rgb(c_bg()))
                    .child(if on { "✓" } else { "" }),
            )
            .child(
                div()
                    .w(px(180.))
                    .flex_shrink_0()
                    .text_sm()
                    .child(row.label.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child(one_line(&row.description, 90)),
            )
            .child(badge(row))
    }

    fn services_page(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut col = div()
            .id("services")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(24.))
            .gap(px(12.))
            .pb(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(c_muted()))
                            .child("App services from recipes, plus standalone services you add here. MCP lives on Settings. Stop manager ≠ stop processes."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(primary_btn("Add Service", cx, |this, cx| {
                                this.begin_add_service();
                                cx.notify();
                            }))
                            .child(outline_btn("Refresh", cx, |this, cx| {
                                this.load_services();
                                cx.notify();
                            })),
                    ),
            );
        if self.host_svc_is_new {
            col = col.child(self.host_svc_panel(cx));
        }
        if let Some(err) = &self.services_error {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(16.))
                    .bg(rgb(c_red_c_bg()))
                    .border_1()
                    .border_color(rgb(c_red()))
                    .rounded(px(10.))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(c_red()))
                            .child("Could not list services"),
                    )
                    .child(div().text_xs().child(err.clone()))
                    .child(div().flex().child(primary_btn("Retry", cx, |this, cx| {
                        this.load_services();
                        cx.notify();
                    }))),
            );
        } else {
            let visible: Vec<_> = self.services.iter().filter(|r| !r.is_core()).collect();
            if visible.is_empty() {
                col = col.child(
                    div()
                        .text_sm()
                        .text_color(rgb(c_muted()))
                        .child(if self.services_loading {
                            "Loading services…"
                        } else if self.host_svc_is_new {
                            "Fill the form above and Save to create a standalone service."
                        } else {
                            "No app or standalone services yet. Add Service for a process stackr does not install as an app."
                        }),
                );
            }
            for row in visible {
                col = col.child(self.service_card(row, cx));
            }
        }
        col
    }

    fn host_svc_cell(
        &self,
        focus: HostSvcFocus,
        placeholder: &str,
        width: f32,
        cx: &mut Cx<Self>,
    ) -> impl IntoElement {
        let locked = matches!(focus, HostSvcFocus::Id) && !self.host_svc_is_new;
        let active = !locked && self.field == Field::HostSvc && self.host_svc_focus == focus;
        let value = host_svc_focus_value(&self.host_svc, &self.host_svc_id, focus);
        let shown = caret_text(value, placeholder, active);
        div()
            .w(px(width))
            .px(px(10.))
            .py(px(6.))
            .border_1()
            .border_color(rgb(if active { c_text() } else { c_border() }))
            .rounded(px(8.))
            .bg(rgb(c_card()))
            .text_sm()
            .text_color(rgb(if active || !value.is_empty() {
                c_text()
            } else {
                c_muted()
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if matches!(focus, HostSvcFocus::Id) && !this.host_svc_is_new {
                        return;
                    }
                    this.field = Field::HostSvc;
                    this.host_svc_focus = focus;
                    window.focus(&this.focus);
                    cx.notify();
                }),
            )
            .child(shown)
    }

    fn host_svc_panel(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let is_new = self.host_svc_is_new;
        let id = self.host_svc_id.clone();
        let path_hint = if is_new {
            "Not saved yet — fill the form, then Save. Cancel discards.".to_string()
        } else {
            format!("services/{id}/service.yml — Enter saves.")
        };
        let panel = div()
            .when(is_new, |d| {
                d.p(px(16.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
            })
            .when(!is_new, |d| {
                d.mt(px(10.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(c_border()))
            })
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(if is_new {
                        "Add Service"
                    } else {
                        "Standalone Service"
                    }),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(path_hint))
            .child(div().text_xs().text_color(rgb(c_muted())).child("Id"))
            .child(self.host_svc_cell(
                HostSvcFocus::Id,
                if is_new { "my-service…" } else { "id…" },
                220.,
                cx,
            ))
            .child(div().text_xs().text_color(rgb(c_muted())).child("Name"))
            .child(self.host_svc_cell(HostSvcFocus::Name, "optional label…", 220., cx))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child("Start Command"),
            )
            .child(self.host_svc_cell(HostSvcFocus::Start, "e.g. npm start…", 360., cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(c_muted()))
                                    .child("Working Directory"),
                            )
                            .child(self.host_svc_cell(HostSvcFocus::Cwd, "~/… optional", 220., cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(rgb(c_muted())).child("Port"))
                            .child(self.host_svc_cell(HostSvcFocus::Port, "8080…", 100., cx)),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child("Hooks (optional)"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(self.host_svc_cell(HostSvcFocus::PreStart, "pre_start…", 160., cx))
                    .child(self.host_svc_cell(HostSvcFocus::PostStart, "post_start…", 160., cx))
                    .child(self.host_svc_cell(HostSvcFocus::PreStop, "pre_stop…", 160., cx))
                    .child(self.host_svc_cell(HostSvcFocus::PostStop, "post_stop…", 160., cx)),
            );
        let mut actions =
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(primary_btn("Save", cx, |this, cx| {
                    this.save_host_svc();
                    cx.notify();
                }));
        actions = actions.child(outline_btn("Cancel", cx, |this, cx| {
            this.close_host_svc_editor();
            cx.notify();
        }));
        if !is_new {
            let open_id = id.clone();
            actions = actions.child(outline_btn("Open in Editor", cx, move |this, cx| {
                this.open_service_yml(&open_id);
                cx.notify();
            }));
            let del_label = if self.host_svc_delete_confirm {
                "Confirm Delete"
            } else {
                "Delete"
            };
            actions = actions.child(danger_btn(del_label, cx, |this, cx| {
                this.delete_host_svc();
                cx.notify();
            }));
        }
        panel.child(actions)
    }

    fn service_card(&self, row: &ServiceRow, cx: &mut Cx<Self>) -> impl IntoElement {
        let id = row.id.clone();
        let running = row.running();
        let is_app = row.is_app();
        let is_core = row.is_core();
        let open = self.svc_expanded.as_deref() == Some(id.as_str());
        let mut actions = div().flex().gap(px(8.));
        if running {
            let stop_id = id.clone();
            actions = actions.child(danger_btn("Stop", cx, move |this, cx| {
                this.ask(vec!["services".into(), "stop".into(), stop_id.clone()]);
                cx.notify();
            }));
        } else {
            let start_id = id.clone();
            actions = actions.child(primary_btn("Start", cx, move |this, cx| {
                this.ask(vec!["services".into(), "start".into(), start_id.clone()]);
                cx.notify();
            }));
        }
        if is_core {
            // MCP is Settings-only; should not appear in the list.
        } else if is_app {
            if let Some(app) = row.app_id().map(str::to_string) {
                actions = actions.child(outline_btn("User Config", cx, move |this, cx| {
                    this.user_cfg = UserConfigDraft::default();
                    this.user_focus = UserFocus::Cwd;
                    this.show_app(app.clone());
                    cx.notify();
                }));
            }
        } else {
            let yml_id = id.clone();
            actions = actions.child(outline_btn(
                if open { "Hide Config" } else { "Config" },
                cx,
                move |this, cx| {
                    if this.svc_expanded.as_deref() == Some(yml_id.as_str()) {
                        this.close_host_svc_editor();
                    } else {
                        this.open_host_svc_editor(&yml_id);
                    }
                    cx.notify();
                },
            ));
        }
        let path_hint = if is_core {
            "core · mcp-server.yml + run/mcp-server.yml".into()
        } else if is_app {
            if let Some(app) = row.app_id() {
                format!("app · config/apps/{app}.yml")
            } else {
                "app".into()
            }
        } else {
            format!("standalone · services/{}/service.yml", row.id)
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(c_text()))
                                    .child(row.id.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if running { c_accent() } else { c_muted() }))
                                    .child(format!("{} · {}", row.kind, row.status)),
                            )
                            .child(div().text_xs().text_color(rgb(c_muted())).child(path_hint)),
                    )
                    .child(actions),
            );
        if open && !is_app && !is_core {
            card = card.child(self.host_svc_panel(cx));
        }
        card
    }

    fn stacks_page(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut col = div()
            .id("stacks")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(24.))
            .gap(px(12.))
            .pb(px(16.))
            .child(self.add_stack_card(cx));
        if let Some(err) = &self.stacks_error {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(16.))
                    .bg(rgb(c_red_c_bg()))
                    .border_1()
                    .border_color(rgb(c_red()))
                    .rounded(px(10.))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(c_red()))
                            .child("Could not list stacks"),
                    )
                    .child(div().text_xs().child(err.clone()))
                    .child(div().flex().child(primary_btn("Retry", cx, |this, cx| {
                        this.load_stacks();
                        cx.notify();
                    }))),
            );
        } else if self.stacks.is_empty() {
            col = col.child(div().text_sm().text_color(rgb(c_muted())).child(
                if self.stacks_loading {
                    "Loading stacks…"
                } else {
                    "No stacks."
                },
            ));
        }
        if !self.stacks.is_empty() && !self.stacks.iter().any(|s| !s.is_core()) {
            col = col.child(div().text_sm().text_color(rgb(c_muted())).child(
                "Only the built-in core stack. Add a directory or git repo above to bring in more apps.",
            ));
        }
        for row in &self.stacks {
            col = col.child(self.stack_card(row, cx));
        }
        col
    }

    fn add_stack_card(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let form = &self.add_form;
        let mut enable = div().flex().flex_wrap().items_center().gap(px(8.)).child(
            div()
                .w(px(90.))
                .text_xs()
                .text_color(rgb(c_muted()))
                .child("Enable"),
        );
        for choice in EnableChoice::all() {
            enable = enable.child(chip(
                choice.label(),
                form.enable == choice,
                cx,
                move |this, cx| {
                    this.add_form.enable = choice;
                    if choice == EnableChoice::None {
                        this.add_form.install = false;
                    }
                    cx.notify();
                },
            ));
        }
        enable = enable.child(chip(
            if form.install {
                "Install them: yes"
            } else {
                "Install them: no"
            },
            form.install,
            cx,
            |this, cx| {
                if this.add_form.enable != EnableChoice::None {
                    this.add_form.install = !this.add_form.install;
                }
                cx.notify();
            },
        ));
        let mut conflict = div().flex().flex_wrap().items_center().gap(px(8.)).child(
            div()
                .w(px(90.))
                .text_xs()
                .text_color(rgb(c_muted()))
                .child("On conflict"),
        );
        for c in Conflict::all() {
            conflict = conflict.child(chip(c.label(), form.conflict == c, cx, move |this, cx| {
                this.add_form.conflict = c;
                cx.notify();
            }));
        }
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(10.))
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Add a stack"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "A local directory or a git URL (https, ssh, file://, or ending in .git). Its apps are copied into apps/ disabled unless you enable them here.",
            ))
            .child(self.text_field(
                Field::StackSource,
                &form.source,
                "~/stacks/dev or https://github.com/org/repo.git",
                520.,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(self.text_field(Field::StackRef, &form.git_ref, "ref (optional)", 160., cx))
                    .child(self.text_field(
                        Field::StackSubdir,
                        &form.subdir,
                        "subdir (optional)",
                        180.,
                        cx,
                    ))
                    .child(self.text_field(Field::StackName, &form.name, "name (optional)", 160., cx)),
            )
            .child(enable)
            .child(conflict);
        if let Some(why) = self.add_error {
            card = card.child(div().text_xs().text_color(rgb(c_red())).child(why));
        }
        card.child(
            div()
                .flex()
                .child(primary_btn("Preview add", cx, |this, cx| {
                    this.submit_add();
                    cx.notify();
                })),
        )
    }

    fn stack_card(&self, row: &StackRow, cx: &mut Cx<Self>) -> impl IntoElement {
        let name = row.name.clone();
        let kind = if row.is_core() {
            "built in".to_string()
        } else {
            row.kind.clone()
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(16.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(row.name.clone()),
                    )
                    .child(div().text_xs().text_color(rgb(c_muted())).child(kind))
                    .child(div().text_sm().text_color(rgb(c_muted())).child(format!(
                        "{} app{}",
                        row.apps.len(),
                        if row.apps.len() == 1 { "" } else { "s" }
                    ))),
            );
        for (k, v) in stack_lines(row) {
            card = card.child(kv_line(k, v));
        }
        if !row.apps.is_empty() {
            let mut apps = div().flex().flex_wrap().gap(px(6.));
            for id in row.apps.iter().take(40) {
                let open = id.clone();
                apps = apps.child(chip(id.clone(), false, cx, move |this, cx| {
                    this.show_app(open.clone());
                    cx.notify();
                }));
            }
            if row.apps.len() > 40 {
                apps = apps.child(
                    div()
                        .text_xs()
                        .text_color(rgb(c_muted()))
                        .child(format!("… {} more", row.apps.len() - 40)),
                );
            }
            card = card.child(apps);
        }
        let sync_name = name.clone();
        let replace_name = name.clone();
        let mut actions = div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(primary_btn("Sync", cx, move |this, cx| {
                this.ask(vec![
                    "stack".into(),
                    "sync".into(),
                    sync_name.clone(),
                    "--yes".into(),
                ]);
                cx.notify();
            }))
            .child(outline_btn("Sync, replace changed", cx, move |this, cx| {
                this.ask(vec![
                    "stack".into(),
                    "sync".into(),
                    replace_name.clone(),
                    "--replace-all".into(),
                    "--yes".into(),
                ]);
                cx.notify();
            }));
        if !row.is_core() {
            let remove_name = name.clone();
            let purge_name = name;
            actions = actions
                .child(outline_btn("Remove", cx, move |this, cx| {
                    this.ask(vec![
                        "stack".into(),
                        "remove".into(),
                        remove_name.clone(),
                        "--yes".into(),
                    ]);
                    cx.notify();
                }))
                .child(outline_btn(
                    "Remove and delete its app files",
                    cx,
                    move |this, cx| {
                        this.ask(vec![
                            "stack".into(),
                            "remove".into(),
                            purge_name.clone(),
                            "--purge-files".into(),
                            "--yes".into(),
                        ]);
                        cx.notify();
                    },
                ));
        }
        card.child(actions).child(
            div()
                .text_xs()
                .text_color(rgb(c_muted()))
                .child(if row.is_core() {
                    "Sync keeps app files you changed. Replace changed takes the embedded version, keeps enabled and pin, and writes a backup."
                } else {
                    "Sync keeps app files you changed. Remove stops tracking and leaves the files; delete also removes app dirs that are not enabled or installed."
                }),
        )
    }

    fn settings_page(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let focused = self.field == Field::Editor;
        let text = caret_text(&self.settings.editor, "cursor, code, xdg-open", focused);
        let root = self.stack_root();
        let yml = &self.stackr_yml;
        let mcp = &self.mcp_draft;
        let (mcp_running, mcp_line) = self.mcp_run_status();
        // Inventory under $STACKR_DIR — Open/Create for folders + reserved files.
        let path_rows: &[(&str, &str, bool)] = &[
            ("stackr.yml", "edit in form above (or Open in Editor)", true),
            (
                "webui.yml",
                "reserved — not consumed yet (Open/Create stub only)",
                true,
            ),
            (
                "mcp-server.yml",
                "edit in form above (or Open in Editor)",
                true,
            ),
            (
                "env.sh",
                "rewritten by installs — Open only if you know why",
                true,
            ),
            ("apps/", "recipe markdown (created on first use)", false),
            (
                "config/apps/",
                "per-app overrides — edit on Apps (User config form)",
                false,
            ),
            (
                "services/",
                "standalone service.yml — Add Service on Services",
                false,
            ),
            ("run/", "runtime pids / status (do not hand-edit)", false),
        ];
        let mut paths = div().flex().flex_col().gap(px(6.));
        for (rel, blurb, file) in path_rows {
            let disk_rel = rel.trim_end_matches('/');
            let exists = root
                .as_ref()
                .map(|r| r.join(disk_rel).exists())
                .unwrap_or(false);
            let open_rel = disk_rel.to_string();
            let is_file = *file;
            let btn = if exists {
                "Open"
            } else if is_file {
                "Create"
            } else {
                "Create folder"
            };
            paths = paths.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_sm().child((*rel).to_string()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(c_muted()))
                                    .child((*blurb).to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if exists { c_accent() } else { c_muted() }))
                                    .child(if exists { "present" } else { "missing" }),
                            )
                            .child(outline_btn(btn, cx, move |this, cx| {
                                this.open_stack_path(&open_rel, true, !is_file);
                                cx.notify();
                            })),
                    ),
            );
        }
        div()
            .id("settings")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(24.))
            .pt(px(8.))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Stack directory"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                if self.stack_dir.is_empty() {
                    "Resolving directory…".to_string()
                } else {
                    self.stack_dir.clone()
                },
            ))
            .child(self.stackr_panel(cx))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Entry points"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "CLI launches: stackr webui · stackr gui · stackr mcp. MCP HTTP Start/Stop is on this page.",
            ))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Global settings (stackr.yml)"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "The CLI edits stackr.yml only surgically (skills:, packages:, providers). Save here (or Open in Editor) is your intentional full-file edit; it keeps packages: and skills:. Same file as webui Settings.",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(self.text_field(Field::StackrShell, &yml.shell, "shell", 120., cx))
                            .child(self.text_field(Field::StackrJobs, &yml.jobs, "jobs", 80., cx))
                            .child(self.text_field(
                                Field::StackrCheckTtl,
                                &yml.check_ttl,
                                "check_ttl",
                                100.,
                                cx,
                            ))
                            .child(self.text_field(
                                Field::StackrPathRefresh,
                                &yml.path_refresh_timeout,
                                "path_refresh_timeout",
                                140.,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(self.text_field(
                                Field::StackrStepTimeout,
                                &yml.step_timeout,
                                "step_timeout",
                                120.,
                                cx,
                            ))
                            .child(self.text_field(
                                Field::StackrGithubToken,
                                &yml.github_token_env,
                                "github_token_env",
                                160.,
                                cx,
                            ))
                            .child(self.text_field(
                                Field::StackrRequireChecksum,
                                &yml.require_checksum,
                                "require_checksum (true/false/blank)",
                                220.,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(self.text_field(
                                Field::ProvidersEnabled,
                                &yml.providers_enabled,
                                "providers.enabled (csv)",
                                200.,
                                cx,
                            ))
                            .child(self.text_field(
                                Field::ProvidersPrefer,
                                &yml.providers_prefer,
                                "providers.prefer (csv)",
                                200.,
                                cx,
                            ))
                            .child(self.text_field(
                                Field::ProvidersAllowSudo,
                                &yml.providers_allow_sudo,
                                "providers.allow_sudo (csv)",
                                220.,
                                cx,
                            ))
                            .child(self.text_field(
                                Field::ProvidersMinTrust,
                                &yml.providers_min_trust,
                                "providers.min_trust",
                                160.,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(primary_btn("Save stackr.yml", cx, |this, cx| {
                                this.save_stackr_yml();
                                cx.notify();
                            }))
                            .child(outline_btn("Open in Editor", cx, |this, cx| {
                                this.open_stack_path("stackr.yml", true, false);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Packages"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "packages: in stackr.yml. Apply installs each one with the first available manager in prefer order. Remove takes a package off the list; it does not uninstall it.",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
                    .children(if yml.packages.is_empty() {
                        vec![div()
                            .text_xs()
                            .text_color(rgb(c_muted()))
                            .child("No packages yet. Add one by name, then Apply.")
                            .into_any_element()]
                    } else {
                        yml.packages
                            .iter()
                            .map(|name| {
                                let remove = name.clone();
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(div().text_sm().font_family(mono_font()).child(name.clone()))
                                    .child(outline_btn("Remove", cx, move |this, cx| {
                                        this.ask(vec![
                                            "packages".into(),
                                            "remove".into(),
                                            remove.clone(),
                                        ]);
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            })
                            .collect()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(self.text_field(
                                Field::PackageName,
                                &self.package_draft,
                                "package name (e.g. ripgrep)",
                                220.,
                                cx,
                            ))
                            .child(outline_btn("Add package", cx, |this, cx| {
                                this.add_package();
                                cx.notify();
                            }))
                            .child(outline_btn("Install now", cx, |this, cx| {
                                this.install_package_now();
                                cx.notify();
                            }))
                            .child(primary_btn("Apply packages", cx, |this, cx| {
                                if this.stackr_yml.packages.is_empty() {
                                    this.push_log("packages: is empty; add a package first".into());
                                } else {
                                    this.ask(vec!["apply".into()]);
                                }
                                cx.notify();
                            })),
                    )
                    .child(div().text_xs().text_color(rgb(c_muted())).child(
                        "Install now installs the typed name without adding it to the list. Install and Apply show the plan first.",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .mt(px(8.))
                            .child(self.text_field(
                                Field::PackageSearch,
                                &self.pkg_query,
                                "search packages (e.g. ripgrep)",
                                260.,
                                cx,
                            ))
                            .child(outline_btn(
                                if self.pkg_searching { "Searching…" } else { "Search" },
                                cx,
                                |this, cx| {
                                    if !this.pkg_searching {
                                        this.search_packages();
                                    }
                                    cx.notify();
                                },
                            )),
                    )
                    .child(div().text_xs().text_color(rgb(c_muted())).child(
                        if self.pkg_searching {
                            "Searching host and portable package managers. This can take up to a minute.".to_string()
                        } else if self.pkg_error.is_none() && !self.pkg_searched.is_empty() {
                            if self.pkg_hits.is_empty() {
                                format!("No matches for \u{201c}{}\u{201d}. Check the spelling or try a shorter name.", self.pkg_searched)
                            } else {
                                format!(
                                    "{} result{} for \u{201c}{}\u{201d}. Install uses that result's manager; Add saves only the name (Apply picks the manager from prefer).",
                                    self.pkg_hits.len(),
                                    if self.pkg_hits.len() == 1 { "" } else { "s" },
                                    self.pkg_searched
                                )
                            }
                        } else {
                            "Search finds a package across managers.".to_string()
                        },
                    ))
                    .children(self.pkg_error.clone().map(|e| {
                        div()
                            .text_xs()
                            .text_color(rgb(c_red()))
                            .child(format!("Search failed: {e}"))
                    }))
                    .children(self.pkg_hits.iter().map(|hit| {
                        let in_list = !hit.recipe && yml.packages.iter().any(|p| p == &hit.name);
                        let add_name = hit.name.clone();
                        let install = hit_install_args(hit);
                        let mut meta = vec![if hit.recipe {
                            "stackr app".to_string()
                        } else {
                            hit.provider.clone()
                        }];
                        if let Some(v) = &hit.version {
                            meta.push(v.clone());
                        }
                        if !hit.manager_installed {
                            meta.push(format!("{} not installed", hit.provider));
                        }
                        let mut left = div()
                            .flex()
                            .flex_col()
                            .min_w(px(0.))
                            .child(div().text_sm().font_family(mono_font()).child(hit.name.clone()))
                            .child(div().text_xs().text_color(rgb(c_muted())).child(meta.join(" · ")));
                        if let Some(d) = hit.description.as_ref().filter(|d| **d != hit.name) {
                            left = left.child(div().text_xs().text_color(rgb(c_muted())).child(d.clone()));
                        }
                        let mut actions = div().flex().gap(px(8.)).flex_none();
                        if !hit.recipe {
                            actions = actions.child(if in_list {
                                div()
                                    .text_xs()
                                    .text_color(rgb(c_muted()))
                                    .child("In packages")
                                    .into_any_element()
                            } else {
                                outline_btn("Add", cx, move |this, cx| {
                                    this.ask(vec!["packages".into(), "add".into(), add_name.clone()]);
                                    cx.notify();
                                })
                                .into_any_element()
                            });
                        }
                        actions = actions.child(outline_btn(
                            if hit.recipe { "Enable and install" } else { "Install" },
                            cx,
                            move |this, cx| {
                                this.ask(install.clone());
                                cx.notify();
                            },
                        ));
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(8.))
                            .pt(px(6.))
                            .border_t_1()
                            .border_color(rgb(c_border()))
                            .child(left)
                            .child(actions)
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Host"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "From stackr host scan --json (cache/host.json).",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
                    .child(
                        div().text_sm().child(if self.host_card.line.is_empty() {
                            "Not scanned yet".to_string()
                        } else {
                            self.host_card.line.clone()
                        }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(c_muted()))
                            .child(if self.host_card.managers.is_empty() {
                                "managers: —".to_string()
                            } else {
                                format!("managers: {}", self.host_card.managers)
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(c_muted()))
                            .child(if self.host_card.scanned_at.is_empty() {
                                "scanned_at: —".to_string()
                            } else {
                                format!("scanned_at: {}", self.host_card.scanned_at)
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(outline_btn("Rescan host", cx, |this, cx| {
                                this.load_host_and_cache();
                                cx.notify();
                            }))
                            .child(outline_btn("Init providers", cx, |this, cx| {
                                this.ask(vec!["init".into(), "--yes".into()]);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Cache"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "From stackr cache status --json.",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
                    .child(
                        div().text_sm().child(if self.cache_card.line.is_empty() {
                            "Unknown".to_string()
                        } else {
                            self.cache_card.line.clone()
                        }),
                    )
                    .child(outline_btn("Cache status", cx, |this, cx| {
                        this.load_host_and_cache();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("MCP HTTP server"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "mcp-server.yml — loopback host/port only. Built-in — Start/Stop and Save here (not on Services). Skills: stackr skills sync (npx + stackr.yml).",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(self.text_field(Field::McpHost, &mcp.host, "host", 140., cx))
                            .child(self.text_field(Field::McpPort, &mcp.port, "port", 100., cx))
                            .child(primary_btn("Save mcp-server.yml", cx, |this, cx| {
                                this.save_mcp_yml();
                                cx.notify();
                            }))
                            .child(outline_btn("Open in Editor", cx, |this, cx| {
                                this.open_stack_path("mcp-server.yml", true, false);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if mcp_running { c_accent() } else { c_muted() }))
                                    .child(mcp_line),
                            )
                            .child(if mcp_running {
                                danger_btn("Stop mcp-server", cx, |this, cx| {
                                    this.ask(vec![
                                        "services".into(),
                                        "stop".into(),
                                        "mcp-server".into(),
                                    ]);
                                    cx.notify();
                                })
                                .into_any_element()
                            } else {
                                primary_btn("Start mcp-server", cx, |this, cx| {
                                    this.ask(vec![
                                        "services".into(),
                                        "start".into(),
                                        "mcp-server".into(),
                                    ]);
                                    cx.notify();
                                })
                                .into_any_element()
                            })
                            .child(outline_btn("Sync skills", cx, |this, cx| {
                                this.ask(vec!["skills".into(), "sync".into()]);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Config paths"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "Map of $STACKR_DIR. stackr.yml and mcp-server.yml edit above. Apps own user config; Services owns standalone service.yml.",
            ))
            .child(
                div()
                    .p(px(12.))
                    .bg(rgb(c_card()))
                    .border_1()
                    .border_color(rgb(c_border()))
                    .rounded(px(10.))
                    .child(paths),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Appearance"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "Dark is default. Brand mark: pink, turquoise, ginger.",
            ))
            .child(div().flex().child(outline_btn(
                if self.settings.light() {
                    "Use dark mode"
                } else {
                    "Use light mode"
                },
                cx,
                |this, cx| {
                    this.toggle_theme();
                    cx.notify();
                },
            )))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Preferred editor"),
            )
            .child(div().text_xs().text_color(rgb(c_muted())).child(
                "Desktop-only. Opens recipe, user config, service.yml, and YAML when you choose Open in Editor. Blank uses $VISUAL, then $EDITOR, then cursor, code, cosmic-edit, or xdg-open.",
            ))
            .child(
                div()
                    .w(px(360.))
                    .px(px(12.))
                    .py(px(8.))
                    .border_1()
                    .border_color(rgb(if focused { c_text() } else { c_border() }))
                    .rounded(px(8.))
                    .bg(rgb(c_card()))
                    .text_sm()
                    .text_color(rgb(if focused || !self.settings.editor.is_empty() {
                        c_text()
                    } else {
                        c_muted()
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.field = Field::Editor;
                            window.focus(&this.focus);
                            cx.notify();
                        }),
                    )
                    .child(text),
            )
            .child(div().flex().child(primary_btn("Save editor", cx, |this, cx| {
                this.save_editor();
                cx.notify();
            })))
            .child(
                div()
                    .pt(px(8.))
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Keys"),
            )
            .child({
                let mut keys = div().flex().flex_col().gap(px(4.)).pb(px(16.));
                for (k, v) in KEYS {
                    keys = keys.child(kv_line((*k).into(), (*v).into()));
                }
                keys
            })
    }

    fn footer(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut bar = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .px(px(24.))
            .py(px(16.))
            .border_t_1()
            .border_color(rgb(c_border()));
        if let Some(id) = &self.sudo_for {
            bar = bar.child(
                div()
                    .text_sm()
                    .text_color(rgb(c_turquoise()))
                    .child(format!(
                        "Waiting for the sudo password for {id}. Enter sends it."
                    )),
            );
        } else if let Some(args) = &self.confirm {
            let label = args.join(" ");
            let prompt = if self.plan_error.is_some() {
                "This cannot run until the dry run passes. Escape goes back.".to_string()
            } else if self.plan_loading {
                format!("Reading the plan for stackr {}…", one_line(&label, 70))
            } else if self.plan_preview.is_some() {
                "Run this plan?".to_string()
            } else {
                format!("Run stackr {}?", one_line(&label, 70))
            };
            bar = bar.child(div().flex_1().text_sm().child(prompt));
            if self.can_accept() {
                bar = bar.child(primary_btn("Run", cx, |this, cx| {
                    this.accept_confirm();
                    cx.notify();
                }));
            }
            bar = bar.child(outline_btn(
                if self.plan_error.is_some() {
                    "Back"
                } else {
                    "Cancel"
                },
                cx,
                |this, cx| {
                    this.cancel_confirm();
                    cx.notify();
                },
            ));
        } else if let Some(cmd) = &self.running {
            bar = bar.child(div().text_sm().child(format!("Running stackr {cmd}")));
        } else if self.run_visible() {
            bar = bar.child(
                div()
                    .text_sm()
                    .text_color(rgb(c_muted()))
                    .child("Escape or Done goes back. The app list has been reloaded."),
            );
        } else {
            let hint = match self.page {
                Page::Apps => {
                    "Uninstall removes the tool. Purge also deletes its data. Both show a plan first."
                }
                Page::Settings => "Enter saves the editor.",
                Page::Dashboard => {
                    "Needs attention means enabled but not installed, or a broken app file."
                }
                Page::Doctor => "Check reloads issues. A fix asks before it runs.",
                Page::Setup => "Nothing changes until you run the plan.",
                Page::Stacks => {
                    "Enter in the Add form shows the plan. Nothing is copied until Run."
                }
                Page::Services => {
                    "Start and Stop ask first, then run stackr services. Refresh reloads the list."
                }
            };
            bar = bar.child(div().text_sm().text_color(rgb(c_muted())).child(hint));
        }
        let mut col = div().flex().flex_col().flex_shrink_0();
        if !self.run_visible() && self.confirm.is_none() {
            col = col.child(self.log_panel(cx));
        }
        col.child(bar)
    }

    /// The last few notes and output lines. Show output reopens the last run.
    fn log_panel(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let lines = progress_lines(&self.log, 3);
        let text = if lines.is_empty() {
            "Output from stackr shows up here.".to_string()
        } else {
            lines.join("\n")
        };
        let mut panel = div()
            .flex()
            .items_start()
            .gap(px(12.))
            .mx(px(24.))
            .mb(px(4.))
            .px(px(12.))
            .py(px(8.))
            .bg(rgb(c_card()))
            .border_1()
            .border_color(rgb(c_border()))
            .rounded(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(rgb(c_muted()))
                    .child(text),
            );
        if let Some(run) = &self.run {
            let label = match run.outcome() {
                Outcome::Failed(_) => "Show failed output",
                _ => "Show output",
            };
            panel = panel.child(outline_btn(label, cx, |this, cx| {
                this.show_run = true;
                cx.notify();
            }));
        }
        panel
    }
}

fn kv_line(k: String, v: String) -> impl IntoElement {
    div()
        .flex()
        .gap(px(12.))
        .text_xs()
        .child(div().w(px(110.)).text_color(rgb(c_muted())).child(k))
        .child(div().flex_1().child(v))
}

fn chip(
    label: impl Into<SharedString>,
    active: bool,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(999.))
        .text_xs()
        .border_1()
        .border_color(rgb(if active { c_text() } else { c_border() }))
        .bg(rgb(if active { c_card() } else { c_bg() }))
        .hover(|s| s.bg(rgb(c_card_hover())))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label.into())
}

#[allow(clippy::too_many_arguments)]
fn nav_btn(
    icon: &'static str,
    label: &'static str,
    icon_only: bool,
    active: bool,
    badge: Option<usize>,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
    on_badge: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    let mut row = div()
        .id(label)
        .flex()
        .items_center()
        .gap(px(10.))
        .when(icon_only, |el| {
            el.relative().justify_center().w(px(40.)).px(px(4.))
        })
        .when(!icon_only, |el| el.px(px(10.)))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .bg(rgb(if active { c_card() } else { c_panel() }))
        .text_color(rgb(if active { c_text() } else { c_muted() }))
        .hover(|s| s.bg(rgb(c_card_hover())).text_color(rgb(c_text())))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(
            svg()
                .path(icon)
                .size(px(18.))
                .flex_shrink_0()
                .text_color(rgb(if active { c_text() } else { c_muted() })),
        );
    if !icon_only {
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(label),
        );
    }
    if let Some(n) = badge {
        let mut badge_el = div()
            .text_xs()
            .text_color(rgb(c_turquoise()))
            .px(px(if icon_only { 4. } else { 6. }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    on_badge(this, cx);
                }),
            )
            .child(n.to_string());
        if icon_only {
            badge_el = badge_el.absolute().top(px(0.)).right(px(0.));
        }
        row = row.child(badge_el);
    }
    row
}

fn primary_btn(
    label: impl Into<SharedString>,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .bg(rgb(c_accent()))
        .text_color(rgb(0xfafafa))
        .hover(|s| s.bg(rgb(0xb84e16)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label.into())
}

fn danger_btn(
    label: impl Into<SharedString>,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .border_1()
        .border_color(rgb(c_red()))
        .text_color(rgb(c_red()))
        .hover(|s| s.bg(rgb(c_red_c_bg())))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label.into())
}

fn outline_btn(
    label: impl Into<SharedString>,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .border_1()
        .border_color(rgb(c_border()))
        .hover(|s| s.bg(rgb(c_card_hover())))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label.into())
}

fn badge(row: &AppRow) -> impl IntoElement {
    let (bg, fg, label) = if !row.valid {
        (c_red_c_bg(), c_red(), "Invalid")
    } else if row.installed {
        (c_accent_c_bg(), c_accent(), "Installed")
    } else if row.enabled {
        (c_turquoise_c_bg(), c_turquoise(), "Enabled")
    } else {
        (0x27272a, c_muted(), "Off")
    };
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(999.))
        .text_xs()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .child(label)
}

fn stackr_bin() -> String {
    if let Ok(p) = std::env::var("STACKR_BIN") {
        return p;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("stackr");
        if sibling.is_file() {
            return sibling.display().to_string();
        }
    }
    "stackr".into()
}

fn with_dir(dir: &Option<String>, args: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(d) = dir {
        out.push("--dir".into());
        out.push(d.clone());
    }
    out.extend(args.iter().map(|s| (*s).to_string()));
    out
}

fn run_collect(dir: &Option<String>, args: &[&str]) -> Result<String> {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let out = command_output(dir, &owned)?;
    if !out.status.success() {
        anyhow::bail!(
            "stackr {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Dry-run text: JSON plan on stdout, or the stderr note when there is nothing to do.
fn run_text(dir: &Option<String>, args: &[String]) -> Result<String> {
    let out = command_output(dir, args)?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !out.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        anyhow::bail!(
            "stackr {} failed: {}",
            args.join(" "),
            if msg.is_empty() {
                out.status.to_string()
            } else {
                msg
            }
        );
    }
    if stdout.is_empty() {
        Ok(stderr)
    } else {
        Ok(stdout)
    }
}

fn command_output(dir: &Option<String>, args: &[String]) -> Result<std::process::Output> {
    Command::new(stackr_bin())
        .env("NO_COLOR", "1")
        .args(with_dir_strings(dir, args))
        .output()
        .with_context(|| format!("run {}", stackr_bin()))
}

fn with_dir_strings(dir: &Option<String>, args: &[String]) -> Vec<String> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    with_dir(dir, &refs)
}

fn start_command(
    dir: &Option<String>,
    args: &[String],
) -> Result<(
    std::process::ChildStdin,
    std::process::Child,
    std::process::ChildStdout,
    std::process::ChildStderr,
)> {
    let mut cmd = Command::new(stackr_bin());
    cmd.env("NO_COLOR", "1")
        // Opt in to the password handshake. The CLI prints `sudo needed:` on
        // stderr and reads one line from this stdin. Without the variable a
        // pipe is never a password.
        .env("STACKR_SUDO_PASSWORD_STDIN", "1");
    if let Some(d) = dir {
        cmd.arg("--dir").arg(d);
    }
    let mut child = cmd
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("run {}", stackr_bin()))?;
    let stdin = child.stdin.take().context("stdin")?;
    let stdout = child.stdout.take().context("stdout")?;
    let stderr = child.stderr.take().context("stderr")?;
    Ok((stdin, child, stdout, stderr))
}

/// gpui on Linux does not resolve the generic `monospace` family, so ask fontconfig once.
fn mono_font() -> SharedString {
    static FONT: std::sync::OnceLock<SharedString> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        Command::new("fc-match")
            .args(["-f", "%{family}", "monospace"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .split(',')
                    .next()
                    .map(|f| f.trim().to_string())
            })
            .filter(|f| !f.is_empty())
            .unwrap_or_else(|| "DejaVu Sans Mono".to_string())
            .into()
    })
    .clone()
}

fn open_in_editor(editor: &str, path: &str, tx: &Sender<Msg>) {
    match Command::new("sh")
        .arg("-c")
        .arg(format!("{editor} \"$1\""))
        .arg("sh")
        .arg(path)
        .spawn()
    {
        Ok(mut child) => {
            let _ = tx.send(Msg::Line(format!("opened {path} with {editor}")));
            let _ = child.wait();
        }
        Err(e) => {
            let _ = tx.send(Msg::Line(format!("could not start {editor}: {e}")));
        }
    }
}

fn parse_dir() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--dir" {
            return args.next();
        }
        if let Some(rest) = a.strip_prefix("--dir=") {
            return Some(rest.to_string());
        }
    }
    None
}

fn main() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        eprintln!("stackr-gui: no Wayland or X11 display. Set WAYLAND_DISPLAY or DISPLAY.");
        std::process::exit(1);
    }
    desktop::ensure_identity();
    let dir = parse_dir();
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1100.), px(720.)), cx);
            if let Err(e) = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(640.), px(440.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("stackr".into()),
                        appears_transparent: false,
                        traffic_light_position: None,
                    }),
                    app_id: Some(desktop::app_id().into()),
                    ..Default::default()
                },
                |_, cx| cx.new(|cx| StackrWindow::new(dir.clone(), cx)),
            ) {
                eprintln!("stackr-gui: {e:#}");
            }
        });
}
