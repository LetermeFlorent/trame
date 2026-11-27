use std::ptr;

use trame::display::PanelSide;
use trame::locale::LanguageChoice;

use super::display::{
    read_interface, read_language, read_side, write_interface, write_language, write_side,
};
use super::general::{read_lines, read_tabs, write_lines, write_tabs};
use super::instances::{NumberingFlag, numbering_state};
use crate::gnome::actions::tests::test_state;
use crate::gnome::state::prefs::preference_for;
use trame::ui::frame::SettingControl;

#[test]
fn combo_rows_round_trip_every_choice() {
    let prefs = test_state().desk.preferences;
    for (index, language) in LanguageChoice::ALL.iter().enumerate() {
        let next = write_language(&prefs, index as u32);
        assert_eq!(next.language, *language);
        assert_eq!(read_language(&next), index as u32);
    }
    for (index, side) in PanelSide::ALL.iter().enumerate() {
        let next = write_side(&prefs, index as u32);
        assert_eq!(next.panel_side, *side);
        assert_eq!(read_side(&next), index as u32);
    }
    assert_eq!(write_side(&prefs, 9).panel_side, prefs.panel_side);
}

#[test]
fn language_write_relabels_the_desk() {
    let mut state = test_state();
    let before = state.desk.strings;
    let other = LanguageChoice::ALL
        .iter()
        .position(|l| *l != state.desk.preferences.language)
        .unwrap();
    state.set_preferences(write_language(&state.desk.preferences, other as u32));
    assert!(!ptr::eq(before, state.desk.strings));
}

#[test]
fn spin_rows_round_trip_tabs_and_history_lines() {
    let prefs = test_state().desk.preferences;
    let tabs = write_tabs(&prefs, 3.0);
    assert_eq!(tabs.instance_tabs, 3);
    assert_eq!(read_tabs(&tabs), 3.0);
    let lines = write_lines(&prefs, 5000.0);
    assert_eq!(lines.history_lines, 5000);
    assert_eq!(read_lines(&lines), 5000.0);
}

#[test]
fn numbering_rows_are_greyed_out_while_numbers_are_hidden() {
    let mut prefs = test_state().desk.preferences;
    prefs.numbering.shown = false;
    prefs.numbering.on_close = true;
    let shown: NumberingFlag = |n| &mut n.shown;
    let on_close: NumberingFlag = |n| &mut n.on_close;
    assert_eq!(numbering_state(&prefs, shown, true), [false, true]);
    assert_eq!(numbering_state(&prefs, on_close, false), [true, false]);
}

#[test]
fn interface_size_row_steps_and_clamps() {
    let prefs = test_state().desk.preferences;
    let bigger = write_interface(&prefs, read_interface(&prefs) + 10.0);
    assert_eq!(read_interface(&bigger), read_interface(&prefs) + 10.0);
    assert_eq!(write_interface(&prefs, 5000.0).interface_size, 150);
    assert_eq!(write_interface(&prefs, 0.0).interface_size, 80);
}

#[test]
fn notify_waiting_control_flips_the_flag() {
    let prefs = test_state().desk.preferences;
    let next = preference_for(&prefs, SettingControl::NotifyWaiting);
    assert_eq!(next.notify_waiting, !prefs.notify_waiting);
}
