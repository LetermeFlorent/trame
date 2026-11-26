use std::ptr;

use trame::display::PanelSide;
use trame::locale::LanguageChoice;

use super::display::{read_language, read_side, write_language, write_side};
use crate::gnome::actions::tests::test_state;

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
