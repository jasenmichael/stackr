//! One `stackr` process as the window shows it. Pure: output lines in, view state out.
//! No window, no process. The CLI prints `==> <action> <app>` when a step starts,
//! `<app>: <action> failed[: msg]` when one fails, then `N ok, N failed, N skipped`
//! and `log: <path>` (see `print_event` / `print_summary` in the CLI).

/// Lines kept for one run. Older lines drop off the top.
const MAX_LINES: usize = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// The `$ stackr …` line the window adds.
    Command,
    /// `==> install jq`
    Step,
    /// Installer output and anything unclassified.
    Output,
    /// `warning:` / `note:`
    Warning,
    /// `error:` or a failed step.
    Error,
    /// The summary count and the log path.
    Summary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLine {
    pub text: String,
    pub kind: LineKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Running,
    Ok,
    Failed(Option<i32>),
    /// The user pressed Stop.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub args: Vec<String>,
    pub lines: Vec<RunLine>,
    /// Steps in the plan the user accepted, when there was one.
    pub total: Option<usize>,
    /// Steps started so far.
    pub started: usize,
    /// The step running now, such as `install jq`.
    pub current: Option<String>,
    /// One line per failed step.
    pub failed: Vec<String>,
    /// `1 ok, 0 failed, 0 skipped`
    pub summary: Option<String>,
    pub log_file: Option<String>,
    /// `None` while running. `Some(code)` once the process exits (`None` code: killed).
    pub exit: Option<Option<i32>>,
    /// Stop was pressed. The exit that follows is shown as Stopped.
    pub stop_requested: bool,
}

impl Run {
    pub fn new(args: Vec<String>, total: Option<usize>) -> Self {
        let mut run = Self {
            lines: Vec::new(),
            total: total.filter(|n| *n > 0),
            started: 0,
            current: None,
            failed: Vec::new(),
            summary: None,
            log_file: None,
            exit: None,
            stop_requested: false,
            args,
        };
        run.lines.push(RunLine {
            text: format!("$ stackr {}", run.args.join(" ")),
            kind: LineKind::Command,
        });
        run
    }

    pub fn label(&self) -> String {
        self.args.join(" ")
    }

    pub fn is_running(&self) -> bool {
        self.exit.is_none()
    }

    pub fn push(&mut self, line: &str) {
        let text = line.trim_end();
        if text.trim().is_empty() {
            return;
        }
        let kind = classify(text);
        match kind {
            LineKind::Step => {
                self.started += 1;
                self.current = text.strip_prefix("==> ").map(|s| s.trim().to_string());
            }
            LineKind::Error if failed_step(text) => self.failed.push(text.trim().to_string()),
            LineKind::Summary => {
                if let Some(path) = text.trim().strip_prefix("log: ") {
                    self.log_file = Some(path.trim().to_string());
                } else {
                    self.summary = Some(text.trim().to_string());
                }
            }
            _ => {}
        }
        self.lines.push(RunLine {
            text: text.to_string(),
            kind,
        });
        if self.lines.len() > MAX_LINES {
            let drop_n = self.lines.len() - MAX_LINES;
            self.lines.drain(0..drop_n);
        }
    }

    pub fn finish(&mut self, code: Option<i32>) {
        self.exit = Some(code);
        if !self.stop_requested {
            self.current = None;
        }
    }

    pub fn outcome(&self) -> Outcome {
        match self.exit {
            None => Outcome::Running,
            Some(_) if self.stop_requested => Outcome::Stopped,
            Some(Some(0)) if self.failed.is_empty() => Outcome::Ok,
            Some(code) => Outcome::Failed(code),
        }
    }

    /// Page title for the run view.
    pub fn title(&self) -> &'static str {
        match self.outcome() {
            Outcome::Running => "Running",
            Outcome::Ok => "Done",
            Outcome::Failed(_) => "Failed",
            Outcome::Stopped => "Stopped",
        }
    }

    /// One line under the title: where the run is, or how it ended.
    pub fn status(&self) -> String {
        match self.outcome() {
            Outcome::Running if self.stop_requested => "Stopping…".to_string(),
            Outcome::Stopped => match &self.current {
                Some(step) => format!("Stopped during {step}. That step may be half done."),
                None => "Stopped.".to_string(),
            },
            Outcome::Running => match (&self.current, self.total) {
                (Some(cur), Some(total)) => {
                    format!("Step {} of {total}: {cur}", self.started.min(total))
                }
                (Some(cur), None) => format!("Step {}: {cur}", self.started),
                (None, Some(1)) => "Preparing 1 step".to_string(),
                (None, Some(total)) => format!("Preparing {total} steps"),
                (None, None) => "Starting".to_string(),
            },
            Outcome::Ok => self
                .summary
                .clone()
                .unwrap_or_else(|| "Finished without errors.".to_string()),
            Outcome::Failed(code) => {
                let why = match code {
                    Some(c) => format!("exited {c}"),
                    None => "stopped by a signal".to_string(),
                };
                let first_error = self
                    .lines
                    .iter()
                    .find(|l| l.kind == LineKind::Error)
                    .map(|l| {
                        l.text
                            .trim()
                            .trim_start_matches("error:")
                            .trim()
                            .to_string()
                    });
                match (&self.summary, first_error) {
                    (Some(s), _) => format!("{s} ({why})"),
                    (None, Some(err)) => format!("{err} ({why})"),
                    (None, None) => format!("stackr {why}"),
                }
            }
        }
    }

    /// Share of the plan's steps that have finished, for the progress bar.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total?;
        let done = match self.exit {
            Some(_) => total,
            None => self.started.saturating_sub(1).min(total),
        };
        Some(done as f32 / total as f32)
    }
}

/// `42s`, `3m 05s`
pub fn elapsed_label(d: std::time::Duration) -> String {
    let secs = d.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

/// `jq: install failed: …`
fn failed_step(text: &str) -> bool {
    let Some((app, rest)) = text.trim().split_once(": ") else {
        return false;
    };
    !app.contains(' ')
        && rest
            .split_once(' ')
            .is_some_and(|(_, tail)| tail == "failed" || tail.starts_with("failed:"))
}

fn summary_count(text: &str) -> bool {
    let parts: Vec<&str> = text.split(", ").collect();
    parts.len() == 3
        && ["ok", "failed", "skipped"]
            .iter()
            .zip(&parts)
            .all(|(word, part)| {
                part.split_once(' ')
                    .is_some_and(|(n, w)| w == *word && n.parse::<usize>().is_ok())
            })
}

pub fn classify(text: &str) -> LineKind {
    let t = text.trim();
    if t.starts_with("==> ") {
        LineKind::Step
    } else if t.starts_with("$ stackr ") {
        LineKind::Command
    } else if t.starts_with("error:") || failed_step(t) {
        LineKind::Error
    } else if t.starts_with("warning:") || t.starts_with("note:") {
        LineKind::Warning
    } else if summary_count(t) || t.starts_with("log: ") {
        LineKind::Summary
    } else {
        LineKind::Output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn steps_and_summary_are_tracked() {
        let mut run = Run::new(args("install jq fd --yes"), Some(2));
        assert_eq!(run.lines[0].kind, LineKind::Command);
        assert_eq!(run.status(), "Preparing 2 steps");
        assert_eq!(run.fraction(), Some(0.0));
        run.push("==> install jq");
        run.push("[jq] fetching");
        assert_eq!(run.status(), "Step 1 of 2: install jq");
        run.push("==> install fd");
        assert_eq!(run.status(), "Step 2 of 2: install fd");
        assert_eq!(run.fraction(), Some(0.5));
        run.push("2 ok, 0 failed, 0 skipped");
        run.push("log: /tmp/x.log");
        run.finish(Some(0));
        assert_eq!(run.outcome(), Outcome::Ok);
        assert_eq!(run.title(), "Done");
        assert_eq!(run.status(), "2 ok, 0 failed, 0 skipped");
        assert_eq!(run.log_file.as_deref(), Some("/tmp/x.log"));
        assert_eq!(run.fraction(), Some(1.0));
    }

    #[test]
    fn a_failed_step_fails_the_run() {
        let mut run = Run::new(args("install broken --yes"), Some(1));
        run.push("==> install broken");
        run.push("broken: install failed: exit status 2");
        run.push("0 ok, 1 failed, 0 skipped");
        run.finish(Some(3));
        assert_eq!(run.outcome(), Outcome::Failed(Some(3)));
        assert_eq!(run.title(), "Failed");
        assert_eq!(run.failed, vec!["broken: install failed: exit status 2"]);
        assert_eq!(run.status(), "0 ok, 1 failed, 0 skipped (exited 3)");
    }

    #[test]
    fn exit_without_summary_says_the_code() {
        let mut run = Run::new(args("doctor --json"), None);
        assert_eq!(run.status(), "Starting");
        assert_eq!(run.fraction(), None);
        run.push("plain output");
        run.finish(Some(1));
        assert_eq!(run.status(), "stackr exited 1");
        run.push("error: lock held by pid 42");
        assert_eq!(run.status(), "lock held by pid 42 (exited 1)");
        run.finish(None);
        assert_eq!(run.status(), "lock held by pid 42 (stopped by a signal)");
    }

    #[test]
    fn elapsed_is_short() {
        use std::time::Duration;
        assert_eq!(elapsed_label(Duration::from_millis(900)), "0s");
        assert_eq!(elapsed_label(Duration::from_secs(42)), "42s");
        assert_eq!(elapsed_label(Duration::from_secs(185)), "3m 05s");
    }

    #[test]
    fn stop_shows_the_interrupted_step() {
        let mut run = Run::new(args("install jq --yes"), Some(1));
        run.push("==> install jq");
        run.stop_requested = true;
        assert_eq!(run.outcome(), Outcome::Running);
        assert_eq!(run.status(), "Stopping…");
        run.finish(None);
        assert_eq!(run.outcome(), Outcome::Stopped);
        assert_eq!(run.title(), "Stopped");
        assert_eq!(
            run.status(),
            "Stopped during install jq. That step may be half done."
        );
    }

    #[test]
    fn lines_are_classified() {
        assert_eq!(classify("==> update gh"), LineKind::Step);
        assert_eq!(classify("[gh] ok"), LineKind::Output);
        assert_eq!(classify("warning: PATH not refreshed"), LineKind::Warning);
        assert_eq!(
            classify("note: 'nix' is already installed"),
            LineKind::Warning
        );
        assert_eq!(classify("error: no such app"), LineKind::Error);
        assert_eq!(classify("gh: update failed"), LineKind::Error);
        assert_eq!(classify("this download failed: retry"), LineKind::Output);
        assert_eq!(classify("1 ok, 0 failed, 2 skipped"), LineKind::Summary);
        assert_eq!(classify("log: /x"), LineKind::Summary);
        assert_eq!(classify("a ok, 0 failed, 0 skipped"), LineKind::Output);
    }

    #[test]
    fn blank_lines_are_dropped_and_the_buffer_is_bounded() {
        let mut run = Run::new(args("check"), None);
        run.push("   ");
        assert_eq!(run.lines.len(), 1);
        for i in 0..(MAX_LINES + 10) {
            run.push(&format!("line {i}"));
        }
        assert_eq!(run.lines.len(), MAX_LINES);
        assert_eq!(
            run.lines.last().map(|l| l.text.clone()),
            Some(format!("line {}", MAX_LINES + 9))
        );
    }
}
