use adw::prelude::*;
use gtk::gio;
use trame::desk::Desk;
use trame::files::{home_dir, short_path};
use trame::input::{ACTIONS, Command};
use trame::locale::Strings;

use super::Shell;
use crate::gnome::sidebar::Notice;

const TITLE_GAP: i32 = 8;
const MENU_ICON: &str = "open-menu-symbolic";
const SIDEBAR_ICON: &str = "sidebar-show-symbolic";

impl Shell {
    pub(super) fn label(&self, strings: &'static Strings) {
        self.strings.set(strings);
        self.finder.label(strings);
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
        if self.title.text() != name {
            self.title.set_text(&name);
            window.set_title(Some(&name));
        }
        if self.folder.text() != folder {
            self.folder.set_text(&folder);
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
    windows.append(command_label(strings, Command::Find), Some("win.find"));
    let app = gio::Menu::new();
    app.append(Some(strings.settings), Some("app.preferences"));
    app.append(Some(strings.keys.tab), Some("app.shortcuts"));
    app.append(Some(strings.about), Some("app.about"));
    let menu = gio::Menu::new();
    menu.append_section(None, &windows);
    menu.append_section(None, &app);
    menu
}

pub(super) struct Header {
    pub bar: adw::HeaderBar,
    pub title: gtk::Label,
    pub folder: gtk::Label,
    pub toggle: gtk::ToggleButton,
    pub menu: gtk::MenuButton,
    pub notice: Notice,
}

pub(super) fn header_bar() -> Header {
    let ellipsize = |mode| gtk::Label::builder().ellipsize(mode).build();
    let title = ellipsize(gtk::pango::EllipsizeMode::End);
    title.add_css_class("heading");
    let folder = ellipsize(gtk::pango::EllipsizeMode::Start);
    folder.add_css_class("dim-label");
    let words = gtk::Box::new(gtk::Orientation::Horizontal, TITLE_GAP);
    words.append(&title);
    words.append(&folder);
    let menu = gtk::MenuButton::builder()
        .icon_name(MENU_ICON)
        .primary(true)
        .valign(gtk::Align::Center)
        .build();
    let toggle = gtk::ToggleButton::builder()
        .icon_name(SIDEBAR_ICON)
        .valign(gtk::Align::Center)
        .build();
    let bar = adw::HeaderBar::new();
    bar.set_title_widget(Some(&words));
    bar.pack_start(&toggle);
    bar.pack_end(&menu);
    let notice = Notice::icon();
    bar.pack_end(&notice.button);
    Header {
        bar,
        title,
        folder,
        toggle,
        menu,
        notice,
    }
}
