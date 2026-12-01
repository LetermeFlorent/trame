use std::path::Path;

use gtk::gdk;
use trame::desk::{Closing, Grids, Placement};
use trame::display::Platform;
use trame::geometry::Point;
use trame::input::{ACTIONS, Command, Keymap, Overrides, Pressed, asks_before_pasting, pressed};
use trame::session::SessionId;
use trame::term::{Modes, SelectionKind, Terminal};
use trame::ui::{Hit, Motion};
use trame::workspace::PaneId;
use winit::keyboard::ModifiersState;

use super::file_drop::{DropOutcome, apply_file_drop, drop_target, dropped_text};
use super::keys::{DecodedKey, takes_key};
use super::scroll::{clamped_cell, scroll_history, scroll_lines, wheel_packets};
use super::{CaptureOutcome, accel_of, handle_capture_key, run_shortcut};
use crate::gnome::actions::tests::test_state;

#[test]
fn gdk_keys_map_shortcuts_azerty_digits_and_copy_guard() {
    let keymap = Keymap::new(Platform::Linux, &Overrides::default());
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    let new_tab = DecodedKey::from_gdk(gdk::Key::T, 28, ctrl_shift).unwrap();
    assert_eq!(
        keymap.command_for(new_tab.shortcut_input()),
        Some(Command::NewTab)
    );
    let azerty_zero =
        DecodedKey::from_gdk(gdk::Key::agrave, 19, gdk::ModifierType::CONTROL_MASK).unwrap();
    assert_eq!(
        keymap.command_for(azerty_zero.shortcut_input()),
        Some(Command::FontReset)
    );
    let shift_only =
        DecodedKey::from_gdk(gdk::Key::Shift_L, 50, gdk::ModifierType::SHIFT_MASK).unwrap();
    assert_eq!(
        pressed(shift_only.shortcut_input(), Platform::Linux),
        Pressed::Modifier
    );
    let mut term = Terminal::new(4, 20, 100);
    term.feed(b"hello world");
    assert!(!takes_key(Command::Copy, ModifiersState::CONTROL, &term));
    term.screen_mut().start_selection(SelectionKind::Line, 0, 0);
    assert!(takes_key(Command::Copy, ModifiersState::CONTROL, &term));
}

#[test]
fn drop_and_paste_honor_modals_and_confirm_paste() {
    let pane = PaneId(1);
    assert_eq!(
        drop_target(Some(Hit::Terminal(pane)), true),
        DropOutcome::Ignored
    );
    assert_eq!(
        drop_target(Some(Hit::Terminal(pane)), false),
        DropOutcome::Pane(pane)
    );
    let mut desk = test_state().desk;
    assert!(asks_before_pasting("first\nsecond\n", Modes::default()));
    let _ = desk.open_at(Placement::Instance, None);
    desk.start_queued(&Grids::default());
    let _ = desk.paste("first\nsecond\n".into());
    assert!(matches!(desk.closing, Some(Closing::Paste(_))));
}

#[test]
fn keymap_combos_become_gdk_accels() {
    let keymap = Keymap::new(Platform::Linux, &Overrides::default());
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    assert_eq!(
        accel_of(&keymap.keys(0)[0]),
        Some((gdk::Key::t, ctrl_shift))
    );
    let page_up = (gdk::Key::Page_Up, gdk::ModifierType::SHIFT_MASK);
    assert_eq!(accel_of(&keymap.keys(19)[0]), Some(page_up));
    let all = (0..ACTIONS.len()).flat_map(|action| keymap.keys(action));
    assert!(all.into_iter().all(|combo| accel_of(&combo).is_some()));
}

#[test]
fn capture_keys_close_the_picture_and_route_copy_and_paste() {
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    let escape = DecodedKey::from_gdk(gdk::Key::Escape, 9, gdk::ModifierType::empty()).unwrap();
    let letter = DecodedKey::from_gdk(gdk::Key::a, 38, gdk::ModifierType::empty()).unwrap();
    let copy = DecodedKey::from_gdk(gdk::Key::C, 54, ctrl_shift).unwrap();
    let paste = DecodedKey::from_gdk(gdk::Key::V, 55, ctrl_shift).unwrap();
    let mut state = test_state();
    state.picture_open = true;
    assert_eq!(
        handle_capture_key(&mut state, false, &escape),
        CaptureOutcome::ClosePicture
    );
    assert_eq!(
        handle_capture_key(&mut state, false, &letter),
        CaptureOutcome::Consumed
    );
    state.picture_open = false;
    assert_eq!(
        handle_capture_key(&mut state, false, &letter),
        CaptureOutcome::Pass
    );
    assert_eq!(
        handle_capture_key(&mut state, false, &copy),
        CaptureOutcome::Copy
    );
    assert_eq!(
        handle_capture_key(&mut state, false, &paste),
        CaptureOutcome::Paste
    );
    assert_eq!(
        run_shortcut(&mut state, false, Command::ScrollTop),
        CaptureOutcome::Consumed
    );
}

#[test]
fn scroll_history_moves_the_display_and_wheel_keeps_fractions() {
    let mut term = Terminal::new(4, 20, 100);
    term.feed("line\r\n".repeat(20).as_bytes());
    let mut motion = Motion::default();
    scroll_history(&mut motion, SessionId(1), term.screen_mut(), 2, false);
    assert_eq!(term.screen().grid().display_offset(), 2);
    let mut state = test_state();
    let at = (SessionId(1), Point { x: 0.0, y: 0.0 });
    scroll_lines(&mut state, -0.1, false, at);
    assert!((state.wheel - 0.3).abs() < f32::EPSILON);
    state.picture_open = true;
    scroll_lines(&mut state, -0.1, false, at);
    assert!((state.wheel - 0.3).abs() < f32::EPSILON);
}

#[test]
fn dropped_paths_skip_empty_and_control_text() {
    let paths = [Path::new("/tmp/a b"), Path::new(""), Path::new("bad\nname")];
    assert_eq!(dropped_text(paths), "/tmp/a b ");
    let mut state = test_state();
    assert!(!apply_file_drop(&mut state, None, &[Path::new("")]));
    state.picture_open = true;
    assert!(!apply_file_drop(&mut state, None, &[Path::new("/tmp")]));
    state.picture_open = false;
    assert!(apply_file_drop(&mut state, None, &[Path::new("/tmp")]));
}

#[test]
fn wheel_cells_clamp_to_the_grid_from_logical_points() {
    let cell = (10.0, 20.0);
    assert_eq!(clamped_cell((25.0, 41.0), cell, (24, 80)), Some((2, 2)));
    assert_eq!(clamped_cell((-6.0, -7.0), cell, (24, 80)), Some((0, 0)));
    assert_eq!(
        clamped_cell((5000.0, 900.0), cell, (24, 80)),
        Some((23, 79))
    );
    assert_eq!(clamped_cell((5.0, 5.0), cell, (0, 80)), None);
    let state = test_state();
    let mut sgr = Modes::MOUSE_CLICK;
    sgr.insert(Modes::MOUSE_SGR);
    assert_eq!(
        wheel_packets(&state, 2, (3, 7), sgr),
        b"\x1b[<64;8;4M".repeat(2)
    );
}
