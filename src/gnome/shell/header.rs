use adw::prelude::*;
use gtk::gio;
use trame::desk::Desk;
use trame::files::{home_dir, short_path};
use trame::input::{ACTIONS, Command};
use trame::locale::Strings;

use super::Shell;

pub(super) const MENU_ICON: &str = "open-menu-symbolic";

impl Shell {
    pub(super) fn label(&self, strings: &'static Strings) {
        self.strings.set(strings);
        self.menu.set_menu_model(Some(&primary_menu(strings)));
        let named = |command| command_label(strings, command);
        self.toggle.set_tooltip_text(named(Command::ToggleSidebar));
        self.sidebar
            .add
            .set_tooltip_text(named(Command::NewInstance));
    }

    pub(super) fn sync_title(&self, window: &adw::ApplicationWindow, desk: &Desk) {
        let name = desk
            .workspace
            .active_instance()
            .map(|i| i.shown_name(desk.strings.instance_name).into_owned())
            .unwrap_or_default();
        let folder = desk
            .active_folder()
            .map(|f| short_path(&f, home_dir().as_deref()))
            .unwrap_or_default();
        if self.title.title() != name {
            self.title.set_title(&name);
            window.set_title(Some(&name));
        }
        if self.title.subtitle() != folder {
            self.title.set_subtitle(&folder);
        }
    }
}

pub fn command_label(strings: &Strings, command: Command) -> Option<&'static str> {
    let index = ACTIONS.iter().position(|c| *c == command)?;
    strings.keys.actions.get(index).copied()
}

pub fn primary_menu(strings: &Strings) -> gio::Menu {
    let windows = gio::Menu::new();
    windows.append(Some(strings.new_window), Some("app.new-window"));
    let app = gio::Menu::new();
    app.append(Some(strings.settings), Some("app.preferences"));
    app.append(Some(strings.keys.tab), Some("app.shortcuts"));
    app.append(Some(strings.about), Some("app.about"));
    let menu = gio::Menu::new();
    menu.append_section(None, &windows);
    menu.append_section(None, &app);
    menu
}
