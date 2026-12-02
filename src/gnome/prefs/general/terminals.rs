use std::rc::Rc;

use adw::prelude::*;
use trame::locale::Strings;
use trame::preferences::{
    MAX_HISTORY_LINES, MAX_INSTANCE_TABS, MIN_HISTORY_LINES, MIN_INSTANCE_TABS, Preferences,
};
use trame::ui::frame::SettingControl;

use crate::gnome::prefs::rows::{Flag, RowSync, spin, switch};
use crate::gnome::prefs::{group, page};

const TABS: (f64, f64, f64) = (MIN_INSTANCE_TABS as f64, MAX_INSTANCE_TABS as f64, 1.0);
const LINES: (f64, f64, f64) = (MIN_HISTORY_LINES as f64, MAX_HISTORY_LINES as f64, 100.0);

pub fn terminals(rows: &Rc<RowSync>, strings: &Strings) -> adw::PreferencesPage {
    let launch = [
        command_row(rows, strings.startup_command).upcast(),
        spin(rows, strings.instance_tabs, TABS, (read_tabs, write_tabs)).upcast(),
        spin(
            rows,
            strings.history_lines,
            LINES,
            (read_lines, write_lines),
        )
        .upcast(),
    ];
    let questions: [Flag; 3] = [
        (strings.confirm_close, SettingControl::ConfirmClose, |p| {
            [p.confirm_close, true]
        }),
        (strings.confirm_paste, SettingControl::ConfirmPaste, |p| {
            [p.confirm_paste, true]
        }),
        (strings.detect_links, SettingControl::DetectLinks, |p| {
            [p.detect_links, true]
        }),
    ];
    let questions =
        questions.map(|(label, control, read)| switch(rows, label, control, read).upcast());
    let groups = [group(None, &launch), group(None, &questions)];
    page(
        "terminals",
        (strings.terminals, "utilities-terminal-symbolic"),
        &groups,
    )
}

pub(in crate::gnome::prefs) fn read_tabs(p: &Preferences) -> f64 {
    f64::from(p.instance_tabs)
}

pub(in crate::gnome::prefs) fn write_tabs(p: &Preferences, value: f64) -> Preferences {
    p.with(|n| n.instance_tabs = value as u8)
}

pub(in crate::gnome::prefs) fn read_lines(p: &Preferences) -> f64 {
    p.history_lines as f64
}

pub(in crate::gnome::prefs) fn write_lines(p: &Preferences, value: f64) -> Preferences {
    p.with(|n| n.history_lines = value as usize)
}

fn command_row(rows: &Rc<RowSync>, title: &str) -> adw::EntryRow {
    let row = adw::EntryRow::builder()
        .title(title)
        .show_apply_button(true)
        .build();
    let writer = Rc::clone(rows);
    row.connect_apply(move |row| {
        let text = row.text();
        writer.write(|p| p.with_startup_command(&text));
    });
    let shown = row.clone();
    rows.keep(move |p| {
        let command = p.startup_command.as_deref().unwrap_or_default();
        if shown.text() != command {
            shown.set_text(command);
        }
    });
    row
}
