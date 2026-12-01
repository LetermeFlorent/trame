use std::sync::Arc;
use std::time::Instant;

use gtk::gdk;
use trame::desk::DeskSetup;
use trame::host::persist::Slot;
use trame::input::Command;
use trame::preferences::{Preferences, SshHost};
use trame::session::SessionId;
use trame::term::Terminal;
use trame::theme::Appearance;
use trame::ui::frame::{KeyNotice, SettingControl, ShortcutsView};
use trame::workspace::WindowSnapshot;

use super::WindowState;
use super::prefs::preference_for;
use crate::gnome::actions::tests::test_state;
use crate::gnome::input::keys::DecodedKey;

#[test]
fn working_mark_stops_on_ai_idle() {
    let mut state = test_state();
    let id = SessionId(1);
    state.desk.workspace.add_instance(None, id);
    state.relayout();
    let mut term = Terminal::new(24, 80, 100);
    term.feed(b"\x1b]133;C\x07");
    assert!(term.screen().program_working());
    let working_now = term.screen().program_working();
    state
        .frame
        .mark_working(&state.desk.workspace, |_| working_now);
    assert!(state.frame.shows_work());
    term.feed(b"\x1b]0;\xe2\x9c\xb3 Claude Code\x07");
    assert!(!term.screen().program_working());
    let idle_now = term.screen().program_working();
    state
        .frame
        .mark_working(&state.desk.workspace, |_| idle_now);
    assert!(!state.frame.shows_work());
}

#[test]
fn settings_toggle_keep_remote_tasks_and_step_font() {
    let mut state = test_state();
    let host = SshHost {
        target: "me@box".into(),
        port: Some(2222),
    };
    assert!(!state.desk.preferences.keep_remote_tasks);
    assert_eq!(
        state.desk.dial_command(SessionId(1), &host),
        "ssh -p 2222 me@box\r"
    );
    state.set_preferences(preference_for(
        &state.desk.preferences,
        SettingControl::KeepRemoteTasks,
    ));
    assert!(state.desk.preferences.keep_remote_tasks);
    let kept = state.desk.dial_command(SessionId(1), &host);
    assert!(kept.starts_with("ssh -p 2222 me@box -t 'tmux new-session -A -s trame-"));
    let before = state.desk.preferences.font_size;
    state.set_preferences(preference_for(
        &state.desk.preferences,
        SettingControl::TextBigger,
    ));
    assert_eq!(state.desk.preferences.font_size, before + 1.0);
}

#[test]
fn grids_take_the_size_a_view_was_given() {
    let mut state = test_state();
    let id = SessionId(1);
    state.desk.workspace.add_instance(None, id);
    state.relayout();
    state.view_grids.insert(id, (12, 34));
    assert_eq!(state.grids().size_of(id), (12, 34));
}

#[test]
fn snapshot_rounds_the_logical_size_and_skips_minimized_or_empty_windows() {
    let mut state = test_state();
    state.window_size = (1181.0, 741.0);
    state.window_scale = 2.0;
    state.maximized = true;
    let expected = WindowSnapshot {
        width: 591,
        height: 371,
        maximized: true,
    };
    assert_eq!(state.snapshot(), Some(expected));
    state.window_size = (0.4, 741.0);
    assert_eq!(state.snapshot(), None);
    state.window_size = (1181.0, 741.0);
    state.set_shown(true, gdk::ToplevelState::SUSPENDED);
    assert_eq!(state.snapshot(), Some(expected));
    state.set_shown(true, gdk::ToplevelState::MINIMIZED);
    assert_eq!(state.snapshot(), None);
}

#[test]
fn minimized_suspended_or_unmapped_window_goes_to_background() {
    let mut state = test_state();
    let now = Instant::now();
    assert!(!state.set_shown(true, gdk::ToplevelState::FOCUSED));
    state.about_to_wait(now);
    assert!(!state.desk.power.hidden());
    assert!(state.set_shown(true, gdk::ToplevelState::MINIMIZED));
    state.about_to_wait(now);
    assert!(state.hidden && state.desk.power.hidden());
    assert!(state.set_shown(false, gdk::ToplevelState::empty()));
    assert!(state.hidden && !state.minimized);
    assert!(!state.set_shown(true, gdk::ToplevelState::SUSPENDED));
    assert!(state.set_shown(true, gdk::ToplevelState::MAXIMIZED));
    state.about_to_wait(now);
    assert!(!state.hidden && !state.desk.power.hidden());
}

#[test]
fn first_metrics_follow_the_window_scale_like_apply_scale() {
    let preferences = Preferences {
        interface_size: 150,
        ..Preferences::default()
    };
    let setup = DeskSetup {
        preferences,
        slot: Slot::new(None, 0),
        notifier: Arc::new(|_| {}),
        appearance: Appearance::Dark,
        icon_dir: None,
    };
    let mut state = WindowState::new(setup, (1180.0, 740.0), 2.0).unwrap();
    assert_eq!(state.metrics.scale, 2.0);
    let first = state.metrics;
    state.apply_scale();
    assert_eq!(state.metrics.scale, first.scale);
}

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
