use trame::locale::Language;
use trame::session::SessionId;
use trame::ui::Hit;
use trame::ui::frame::{EditTarget, MenuEntry, MenuRequest};
use trame::workspace::InstanceId;

use crate::{frame, text_system, workspace};

#[test]
fn the_tab_bar_plus_opens_a_menu_under_it_with_new_tab_and_ssh() {
    let mut text = text_system();
    let workspace = workspace();
    let mut frame = frame(&mut text, &workspace);
    let pane = frame.panes[0].clone();
    let button = pane.strip.new_tab;
    assert_eq!(
        frame.hit(button.center(), false),
        Some(Hit::NewTab(pane.id))
    );
    let entries = MenuEntry::adding(Language::English.strings());
    let request = MenuRequest {
        at: pane.adding_menu_at(),
        entries: &entries,
        chosen: None,
    };
    frame.place_menu(&mut text, &request);
    let menu = frame.menu.as_ref().expect("a menu");
    assert!(menu.rect.y >= button.bottom());
    assert!(menu.rect.x <= button.x && button.x < menu.rect.right());
    let order: Vec<MenuEntry> = menu.rows.iter().map(|row| row.entry).collect();
    assert_eq!(order, [MenuEntry::NewTab, MenuEntry::Ssh]);
    assert_eq!(
        entries.map(|(_, label)| label),
        ["New tab", "SSH connection"]
    );
    assert_eq!(frame.panes[0].strip.tabs.len(), pane.strip.tabs.len());
}

#[test]
fn tab_menus_end_with_splits_and_close_and_instance_menus_with_close() {
    let strings = Language::English.strings();
    let tab = MenuEntry::editing(EditTarget::Tab(SessionId(1)), strings);
    let order: Vec<MenuEntry> = tab.iter().map(|(entry, _)| *entry).collect();
    assert_eq!(
        order,
        [
            MenuEntry::Rename,
            MenuEntry::Color,
            MenuEntry::Folder,
            MenuEntry::Ssh,
            MenuEntry::SplitRight,
            MenuEntry::SplitDown,
            MenuEntry::Close,
        ]
    );
    let labels: Vec<&str> = tab[4..].iter().map(|(_, label)| *label).collect();
    assert_eq!(labels, ["Split right", "Split down", "Close"]);
    let instance = MenuEntry::editing(EditTarget::Instance(InstanceId(1)), strings);
    let order: Vec<MenuEntry> = instance.iter().map(|(entry, _)| *entry).collect();
    assert_eq!(
        order,
        [
            MenuEntry::Rename,
            MenuEntry::Color,
            MenuEntry::Icon,
            MenuEntry::Folder,
            MenuEntry::Ssh,
            MenuEntry::Close,
        ]
    );
}
