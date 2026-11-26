use std::mem::discriminant;

use gtk::{gio, glib};
use trame::locale::Strings;
use trame::ui::frame::MenuEntry;
use trame::workspace::{InstanceId, PaneId};

use super::targets::{Act, INSTANCE_ACTS, PANE_ACTS, TAB_ACTS};
use crate::gnome::shell::command_label;

pub fn instance_menu(strings: &'static Strings, id: InstanceId) -> gio::Menu {
    build(&INSTANCE_ACTS, strings, Some(&glib::Variant::from(id.0)))
}

pub fn tab_menu(strings: &'static Strings) -> gio::Menu {
    build(&TAB_ACTS, strings, None)
}

pub fn pane_menu(strings: &'static Strings, pane: PaneId) -> gio::Menu {
    let menu = gio::Menu::new();
    let target = glib::Variant::from(pane.0);
    let labels = [strings.new_tab, strings.new_ssh_connection];
    for (&(name, _), label) in PANE_ACTS.iter().zip(labels) {
        menu.append_item(&item(label, name, Some(&target)));
    }
    menu
}

fn build(
    acts: &[(&str, Act)],
    strings: &'static Strings,
    target: Option<&glib::Variant>,
) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    let mut kind = None;
    for &(name, act) in acts {
        let current = Some(discriminant(&act));
        if kind.is_some() && kind != current {
            menu.append_section(None, &section);
            section = gio::Menu::new();
        }
        kind = current;
        section.append_item(&item(label(strings, act), name, target));
    }
    menu.append_section(None, &section);
    menu
}

fn item(label: &str, name: &str, target: Option<&glib::Variant>) -> gio::MenuItem {
    let item = gio::MenuItem::new(Some(label), None);
    item.set_action_and_target_value(Some(&format!("win.{name}")), target);
    item
}

pub fn label(strings: &'static Strings, act: Act) -> &'static str {
    match act {
        Act::Edit(MenuEntry::Rename) => strings.rename,
        Act::Edit(MenuEntry::Color) => strings.change_color,
        Act::Edit(MenuEntry::Icon) => strings.change_icon,
        Act::Edit(MenuEntry::Folder) => strings.change_folder,
        Act::Edit(MenuEntry::Ssh) => strings.ssh_connection,
        Act::Edit(MenuEntry::NewTab) => strings.new_tab,
        Act::Run(command) => command_label(strings, command).unwrap_or_default(),
        Act::Close => strings.close,
    }
}
