use gtk::gdk;
use gtk::subclass::prelude::*;

use super::motion::{CURSOR_TEXT, refresh_hover};
use super::pointer::apply_cursor;
use crate::gnome::view::TermView;

pub fn sync_key_mods(view: &TermView, keyval: gdk::Key, state: gdk::ModifierType, down: bool) {
    let mut cur = view.imp().pointer.get();
    let is_ctrl = matches!(keyval, gdk::Key::Control_L | gdk::Key::Control_R);
    let is_shift = matches!(keyval, gdk::Key::Shift_L | gdk::Key::Shift_R);
    let is_alt = matches!(keyval, gdk::Key::Alt_L | gdk::Key::Alt_R);
    cur.ctrl = if is_ctrl {
        down
    } else {
        state.contains(gdk::ModifierType::CONTROL_MASK)
    };
    cur.shift = if is_shift {
        down
    } else {
        state.contains(gdk::ModifierType::SHIFT_MASK)
    };
    cur.alt = if is_alt {
        down
    } else {
        state.contains(gdk::ModifierType::ALT_MASK)
    };
    view.imp().pointer.set(cur);
    refresh_hover(view);
}

pub fn clear_mods(view: &TermView) {
    let mut cur = view.imp().pointer.get();
    cur.ctrl = false;
    cur.shift = false;
    cur.alt = false;
    view.imp().pointer.set(cur);
    apply_cursor(view, CURSOR_TEXT);
}
