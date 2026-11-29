//! stackr desktop window. It runs the `stackr` CLI. It does not link stackr-core.

mod present;

use anyhow::{Context, Result};
use gpui::{
    App, Application, Bounds, Context as Cx, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use present::{AppRow, counts, filter_rows, parse_list, sudo_needed, sudo_reply};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

const BG: u32 = 0x09090b;
const PANEL: u32 = 0x0c0c0e;
const CARD: u32 = 0x18181b;
const CARD_HOVER: u32 = 0x27272a;
const BORDER: u32 = 0x27272a;
const TEXT: u32 = 0xfafafa;
const MUTED: u32 = 0xa1a1aa;
const GREEN_BG: u32 = 0x052e16;
const GREEN: u32 = 0x4ade80;
const AMBER_BG: u32 = 0x422006;
const AMBER: u32 = 0xfbbf24;

enum Page {
    Dashboard,
    Apps,
    Doctor,
}

struct Msg(String);

struct StackrWindow {
    dir: Option<String>,
    page: Page,
    rows: Vec<AppRow>,
    query: String,
    selected: Option<String>,
    log: Vec<String>,
    confirm: Option<Vec<String>>,
    sudo_for: Option<String>,
    password: String,
    focus_search: bool,
    status: SharedString,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    stdin: Option<std::process::ChildStdin>,
    focus: FocusHandle,
}

impl StackrWindow {
    fn new(dir: Option<String>, cx: &mut Cx<Self>) -> Self {
        let (tx, rx) = mpsc::channel();
        let focus = cx.focus_handle();
        let mut win = Self {
            dir,
            page: Page::Dashboard,
            rows: Vec::new(),
            query: String::new(),
            selected: None,
            log: Vec::new(),
            confirm: None,
            sudo_for: None,
            password: String::new(),
            focus_search: true,
            status: "Loading apps…".into(),
            rx,
            tx: tx.clone(),
            stdin: None,
            focus,
        };
        win.refresh(cx);
        win.arm(cx);
        win
    }

    fn refresh(&mut self, cx: &mut Cx<Self>) {
        let dir = self.dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || match run_collect(&dir, &["list", "--json"]) {
            Ok(out) => {
                let _ = tx.send(Msg(format!("__list__{out}")));
            }
            Err(e) => {
                let _ = tx.send(Msg(format!("list failed: {e:#}")));
            }
        });
        cx.notify();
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
        while let Ok(Msg(line)) = self.rx.try_recv() {
            if let Some(json) = line.strip_prefix("__list__") {
                match parse_list(json) {
                    Ok(rows) => {
                        let (n, en, ins) = counts(&rows);
                        self.status = format!("{n} apps · {en} enabled · {ins} installed").into();
                        self.rows = rows;
                    }
                    Err(e) => self.push_log(format!("could not read list: {e:#}")),
                }
                continue;
            }
            if let Some(id) = sudo_needed(&line) {
                self.sudo_for = Some(id.to_string());
                self.password.clear();
                self.focus_search = false;
                self.push_log(format!("sudo needed for {id}"));
                continue;
            }
            if !line.is_empty() {
                self.push_log(line);
            }
        }
    }

    fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 200 {
            let drop_n = self.log.len() - 200;
            self.log.drain(0..drop_n);
        }
    }

    fn ask(&mut self, args: Vec<String>) {
        self.confirm = Some(args);
        self.sudo_for = None;
    }

    fn run_confirmed(&mut self) {
        let Some(args) = self.confirm.take() else {
            return;
        };
        self.spawn(&args);
    }

    fn spawn(&mut self, args: &[String]) {
        match spawn_stream(&self.dir, args) {
            Ok((stdin, rx)) => {
                self.stdin = Some(stdin);
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    while let Ok(line) = rx.recv() {
                        if tx.send(Msg(line)).is_err() {
                            break;
                        }
                    }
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
    }

    fn on_key(&mut self, ev: &KeyDownEvent) {
        let key = ev.keystroke.key.as_str();
        let target = if self.sudo_for.is_some() {
            &mut self.password
        } else if self.focus_search {
            &mut self.query
        } else {
            return;
        };
        match key {
            "backspace" => {
                target.pop();
            }
            "enter" if self.sudo_for.is_some() => self.submit_password(),
            "space" => target.push(' '),
            other if other.chars().count() == 1 && !ev.keystroke.modifiers.modified() => {
                target.push_str(other);
            }
            _ => {}
        }
    }
}

impl Render for StackrWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Cx<Self>) -> impl IntoElement {
        let shown = filter_rows(&self.rows, &self.query);
        let (n, enabled, installed) = counts(&self.rows);
        let page = match self.page {
            Page::Dashboard => "Dashboard",
            Page::Apps => "Apps",
            Page::Doctor => "Doctor",
        };

        div()
            .id("shell")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                this.on_key(ev);
                cx.notify();
            }))
            .flex()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .child(self.header(page, cx))
                    .child(self.metrics(n, enabled, installed))
                    .child(self.body(&shown, cx))
                    .child(self.footer(cx)),
            )
    }
}

impl StackrWindow {
    fn sidebar(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(px(256.))
            .h_full()
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(BORDER))
            .p(px(20.))
            .gap(px(8.))
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::BOLD)
                    .pb(px(16.))
                    .child("stackr"),
            )
            .child(nav_btn(
                "Dashboard",
                matches!(self.page, Page::Dashboard),
                cx,
                |this, cx| {
                    this.page = Page::Dashboard;
                    cx.notify();
                },
            ))
            .child(nav_btn(
                "Apps",
                matches!(self.page, Page::Apps),
                cx,
                |this, cx| {
                    this.page = Page::Apps;
                    cx.notify();
                },
            ))
            .child(nav_btn(
                "Doctor",
                matches!(self.page, Page::Doctor),
                cx,
                |this, cx| {
                    this.page = Page::Doctor;
                    this.ask(vec!["doctor".into()]);
                    cx.notify();
                },
            ))
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(self.status.clone()),
            )
    }

    fn header(&self, title: &str, cx: &mut Cx<Self>) -> impl IntoElement {
        let query = if self.focus_search {
            if self.query.is_empty() {
                "Search apps".to_string()
            } else {
                self.query.clone()
            }
        } else {
            self.query.clone()
        };
        let placeholder = self.focus_search && self.query.is_empty();
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(32.))
            .pt(px(28.))
            .pb(px(8.))
            .gap(px(16.))
            .child(
                div()
                    .text_2xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(280.))
                            .px(px(12.))
                            .py(px(8.))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .rounded(px(8.))
                            .bg(rgb(CARD))
                            .text_sm()
                            .text_color(rgb(if placeholder { MUTED } else { TEXT }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.focus_search = true;
                                    window.focus(&this.focus);
                                    cx.notify();
                                }),
                            )
                            .child(query),
                    )
                    .child(primary_btn("Refresh", cx, |this, cx| {
                        this.refresh(cx);
                    })),
            )
    }

    fn metrics(&self, n: usize, enabled: usize, installed: usize) -> impl IntoElement {
        div()
            .flex()
            .gap(px(12.))
            .px(px(32.))
            .py(px(16.))
            .child(metric(n, "Apps"))
            .child(metric(enabled, "Enabled"))
            .child(metric(installed, "Installed"))
    }

    fn body(&self, shown: &[&AppRow], cx: &mut Cx<Self>) -> impl IntoElement {
        if matches!(self.page, Page::Doctor) {
            return div()
                .flex_1()
                .px(px(32.))
                .child(self.log_panel())
                .into_any_element();
        }
        let mut grid = div()
            .flex()
            .flex_wrap()
            .gap(px(12.))
            .px(px(32.))
            .pb(px(16.));
        if shown.is_empty() {
            grid = grid.child(div().text_color(rgb(MUTED)).child("No apps match."));
        }
        for row in shown {
            let id = row.id.clone();
            let selected = self.selected.as_deref() == Some(row.id.as_str());
            grid = grid.child(self.card(row, selected, cx, id));
        }
        div()
            .id("apps")
            .flex_1()
            .overflow_y_scroll()
            .child(grid)
            .into_any_element()
    }

    fn card(
        &self,
        row: &AppRow,
        selected: bool,
        cx: &mut Cx<Self>,
        id: String,
    ) -> impl IntoElement {
        let version = row.version.clone().unwrap_or_else(|| "—".into());
        div()
            .w(px(240.))
            .p(px(16.))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(if selected { TEXT } else { BORDER }))
            .rounded(px(10.))
            .hover(|s| s.bg(rgb(CARD_HOVER)).border_color(rgb(0x3f3f46)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.selected = Some(id.clone());
                    this.page = Page::Apps;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(row.label.clone()),
                    )
                    .child(badge(row)),
            )
            .child(
                div()
                    .pt(px(8.))
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(format!("{} · {version}", row.id)),
            )
    }

    fn footer(&self, cx: &mut Cx<Self>) -> impl IntoElement {
        let mut bar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(32.))
            .py(px(16.))
            .border_t_1()
            .border_color(rgb(BORDER));
        if let Some(id) = &self.sudo_for {
            let shown = if self.password.is_empty() {
                "Password".to_string()
            } else {
                "•".repeat(self.password.chars().count())
            };
            bar = bar
                .child(div().text_sm().child(format!("{id} needs sudo")))
                .child(
                    div()
                        .w(px(220.))
                        .px(px(12.))
                        .py(px(8.))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .rounded(px(8.))
                        .bg(rgb(CARD))
                        .text_sm()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.focus_search = false;
                                window.focus(&this.focus);
                                cx.notify();
                            }),
                        )
                        .child(shown),
                )
                .child(primary_btn("Continue", cx, |this, cx| {
                    this.submit_password();
                    cx.notify();
                }));
        } else if let Some(args) = &self.confirm {
            let label = args.join(" ");
            bar = bar
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .child(format!("Run stackr {label}?")),
                )
                .child(primary_btn("Run", cx, |this, cx| {
                    this.run_confirmed();
                    cx.notify();
                }))
                .child(outline_btn("Cancel", cx, |this, cx| {
                    this.confirm = None;
                    cx.notify();
                }));
        } else if let Some(id) = &self.selected {
            let install_id = id.clone();
            let enable_id = id.clone();
            bar = bar
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(rgb(MUTED))
                        .child(id.clone()),
                )
                .child(outline_btn("Enable", cx, move |this, cx| {
                    this.ask(vec!["enable".into(), enable_id.clone()]);
                    cx.notify();
                }))
                .child(primary_btn("Install", cx, move |this, cx| {
                    this.ask(vec!["install".into(), install_id.clone(), "--yes".into()]);
                    cx.notify();
                }));
        } else {
            bar = bar.child(
                div()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child("Select an app"),
            );
        }
        div().flex().flex_col().child(self.log_panel()).child(bar)
    }

    fn log_panel(&self) -> impl IntoElement {
        let text = if self.log.is_empty() {
            "Output from stackr shows up here.".to_string()
        } else {
            self.log
                .iter()
                .rev()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n")
        };
        div()
            .px(px(32.))
            .py(px(8.))
            .text_xs()
            .text_color(rgb(MUTED))
            .child(text)
    }
}

fn nav_btn(
    label: &'static str,
    active: bool,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .bg(rgb(if active { CARD } else { PANEL }))
        .hover(|s| s.bg(rgb(CARD_HOVER)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label)
}

fn primary_btn(
    label: &'static str,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .bg(rgb(TEXT))
        .text_color(rgb(BG))
        .hover(|s| s.bg(rgb(0xe4e4e7)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label)
}

fn outline_btn(
    label: &'static str,
    cx: &mut Cx<StackrWindow>,
    on: impl Fn(&mut StackrWindow, &mut Cx<StackrWindow>) + 'static,
) -> impl IntoElement {
    div()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(8.))
        .text_sm()
        .border_1()
        .border_color(rgb(BORDER))
        .hover(|s| s.bg(rgb(CARD_HOVER)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on(this, cx)),
        )
        .child(label)
}

fn metric(n: usize, label: &str) -> impl IntoElement {
    div()
        .w(px(160.))
        .p(px(16.))
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(10.))
        .child(
            div()
                .text_3xl()
                .font_weight(gpui::FontWeight::BOLD)
                .child(n.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(label.to_string()),
        )
}

fn badge(row: &AppRow) -> impl IntoElement {
    let (bg, fg, label) = if row.installed {
        (GREEN_BG, GREEN, "Installed")
    } else if row.enabled {
        (AMBER_BG, AMBER, "Enabled")
    } else {
        (CARD, MUTED, "Off")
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
    let out = Command::new(stackr_bin())
        .args(with_dir(dir, args))
        .output()
        .with_context(|| format!("run {}", stackr_bin()))?;
    if !out.status.success() {
        anyhow::bail!(
            "stackr {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn spawn_stream(
    dir: &Option<String>,
    args: &[String],
) -> Result<(std::process::ChildStdin, Receiver<String>)> {
    let mut cmd = Command::new(stackr_bin());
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
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    std::thread::spawn(move || {
        let _child = child;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if tx2.send(line).is_err() {
                break;
            }
        }
    });
    Ok((stdin, rx))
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
    let dir = parse_dir();
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1100.), px(720.)), cx);
        if let Err(e) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| StackrWindow::new(dir.clone(), cx)),
        ) {
            eprintln!("stackr-gui: {e:#}");
        }
    });
}
