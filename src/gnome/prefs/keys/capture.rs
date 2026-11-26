use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::display::Platform;
use trame::input::Keymap;
use trame::locale::Strings;
use trame::preferences::Preferences;
use trame::ui::frame::{KeyNotice, ShortcutsView};
use winit::keyboard::{Key, NamedKey};

use super::super::rows::RowSync;
use crate::gnome::input::keys::DecodedKey;

const CAPTURE_WIDTH: i32 = 420;

pub fn open(rows: &Rc<RowSync>, strings: &'static Strings, action: usize) {
    let Some(ctx) = rows.ctx.upgrade() else {
        return;
    };
    ctx.state.borrow_mut().keys = Some(ShortcutsView {
        action: Some(action),
        capturing: true,
        ..ShortcutsView::default()
    });
    let status = adw::StatusPage::builder()
        .icon_name(super::ICON)
        .title(strings.keys.press_keys)
        .description(strings.keys.actions[action])
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&status));
    let dialog = adw::Dialog::builder()
        .title(strings.keys.add_key)
        .content_width(CAPTURE_WIDTH)
        .child(&view)
        .build();
    dialog.add_controller(listener(rows, strings, action, (&dialog, &status)));
    let ended = Rc::downgrade(rows);
    dialog.connect_closed(move |_| {
        if let Some(ctx) = ended.upgrade().and_then(|r| r.ctx.upgrade()) {
            ctx.state.borrow_mut().keys = None;
        }
    });
    dialog.present(Some(&ctx.window));
}

fn listener(
    rows: &Rc<RowSync>,
    strings: &'static Strings,
    action: usize,
    (dialog, status): (&adw::Dialog, &adw::StatusPage),
) -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (later, dialog, status) = (Rc::downgrade(rows), dialog.clone(), status.clone());
    keys.connect_key_pressed(move |_, keyval, keycode, mask| {
        let decoded = DecodedKey::from_gdk(keyval, keycode, mask);
        let (Some(rows), Some(decoded)) = (later.upgrade(), decoded) else {
            return glib::Propagation::Proceed;
        };
        match take(&rows, action, &decoded) {
            Some(view) if !view.capturing => {
                dialog.close();
            }
            Some(ShortcutsView {
                notice: Some(notice),
                ..
            }) => status.set_description(Some(&notice_text(strings, notice))),
            _ => {}
        }
        glib::Propagation::Stop
    });
    keys
}

fn take(rows: &RowSync, action: usize, decoded: &DecodedKey) -> Option<ShortcutsView> {
    let ctx = rows.ctx.upgrade()?;
    let clear = decoded.key == Key::Named(NamedKey::Backspace) && decoded.modifiers.is_empty();
    let view = {
        let mut s = ctx.state.borrow_mut();
        if clear {
            let platform = s.metrics.platform;
            let shortcuts = &s.desk.preferences.shortcuts;
            let next = shortcuts.with_keys(action, Vec::new(), platform);
            s.set_shortcuts(next);
            s.keys = None;
        } else {
            s.modifiers = decoded.modifiers;
            s.capture_shortcut(decoded.shortcut_input(), decoded.is_escape());
        }
        s.keys.unwrap_or_default()
    };
    rows.settle(&ctx);
    Some(view)
}

pub(super) fn notice_text(strings: &Strings, notice: KeyNotice) -> String {
    match notice {
        KeyNotice::Taken(owner) => {
            let name = strings.keys.actions.get(owner).copied().unwrap_or_default();
            strings.keys.taken_by.replace("{action}", name)
        }
        KeyNotice::Typing => strings.keys.typing.to_string(),
        KeyNotice::Unsupported => strings.keys.unsupported.to_string(),
    }
}

pub(super) fn without(
    p: &Preferences,
    platform: Platform,
    action: usize,
    index: usize,
) -> Preferences {
    let mut keys = Keymap::new(platform, &p.shortcuts).keys(action);
    if index < keys.len() {
        keys.remove(index);
    }
    p.with(|n| n.shortcuts = n.shortcuts.with_keys(action, keys, platform))
}
