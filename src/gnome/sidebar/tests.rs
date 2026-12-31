use std::collections::HashSet;

use adw::prelude::*;
use trame::host::key::WindowKey;
use trame::session::SessionId;
use trame::theme::{Appearance, Emblem, Letters, Swatch, Theme};
use trame::ui::frame::SidebarItem;
use trame::workspace::{DropTarget, InstanceId};

use super::Sidebar;
use super::drag::moves::{carry_instance, move_row};
use super::drag::{pack, unpack};
use super::drop::row_target;
use super::emblem::swatch::swatch_rule;
use super::emblem::{Paint, icon_name};
use super::sync::items;
use super::weave::Slot;
use crate::gnome::actions::tests::test_state;

#[test]
fn named_emblems_have_distinct_adwaita_icons() {
    let named = [
        Emblem::Grid,
        Emblem::Terminal,
        Emblem::Folder,
        Emblem::Code,
        Emblem::Server,
        Emblem::Globe,
        Emblem::Database,
        Emblem::Gear,
    ];
    let names: HashSet<&str> = named.into_iter().filter_map(icon_name).collect();
    assert_eq!(names.len(), named.len());
    let letters = Letters::parse("ab").map(Emblem::Letters);
    assert_eq!(letters.and_then(icon_name), None);
    assert_eq!(icon_name(Emblem::Image(1)), None);
}

#[test]
fn swatch_rule_names_its_color() {
    let theme = Theme::new(Appearance::Dark);
    let (class, rule) = swatch_rule(&theme, Swatch::Red, Paint::Avatar);
    assert_eq!(class, "trame-paint-swatch-e5757d");
    assert!(rule.starts_with(".trame-paint-swatch-e5757d > avatar {"));
    assert!(rule.contains("background: #e5757d;"));
    let (class, rule) = swatch_rule(&theme, Swatch::Red, Paint::Fill);
    assert_eq!(class, "trame-paint-fill-e5757d");
    assert!(rule.contains("row.trame-paint-fill-e5757d:selected {"));
    let (class, rule) = swatch_rule(&theme, Swatch::Red, Paint::Tint);
    assert!(rule.contains(&format!("row.{class} {{ background-image")));
    let (_, rule) = swatch_rule(&theme, Swatch::Red, Paint::TabFill);
    assert!(rule.contains("inset 0 2px #e5757d") && rule.contains("background-image"));
    assert!(!rule.contains("inset 0 0 0"));
}

#[test]
fn rows_reorder_and_carry_instances_between_windows() {
    let mut source = test_state();
    let ws = &mut source.desk.workspace;
    let ids = [1, 2, 3].map(|t| ws.add_instance(None, SessionId(t)));
    assert!(move_row(ws, ids[2], 0));
    let order: Vec<InstanceId> = ws.instances.iter().map(|i| i.id).collect();
    assert_eq!(order, [ids[2], ids[0], ids[1]]);
    assert!(!move_row(ws, ids[2], 0));
    let mut target = test_state();
    target.desk.workspace.add_instance(None, SessionId(9));
    assert!(carry_instance(&mut source, &mut target, ids[0], Some(0)));
    let moved = &target.desk.workspace.instances;
    assert_eq!((moved.len(), moved[0].tab_count()), (2, 1));
    assert_eq!(source.desk.workspace.instances.len(), 2);
    assert!(carry_instance(&mut source, &mut target, ids[1], None));
    assert!(!carry_instance(&mut source, &mut target, ids[2], None));
}

#[test]
fn tree_lists_tabs_under_unfolded_instances() {
    let mut state = test_state();
    let ws = &mut state.desk.workspace;
    let first = ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    let second = ws.add_instance(None, SessionId(3));
    let tab = |t| SidebarItem::Tab(SessionId(t));
    let (a, b) = (SidebarItem::Instance(first), SidebarItem::Instance(second));
    assert_eq!(items(ws), [a, tab(1), tab(2), b, tab(3)]);
    ws.toggle_folded(first);
    assert_eq!(items(ws), [a, b, tab(3)]);
}

#[test]
fn tab_dropped_on_a_row_or_the_add_button_changes_instance() {
    let mut state = test_state();
    let ws = &mut state.desk.workspace;
    let first = ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    let second = ws.add_instance(None, SessionId(3));
    assert_eq!(row_target(ws, 0), Some(DropTarget::Instance(first)));
    assert_eq!(row_target(ws, 2), None);
    assert!(ws.move_tab(SessionId(2), row_target(ws, 1).unwrap()));
    assert_eq!(ws.instances[1].id, second);
    assert_eq!(ws.instances[1].tab_count(), 2);
    assert!(ws.move_tab(SessionId(2), DropTarget::NewInstance));
    assert_eq!(ws.instances.len(), 3);
    assert!(!ws.move_tab(SessionId(1), DropTarget::NewInstance));
}

#[test]
fn carried_instance_survives_the_drag_value_round_trip() {
    let carried = (WindowKey(7), InstanceId(u32::MAX));
    assert_eq!(unpack(pack(carried)), carried);
    let other = (WindowKey(u32::MAX), InstanceId(3));
    assert_eq!(unpack(pack(other)), other);
}

#[test]
fn the_working_mark_stops_even_over_a_hidden_icon() {
    crate::gnome::actions::tests::with_gtk(|| {
        for shown in [true, false] {
            let icon = gtk::Label::builder().visible(shown).build();
            let slot = Slot::new(&icon, 16);
            for working in [false, true, true, false, false, true, false] {
                slot.set_working(working);
                assert_eq!(slot.is_working(), working, "icon shown: {shown}");
            }
        }
    });
}

#[test]
fn a_double_click_on_the_figures_never_reaches_the_window() {
    crate::gnome::actions::tests::with_gtk(|| {
        let sidebar = Sidebar::new("trame");
        let inside = |widget: &gtk::Widget| {
            widget
                .ancestor(sidebar.view.type_())
                .is_some_and(|view| view == sidebar.view)
        };
        let handle = gtk::WindowHandle::static_type();
        let figures = sidebar.stats.widget.upcast_ref::<gtk::Widget>();
        assert!(inside(figures) && inside(sidebar.add.upcast_ref()));
        assert!(figures.ancestor(handle).is_none());
        assert!(sidebar.add.ancestor(handle).is_some());
    });
}
