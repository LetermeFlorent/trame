use std::rc::Rc;

use adw::prelude::*;
use trame::locale::Strings;
use trame::ui::frame::SettingControl;

use super::explorer_flip;
use crate::app::explorer::menu_installed;
use crate::gnome::prefs::rows::{Flag, RowSync, switch, toggle};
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
    let list = flags.map(|(label, control, read)| switch(rows, label, control, read).upcast());
    let menu = toggle(
        rows,
        strings.explorer_menu,
        |_| [menu_installed(), true],
        |p| explorer_flip(p, strings.open_in_trame),
    );
    let groups = [group(None, &list), group(None, &[menu.upcast()])];
    page(
        "system",
        (strings.system_section, "computer-symbolic"),
        &groups,
    )
}
