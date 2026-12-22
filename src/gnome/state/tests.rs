mod shortcuts;

use std::time::Instant;

use gtk::gdk;
use trame::desk::Placement;
use trame::preferences::{Preferences, SshHost};
use trame::session::SessionId;
use trame::term::Terminal;
use trame::theme::Appearance;
use trame::ui::frame::SettingControl;
use trame::workspace::{TabSnapshot, WindowSnapshot, Workspace};

use super::prefs::preference_for;
use crate::gnome::actions::tests::{test_state, test_state_with};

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
    let mut state = test_state_with(preferences, 2.0);
    assert_eq!(state.metrics.scale, 2.0);
    let first = state.metrics;
    state.apply_scale();
    assert_eq!(state.metrics.scale, first.scale);
}

#[test]
fn restoring_nothing_keeps_the_fresh_workspace() {
    let mut state = test_state();
    let before = state.desk.workspace.instances.len();
    assert!(!state.restore_session(None));
    assert_eq!(state.desk.workspace.instances.len(), before);
}

#[test]
fn appearance_change_swaps_the_theme_once() {
    let mut state = test_state();
    assert_eq!(state.desk.theme.appearance, Appearance::Dark);
    state.set_appearance(Appearance::Light);
    assert_eq!(state.desk.theme.appearance, Appearance::Light);
    state.set_appearance(Appearance::Light);
    assert_eq!(state.desk.theme.appearance, Appearance::Light);
}

#[test]
fn a_hidden_tab_starts_in_its_own_folder_when_first_shown() {
    let folders = [std::env::temp_dir(), std::path::PathBuf::from("/")];
    let mut workspace = Workspace::default();
    workspace.add_tab(SessionId(1));
    workspace.add_tab(SessionId(2));
    let snapshot = workspace.snapshot(Preferences::default(), &|id| TabSnapshot {
        cwd: folders.get(id.0 as usize - 1).cloned(),
        ..TabSnapshot::default()
    });
    let mut state = test_state();
    assert!(state.restore_session(Some(&snapshot)));
    let tabs = state.desk.workspace.tabs();
    assert_eq!(tabs.len(), folders.len());
    for (tab, folder) in tabs.into_iter().zip(folders) {
        state.desk.workspace.activate_tab(tab);
        state.relayout();
        assert!(!state.desk.sessions.is_waiting(tab));
        assert!(state.desk.sessions.get(tab).is_some());
        assert_eq!(state.desk.sessions.cwd(tab), Some(folder));
    }
}

#[test]
fn the_window_wakes_when_a_silent_program_stops_looking_busy() {
    let mut state = test_state();
    let effects = state.desk.open(Placement::Tab);
    state.apply(effects);
    let tab = state.desk.workspace.active_tab().unwrap();
    let session = state.desk.sessions.get(tab).unwrap();
    session.terminal().feed(b"\x1b]133;C\x07");
    let now = Instant::now();
    let end = session.terminal().screen().program_working_until(now);
    let wake = state.about_to_wait(now);
    assert!(end.is_some());
    assert!(wake.is_some_and(|wake| Some(wake) <= end));
}
