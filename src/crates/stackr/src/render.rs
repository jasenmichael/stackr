//! Rendering of core results.

use crate::ui::Ui;
use stackr_core::AppStatus;

pub fn list_table(ui: &Ui, rows: &[AppStatus]) -> String {
    let mut t = ui.table();
    t.set_header(vec![
        "ID",
        "LABEL",
        "ENABLED",
        "INSTALLED",
        "VERSION",
        "PIN",
        "LATEST",
        "NOTES",
    ]);
    for r in rows {
        t.add_row(vec![
            r.id.clone(),
            r.label.clone(),
            crate::ui::yes_no(r.enabled).into(),
            crate::ui::yes_no(r.installed).into(),
            r.version.clone().unwrap_or_else(|| "-".into()),
            r.pin.clone().unwrap_or_else(|| "-".into()),
            r.latest.clone().unwrap_or_else(|| "-".into()),
            r.notes.join(", "),
        ]);
    }
    t.to_string()
}

/// Render Markdown for the terminal (plain when not a TTY).
pub fn markdown(ui: &Ui, md: &str) -> String {
    if ui.color {
        termimad::MadSkin::default().term_text(md).to_string()
    } else {
        md.to_string()
    }
}
