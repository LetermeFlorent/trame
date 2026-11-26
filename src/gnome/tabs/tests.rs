use trame::session::SessionId;
use trame::workspace::{Edge, PaneId, Workspace};

use super::carry::{carry_tab, move_page};
use crate::gnome::actions::tests::test_state;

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
