use adw::prelude::*;
use gtk::gdk;
use trame::display::Density;
use trame::host::pending::Offer;
use trame::host::update::UpdateStatus;
use trame::input::ACTIONS;
use trame::locale::Language;
use trame::term::Step;
use trame::ui::{SidebarMode, UiMetrics};

use super::Shell;
use super::edge::resize;
use super::finder::direction;
use super::header::{command_label, header_bar, primary_menu};
use super::notices::{news, progress, sentence};
use super::scaled::{inner, outer, surface_css};
use crate::gnome::actions::tests::{test_state, with_gtk};
use crate::gnome::sidebar::Notice;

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
        vec!["app.new-window", "win.find"],
        vec!["app.preferences", "app.shortcuts", "app.about"],
    ];
    assert_eq!(sections, expected);
}

#[test]
fn the_keys_of_the_search_bar_climb_or_come_down() {
    let none = gdk::ModifierType::empty();
    let shift = gdk::ModifierType::SHIFT_MASK;
    for (key, held, towards) in [
        (gdk::Key::Return, none, Some(Step::Older)),
        (gdk::Key::KP_Enter, none, Some(Step::Older)),
        (gdk::Key::Return, shift, Some(Step::Newer)),
        (gdk::Key::Up, none, Some(Step::Older)),
        (gdk::Key::Down, none, Some(Step::Newer)),
        (gdk::Key::a, none, None),
        (gdk::Key::Left, none, None),
    ] {
        assert_eq!(direction(key, held), towards, "{key:?}");
    }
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
    with_gtk(|| {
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

#[test]
fn the_news_say_what_can_be_clicked() {
    let mut state = test_state();
    let shown = |state: &crate::gnome::state::WindowState, progress| {
        news(&state.desk, progress).map(|news| (news.text, news.answers))
    };
    let unsaved = sentence(state.desk.strings.unsaved_session);
    assert_eq!(shown(&state, None), Some((unsaved, false)));
    let version = "9.9".to_owned();
    state.desk.update.offer = Some(Offer { version });
    let offer = state.desk.strings.update_to.replace("{version}", "9.9");
    assert_eq!(shown(&state, None), Some((offer, true)));
    let running = Some(("42%".to_owned(), false));
    assert_eq!(shown(&state, Some("42%")), running);
}

#[test]
fn an_update_is_offered_in_one_place_whatever_the_side_panel() {
    with_gtk(|| {
        let mut state = test_state();
        let version = "9.9".to_owned();
        state.desk.update.offer = Some(Offer { version });
        let window = adw::ApplicationWindow::builder().build();
        let shell = Shell::new(&window, &gtk::Label::new(None), state.desk.strings);
        let (side, spare) = (&shell.sidebar.notice, &shell.notices.spare);
        let modes = [SidebarMode::Open, SidebarMode::Rail, SidebarMode::Hidden];
        for mode in modes.into_iter().chain(modes.into_iter().rev()) {
            state.desk.workspace.sidebar = mode;
            shell.sync(&window, &state);
            let panel = &shell.sidebar.view;
            let at_side = panel.get_visible() && side.button.get_visible();
            let hidden = mode == SidebarMode::Hidden;
            assert_eq!((at_side, spare.button.get_visible()), (!hidden, hidden));
            let tip = |notice: &Notice| notice.button.tooltip_text().is_some();
            assert_eq!(tip(side), mode == SidebarMode::Rail, "{mode:?}");
            assert!(!hidden || tip(spare));
            assert!(side.button.is_sensitive());
        }
        assert!(
            side.button
                .ancestor(gtk::WindowHandle::static_type())
                .is_none()
        );
    });
}
