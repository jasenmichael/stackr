//! stackr CLI: a thin frontend over stackr-core.

mod cli;
mod commands;
mod desktop;
mod render;
mod ui;

use clap::Parser;

fn main() {
    let cli = cli::Cli::parse();
    let ui = ui::Ui::new(&cli.global);
    let code = match commands::run(cli, ui) {
        Ok(code) => code,
        Err(e) => {
            if let Some(ui::ExitCode(c)) = e.downcast_ref::<ui::ExitCode>() {
                *c
            } else {
                eprintln!("{} {e:#}", ui.red("error:"));
                if e.downcast_ref::<ui::UsageError>().is_some() {
                    2
                } else {
                    1
                }
            }
        }
    };
    std::process::exit(code);
}
