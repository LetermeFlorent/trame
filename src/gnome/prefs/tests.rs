use std::path::Path;
use std::ptr;

use trame::display::{Density, PanelSide};
use trame::locale::LanguageChoice;
use trame::preferences::{ConnectForm, HostEntry};

use super::density::density_css;
use super::display::system::explorer_flip;
use super::display::{
    read_density, read_interface, read_language, read_side, write_density, write_interface,
    write_language, write_side,
};
use super::general::folder_hint;
use super::general::terminals::{read_lines, read_tabs, write_lines, write_tabs};
use super::hosts::{form_of, texts_of};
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
        .position(|l| !ptr::eq(l.resolve().strings(), before))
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

#[test]
fn density_row_round_trips_and_spacious_adds_room() {
    let prefs = test_state().desk.preferences;
    for (index, density) in Density::ALL.iter().enumerate() {
        let next = write_density(&prefs, index as u32);
        assert_eq!(next.density, *density);
        assert_eq!(read_density(&next), index as u32);
    }
    let [compact, spacious] = Density::ALL.map(|density| density_css(density, &[1.0]));
    assert!(compact.contains("tabbar tab { min-height: 28px;"));
    assert!(spacious.contains("tabbar tab { min-height: 36px;"));
    assert!(!compact.contains('$') && !spacious.contains('$'));
}

#[test]
fn folder_row_suggests_the_current_folder_until_one_is_chosen() {
    let (chosen, current) = (Path::new("/srv/chosen"), Path::new("/srv/here"));
    let picked = Some(("/srv/chosen".to_owned(), false));
    assert_eq!(folder_hint(Some(chosen), Some(current)), picked);
    let suggested = Some(("/srv/here".to_owned(), true));
    assert_eq!(folder_hint(None, Some(current)), suggested);
    assert_eq!(folder_hint(None, None), None);
}

#[test]
fn edited_host_refills_every_row_with_its_password() {
    let host = form_of(["box", "me", "2222", ""]).form.host().unwrap();
    let form = ConnectForm::filled(&HostEntry::of(&host), Some("pw"));
    assert_eq!(texts_of(&form), ["box", "me", "2222", "pw"]);
}

#[test]
fn explorer_switch_adds_and_removes_the_folder_entry() {
    let data = std::env::temp_dir().join(format!("trame-prefs-menu-{}", std::process::id()));
    unsafe { std::env::set_var("XDG_DATA_HOME", &data) };
    let entry = data.join("applications/io.github.LetermeFlorent.Trame.desktop");
    let prefs = test_state().desk.preferences;
    let on = explorer_flip(&prefs, "Open in trame");
    assert!(on.explorer_menu && entry.exists());
    let off = explorer_flip(&on, "Open in trame");
    assert!(!off.explorer_menu && !entry.exists());
    std::fs::remove_dir_all(&data).unwrap();
}
