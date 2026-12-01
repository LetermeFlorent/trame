use gtk::gdk;
use trame::input::Command;
use trame::ui::frame::{KeyNotice, ShortcutsView};

use crate::gnome::actions::tests::test_state;
use crate::gnome::input::keys::DecodedKey;
use crate::gnome::state::WindowState;

fn capture(state: &mut WindowState, keyval: gdk::Key, keycode: u32, mask: gdk::ModifierType) {
    let decoded = DecodedKey::from_gdk(keyval, keycode, mask).unwrap();
    state.modifiers = decoded.modifiers;
    let is_esc = decoded.is_escape();
    state.capture_shortcut(decoded.shortcut_input(), is_esc);
}

fn capturing(action: usize) -> Option<ShortcutsView> {
    Some(ShortcutsView {
        action: Some(action),
        capturing: true,
        ..ShortcutsView::default()
    })
}

#[test]
fn capture_shortcut_stops_on_escape_typing_and_taken_keys() {
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    let mut state = test_state();
    state.keys = capturing(1);
    capture(&mut state, gdk::Key::Escape, 9, gdk::ModifierType::empty());
    assert_eq!(
        state.keys,
        Some(ShortcutsView {
            action: Some(1),
            ..ShortcutsView::default()
        })
    );
    state.keys = capturing(1);
    capture(&mut state, gdk::Key::a, 38, gdk::ModifierType::empty());
    assert_eq!(state.keys.unwrap().notice, Some(KeyNotice::Typing));
    state.keys = capturing(1);
    capture(&mut state, gdk::Key::T, 28, ctrl_shift);
    assert_eq!(state.keys.unwrap().notice, Some(KeyNotice::Taken(0)));
}

#[test]
fn capture_shortcut_adds_a_free_combo_to_the_action() {
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    let mut state = test_state();
    state.keys = capturing(1);
    capture(&mut state, gdk::Key::F5, 71, ctrl_shift);
    assert!(!state.keys.unwrap().capturing);
    let decoded = DecodedKey::from_gdk(gdk::Key::F5, 71, ctrl_shift).unwrap();
    let command = state.keymap().command_for(decoded.shortcut_input());
    assert_eq!(command, Some(Command::CloseTab));
}
