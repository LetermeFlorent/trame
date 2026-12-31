use std::rc::Rc;

use adw::prelude::*;
use trame::locale::Strings;
use trame::log_error;
use trame::preferences::Preferences;
use trame::ui::frame::SettingControl;

use crate::app::explorer::{menu_installed, set_menu};
use crate::gnome::prefs::rows::{Flag, RowSync, switch, toggle};
use crate::gnome::prefs::stats::chips;
use crate::gnome::prefs::{group, page};

pub fn system(rows: &Rc<RowSync>, strings: &'static Strings) -> adw::PreferencesPage {
    let flags: [Flag; 4] = [
        (strings.efficiency_mode, SettingControl::Efficiency, |p| {
            [p.efficiency, true]
        }),
        (
            strings.rest_hidden_tabs,
            SettingControl::RestHiddenTabs,
            |p| [p.rest_hidden_tabs, p.efficiency],
        ),
        (
            strings.program_clipboard,
            SettingControl::ProgramClipboard,
            |p| [p.program_clipboard, true],
        ),
        (
            strings.update_on_start,
            SettingControl::UpdateOnStart,
            |p| [p.update_on_start, true],
        ),
    ];
    let mut list = flags
        .map(|(label, control, read)| switch(rows, label, control, read).upcast())
        .to_vec();
    let menu = toggle(
        rows,
        strings.explorer_menu,
        |_| [menu_installed(), true],
        |p| explorer_flip(p, strings.open_in_trame),
    );
    list.push(menu.upcast());
    let shown = group(Some(strings.stats.shown), &[chips(rows, strings)]);
    let groups = [shown, group(None, &list)];
    page(
        "system",
        (strings.system_section, "computer-symbolic"),
        &groups,
    )
}

pub(in crate::gnome::prefs) fn explorer_flip(p: &Preferences, label: &str) -> Preferences {
    let on = !menu_installed();
    if let Err(error) = set_menu(on, label) {
        log_error!("the right-click menu could not change: {error}");
        return p.clone();
    }
    p.with(|next| next.explorer_menu = on)
}
