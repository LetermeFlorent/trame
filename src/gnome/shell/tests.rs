use adw::prelude::*;
use trame::display::Density;
use trame::host::update::UpdateStatus;
use trame::input::ACTIONS;
use trame::locale::Language;
use trame::ui::{SidebarMode, UiMetrics};

use super::edge::resize;
use super::header::{command_label, header_bar, primary_menu};
use super::notices::{progress, sentence};
use super::scaled::{inner, outer, surface_css};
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

#[test]
fn update_progress_names_each_step_and_hides_otherwise() {
    let downloading = UpdateStatus::Downloading {
        version: "1.2.3".into(),
        percent: 42,
    };
    let installing = UpdateStatus::Installing("1.2.3".into());
    let shown = |status| progress(&status, Language::English.strings());
    assert_eq!(
        shown(UpdateStatus::Checking).as_deref(),
        Some("Checking for updates")
    );
    assert_eq!(
        shown(downloading).as_deref(),
        Some("Downloading version 1.2.3 42%")
    );
    assert_eq!(
        shown(installing).as_deref(),
        Some("Installing version 1.2.3")
    );
    assert_eq!(shown(UpdateStatus::Done), None);
    assert_eq!(shown(UpdateStatus::Failed), None);
}

#[test]
fn surfaces_outside_the_window_content_follow_the_scale() {
    assert_eq!(surface_css(1.0, 11.0), "");
    let css = surface_css(1.5, 11.0);
    assert!(css.contains("font-size: 16.50pt"), "{css}");
    assert!(css.contains("-gtk-icon-size: 24px"), "{css}");
    assert!(surface_css(0.8, 11.0).contains("font-size: 8.80pt"));
}

#[test]
fn child_space_shrinks_by_the_scale_and_covers_the_whole_box() {
    assert_eq!(inner(1500, 1.5), 1000);
    assert_eq!(outer(1000, 1.5), 1500);
    assert_eq!(inner(801, 0.8), 1002);
    assert!(outer(inner(801, 0.8), 0.8) >= 801);
}

#[test]
fn header_buttons_stay_square_in_a_taller_bar() {
    crate::gnome::actions::tests::with_gtk(|| {
        for density in [Density::Compact, Density::Spacious] {
            crate::gnome::prefs::density::apply(density);
            let header = header_bar();
            let split = adw::OverlaySplitView::new();
            split.set_content(Some(&header.bar));
            split.measure(gtk::Orientation::Horizontal, -1);
            split.allocate(900, 90, -1, None);
            let sides = |w: &gtk::Widget| (w.width(), w.height());
            let menu = header.menu.first_child().unwrap();
            for (wide, tall) in [sides(header.toggle.upcast_ref()), sides(&menu)] {
                assert!(wide > 0 && wide == tall, "{wide} x {tall}");
            }
        }
    });
}
