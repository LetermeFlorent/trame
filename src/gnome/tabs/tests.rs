use adw::prelude::*;
use trame::session::SessionId;
use trame::workspace::{DropTarget, Edge, PaneId, Workspace};

use super::adding::{context_menu, split_action, split_icon};
use super::carry::{carry_tab, carry_to};
use super::dnd::move_page;
use super::pages::{add, host_label, page_session};
use crate::gnome::actions::tests::test_state;
use crate::gnome::view::TermView;
use trame::preferences::SshHost;

fn order(ws: &Workspace, pane: PaneId) -> Vec<u64> {
    let inst = ws.active_instance().unwrap();
    inst.panes[&pane].tabs.iter().map(|t| t.0).collect()
}

fn pane_of(ws: &Workspace, tab: u64) -> PaneId {
    ws.locate(SessionId(tab)).unwrap().pane
}

#[test]
fn dropped_page_lands_where_the_tab_bar_put_it() {
    let mut ws = Workspace::new();
    ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    ws.add_tab(SessionId(3));
    let left = pane_of(&ws, 1);
    assert!(move_page(&mut ws, SessionId(3), left, 0));
    assert_eq!(order(&ws, left), [3, 1, 2]);
    assert!(move_page(&mut ws, SessionId(3), left, 2));
    assert_eq!(order(&ws, left), [1, 2, 3]);
    ws.split_active(SessionId(4), Edge::Right);
    let right = pane_of(&ws, 4);
    assert!(move_page(&mut ws, SessionId(1), right, 1));
    assert_eq!(order(&ws, left), [2, 3]);
    assert_eq!(order(&ws, right), [4, 1]);
    assert_eq!(ws.active_tab(), Some(SessionId(1)));
}

#[test]
fn tab_carried_to_another_window_leaves_its_desk() {
    let (mut source, mut target) = (test_state(), test_state());
    source.desk.workspace.add_instance(None, SessionId(1));
    source.desk.workspace.add_tab(SessionId(2));
    target.desk.workspace.add_instance(None, SessionId(7));
    let pane = pane_of(&target.desk.workspace, 7);
    let id = carry_tab(&mut source, &mut target, SessionId(2), (pane, 0)).unwrap();
    assert_eq!(source.desk.workspace.tabs(), [SessionId(1)]);
    assert_eq!(order(&target.desk.workspace, pane), [id.0, 7]);
    assert_eq!(
        carry_tab(&mut source, &mut target, SessionId(1), (pane, 0)),
        None
    );
    assert_eq!(source.desk.workspace.tabs(), [SessionId(1)]);
}

#[test]
fn host_badge_follows_the_active_tab_of_the_pane() {
    let mut ws = Workspace::new();
    ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    let pane = pane_of(&ws, 1);
    let active = |ws: &Workspace| host_label(ws, &ws.active_instance().unwrap().panes[&pane]);
    assert_eq!(active(&ws), None);
    ws.set_tab_host(SessionId(2), SshHost::parse("me@box:2200"));
    assert_eq!(active(&ws), Some("me@box:2200".to_string()));
    ws.activate_tab(SessionId(1));
    assert_eq!(active(&ws), None);
}

#[test]
fn even_toggle_flips_the_pane_flag() {
    let mut ws = Workspace::new();
    ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    let pane = pane_of(&ws, 1);
    let even = |ws: &Workspace| ws.active_instance().unwrap().panes[&pane].even;
    assert!(!even(&ws));
    ws.toggle_even_tabs(SessionId(2));
    assert!(even(&ws));
    ws.toggle_even_tabs(SessionId(1));
    assert!(!even(&ws));
}

#[test]
fn tab_carried_onto_a_pane_edge_splits_the_target_window() {
    let (mut source, mut target) = (test_state(), test_state());
    source.desk.workspace.add_instance(None, SessionId(1));
    source.desk.workspace.add_tab(SessionId(2));
    source.desk.workspace.add_tab(SessionId(3));
    let instance = target.desk.workspace.add_instance(None, SessionId(7));
    let pane = pane_of(&target.desk.workspace, 7);
    let edge = Edge::Bottom;
    let split = DropTarget::Split {
        instance,
        pane,
        edge,
    };
    assert!(carry_to(&mut source, &mut target, SessionId(2), split));
    let ws = &target.desk.workspace;
    assert_eq!(ws.active_instance().unwrap().panes.len(), 2);
    let swap = DropTarget::Swap { instance, pane };
    assert!(carry_to(&mut source, &mut target, SessionId(3), swap));
    assert_eq!(source.desk.workspace.tabs(), [SessionId(1)]);
    assert_eq!(order(&target.desk.workspace, pane).len(), 2);
    assert!(!carry_to(&mut source, &mut target, SessionId(1), split));
}

#[test]
fn restored_page_knows_its_tab_before_its_view_is_bound() {
    crate::gnome::actions::tests::with_gtk(|| {
        let view = adw::TabView::new();
        let page = add(&view, &TermView::new(), SessionId(5));
        assert_eq!(page_session(&page), Some(SessionId(5)));
    });
}

#[test]
fn shift_click_on_split_button_splits_down() {
    assert_eq!(split_action(false), "win.split-right");
    assert_eq!(split_action(true), "win.split-down");
}

#[test]
fn context_menu_leaves_its_button_when_the_button_goes() {
    crate::gnome::actions::tests::with_gtk(|| {
        let button = gtk::Button::new();
        let menu = context_menu(&button, &gtk::gio::Menu::new());
        unsafe { button.run_dispose() };
        assert!(menu.parent().is_none());
    });
}

#[test]
fn split_icons_keep_their_size_in_a_larger_button() {
    crate::gnome::actions::tests::with_gtk(|| {
        for stacked in [true, false] {
            let icon = split_icon(stacked);
            let button = gtk::Button::builder().child(&icon).build();
            button.measure(gtk::Orientation::Horizontal, -1);
            button.allocate(60, 60, -1, None);
            assert_eq!((icon.width(), icon.height()), (16, 16));
        }
    });
}
