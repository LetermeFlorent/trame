use trame::geometry::{Point, Rect};
use trame::session::SessionId;
use trame::ui::drop::DropMark;
use trame::workspace::{Axis, DropTarget, Edge, Node, PaneId, Workspace};

use super::flexes::{set_share, structure};
use super::spots::{bar_target, body_target};

#[test]
fn share_moves_first_flex_and_scales_the_rest() {
    let mut flexes = vec![1.0, 1.0, 2.0];
    let mut pinned = Vec::new();
    set_share(&mut flexes, &mut pinned, 0, 0.5);
    assert_eq!(flexes, vec![2.0, 2.0 / 3.0, 4.0 / 3.0]);
    assert_eq!(pinned, vec![true, true, false]);
    set_share(&mut flexes, &mut pinned, 2, 0.5);
    assert_eq!(flexes, vec![2.0, 2.0 / 3.0, 4.0 / 3.0]);
}

#[test]
fn structure_ignores_flexes() {
    let split = |flexes: Vec<f32>| Node::Split {
        axis: Axis::Row,
        children: vec![Node::Pane(PaneId(1)), Node::Pane(PaneId(2))],
        flexes,
        pinned: vec![true, true],
    };
    let wide = structure(&split(vec![1.0, 3.0]));
    assert_eq!(wide, structure(&split(vec![2.0, 2.0])));
    assert_ne!(wide, structure(&Node::Pane(PaneId(1))));
}

const BODY: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);

fn pane_of(ws: &Workspace, tab: u64) -> PaneId {
    ws.locate(SessionId(tab)).unwrap().pane
}

#[test]
fn tab_dropped_on_a_pane_edge_splits_it() {
    let mut ws = Workspace::new();
    let instance = ws.add_instance(None, SessionId(1));
    ws.add_tab(SessionId(2));
    let pane = pane_of(&ws, 1);
    let (to, mark) = body_target(instance, pane, BODY, Point::new(390.0, 100.0)).unwrap();
    let edge = Edge::Right;
    assert_eq!(
        to,
        DropTarget::Split {
            instance,
            pane,
            edge
        }
    );
    assert_eq!(mark, DropMark::Area(Rect::new(200.0, 0.0, 200.0, 200.0)));
    let top = body_target(instance, pane, BODY, Point::new(200.0, 5.0)).unwrap();
    assert_eq!(top.1, DropMark::Area(Rect::new(0.0, 0.0, 400.0, 100.0)));
    assert!(ws.move_tab(SessionId(2), to));
    assert_ne!(pane_of(&ws, 2), pane);
    assert_eq!(ws.active_instance().unwrap().panes.len(), 2);
    assert!(body_target(instance, pane, BODY, Point::new(500.0, 5.0)).is_none());
}

#[test]
fn tab_dropped_on_a_pane_centre_swaps_the_panes() {
    let mut ws = Workspace::new();
    let instance = ws.add_instance(None, SessionId(1));
    ws.split_active(SessionId(2), Edge::Right);
    let (left, right) = (pane_of(&ws, 1), pane_of(&ws, 2));
    let (to, mark) = body_target(instance, right, BODY, Point::new(200.0, 100.0)).unwrap();
    assert_eq!(
        to,
        DropTarget::Swap {
            instance,
            pane: right
        }
    );
    assert_eq!(mark, DropMark::Area(BODY));
    assert!(ws.move_tab(SessionId(1), to));
    assert_eq!((pane_of(&ws, 1), pane_of(&ws, 2)), (right, left));
    assert_eq!(ws.active_tab(), Some(SessionId(1)));
}

#[test]
fn bar_drop_inserts_before_the_tab_under_the_pointer() {
    let instance = Workspace::new().add_instance(None, SessionId(1));
    let tabs = [0.0, 100.0, 200.0].map(|x| Rect::new(x, 0.0, 100.0, 30.0));
    let pane = PaneId(1);
    let (to, mark) = bar_target(instance, pane, &tabs, Point::new(160.0, 10.0)).unwrap();
    let index = Some(2);
    assert_eq!(
        to,
        DropTarget::Tabs {
            instance,
            pane,
            index
        }
    );
    assert_eq!(mark, DropMark::Marker(Rect::new(199.0, 0.0, 2.0, 30.0)));
    let (end, _) = bar_target(instance, pane, &tabs, Point::new(290.0, 10.0)).unwrap();
    let index = Some(3);
    assert_eq!(
        end,
        DropTarget::Tabs {
            instance,
            pane,
            index
        }
    );
}

#[test]
fn waiting_tab_keeps_its_view_across_syncs() {
    crate::gnome::actions::tests::with_gtk(|| {
        let mut state = crate::gnome::actions::tests::test_state();
        state.desk.workspace.add_instance(None, SessionId(1));
        let mut views = std::collections::HashMap::new();
        super::keep_views(&mut views, &state.desk, &mut |_, _| {});
        let first = views[&SessionId(1)].clone();
        super::keep_views(&mut views, &state.desk, &mut |_, _| {});
        assert_eq!(views[&SessionId(1)], first);
    });
}
