use std::sync::Arc;

use trame::desk::DeskSetup;
use trame::host::persist::Slot;
use trame::preferences::{Preferences, SshHost};
use trame::session::SessionId;
use trame::term::Terminal;
use trame::theme::Appearance;
use trame::ui::frame::SettingControl;

use super::WindowState;
use super::prefs::preference_for;

fn test_state() -> WindowState {
    let setup = DeskSetup {
        preferences: Preferences::default(),
        slot: Slot::new(None, 0),
        notifier: Arc::new(|_| {}),
        appearance: Appearance::Dark,
        icon_dir: None,
    };
    WindowState::new(setup, (1180.0, 740.0), 1.0).unwrap()
}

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
