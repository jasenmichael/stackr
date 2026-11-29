//! Terminal helpers: color, tables, prompts.

use std::io::IsTerminal;

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // `yes`/`confirm` are used by mutating commands (M1)
pub struct Ui {
    pub color: bool,
    pub quiet: bool,
    pub verbose: bool,
    /// stdin and stdout are terminals and --yes wasn't given
    pub interactive: bool,
    pub yes: bool,
    pub json: bool,
}

impl Ui {
    pub fn new(g: &crate::cli::Global) -> Ui {
        let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
        let no_color_env = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Ui {
            color: !g.no_color && !no_color_env && std::io::stdout().is_terminal(),
            quiet: g.quiet,
            verbose: g.verbose,
            interactive: tty && !g.yes,
            yes: g.yes,
            json: g.json,
        }
    }

    fn paint(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    pub fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    pub fn green(&self, s: &str) -> String {
        self.paint("32", s)
    }
    pub fn red(&self, s: &str) -> String {
        self.paint("31", s)
    }
    pub fn yellow(&self, s: &str) -> String {
        self.paint("33", s)
    }

    /// Informational line (stderr unless quiet). Keeps stdout clean for --json.
    pub fn info(&self, s: &str) {
        if !self.quiet {
            eprintln!("{s}");
        }
    }
    pub fn warn(&self, s: &str) {
        eprintln!("{} {s}", self.yellow("warning:"));
    }

    pub fn table(&self) -> comfy_table::Table {
        let mut t = comfy_table::Table::new();
        t.load_style(comfy_table::presets::NOTHING);
        if !self.color {
            t.force_no_tty();
        }
        t
    }

    #[allow(dead_code)]
    /// Ask y/N. Non-interactive: true only with --yes, otherwise an error.
    pub fn confirm(&self, question: &str, default: bool) -> anyhow::Result<bool> {
        if self.yes {
            return Ok(true);
        }
        if !self.interactive {
            anyhow::bail!(UsageError(format!(
                "{question} — confirmation needed; re-run with --yes (or in a terminal)"
            )));
        }
        Ok(inquire::Confirm::new(question)
            .with_default(default)
            .prompt()?)
    }

    /// Multi-select. Non-interactive: returns the defaults.
    pub fn multi_select(
        &self,
        question: &str,
        options: &[String],
        defaults: &[usize],
    ) -> anyhow::Result<Vec<usize>> {
        if !self.interactive {
            return Ok(defaults.to_vec());
        }
        if options.is_empty() {
            return Ok(vec![]);
        }
        let ans = inquire::MultiSelect::new(question, options.to_vec())
            .with_default(defaults)
            .with_page_size(20)
            .raw_prompt()?;
        Ok(ans.into_iter().map(|o| o.index).collect())
    }
}

/// An error that maps to exit code 2.
#[derive(Debug)]
pub struct UsageError(pub String);
impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for UsageError {}

/// Exit with a specific code after printing nothing more.
#[derive(Debug)]
pub struct ExitCode(pub i32);
impl std::fmt::Display for ExitCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "exit {}", self.0)
    }
}
impl std::error::Error for ExitCode {}

pub fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}
