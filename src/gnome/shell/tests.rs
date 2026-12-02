use adw::prelude::*;
use trame::input::ACTIONS;
use trame::locale::Language;
use trame::ui::{SidebarMode, UiMetrics};

use super::header::{command_label, primary_menu};
use super::notices::sentence;
use super::wire::resize;
use crate::gnome::actions::tests::test_state;

fn actions_of(section: &gtk::gio::MenuModel) -> Vec<String> {
    (0..section.n_items())
        .filter_map(|i| section.item_attribute_value(i, "action", None))
        .filter_map(|v| v.get::<String>())
        .collect()
}

#[test]
fn primary_menu_follows_gnome_order() {
    let menu = primary_menu(Language::English.strings());
    let sections: Vec<Vec<String>> = (0..menu.n_items())
        .filter_map(|i| menu.item_link(i, "section"))
        .map(|s| actions_of(&s))
        .collect();
    let expected = [
        vec!["app.new-window"],
        vec!["app.preferences", "app.shortcuts", "app.about"],
    ];
    assert_eq!(sections, expected);
}

#[test]
fn sentence_capitalises_only_the_first_letter() {
    assert_eq!(sentence("éditer la connexion"), "Éditer la connexion");
    assert_eq!(sentence(""), "");
}

#[test]
fn command_label_names_every_action() {
    let strings = Language::English.strings();
    for (index, command) in ACTIONS.iter().enumerate() {
        assert_eq!(
            command_label(strings, *command),
            Some(strings.keys.actions[index])
        );
    }
}

#[test]
fn edge_drag_keeps_a_width_or_folds_to_the_rail() {
    let mut state = test_state();
    let wide = UiMetrics::SIDEBAR_WIDTH;
    resize(&mut state, wide, None);
    assert_eq!(state.desk.workspace.sidebar, SidebarMode::Open);
    assert_eq!(state.desk.workspace.sidebar_width, Some(wide));
    let folded = UiMetrics::SIDEBAR_COLLAPSE_WIDTH / 2.0;
    resize(&mut state, folded, Some(wide));
    assert_eq!(state.desk.workspace.sidebar, SidebarMode::Rail);
    assert_eq!(state.desk.workspace.sidebar_width, Some(wide));
}
