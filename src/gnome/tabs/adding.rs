use std::rc::Rc;

use adw::prelude::*;
use trame::input::Command;
use trame::workspace::PaneId;

use crate::gnome::actions::pane_menu;
use crate::gnome::shell::command_label;
use crate::gnome::window::WindowCtx;

const NEW_TAB_ICON: &str = "tab-new-symbolic";
const SPLIT_ICON: &str = "view-dual-symbolic";

pub fn buttons(ctx: &Rc<WindowCtx>, pane: PaneId) -> gtk::Box {
    let strings = ctx.state.borrow().desk.strings;
    let target = pane.0.to_variant();
    let new_tab = adw::SplitButton::builder()
        .icon_name(NEW_TAB_ICON)
        .menu_model(&pane_menu(strings, pane))
        .action_name("win.pane-new-tab")
        .action_target(&target)
        .build();
    new_tab.set_tooltip_text(Some(strings.new_tab));
    new_tab.add_css_class("flat");
    let split = gtk::Button::builder()
        .icon_name(SPLIT_ICON)
        .action_name("win.pane-split-right")
        .action_target(&target)
        .build();
    split.set_tooltip_text(command_label(strings, Command::SplitRight));
    split.add_css_class("flat");
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    actions.append(&new_tab);
    actions.append(&split);
    actions
}
