use trame::session::SessionId;
use trame::workspace::{DropTarget, PaneId, Workspace};

use crate::gnome::state::WindowState;

pub fn move_page(ws: &mut Workspace, tab: SessionId, pane: PaneId, position: usize) -> bool {
    let Some(instance) = ws.active_instance() else {
        return false;
    };
    let from = instance.panes.get(&pane).and_then(|p| p.position(tab));
    let index = match from {
        Some(from) if position > from => position + 1,
        _ => position,
    };
    let instance = instance.id;
    let target = DropTarget::Tabs {
        instance,
        pane,
        index: Some(index),
    };
    ws.move_tab(tab, target)
}

pub fn carry_tab(
    source: &mut WindowState,
    target: &mut WindowState,
    tab: SessionId,
    (pane, position): (PaneId, usize),
) -> Option<SessionId> {
    if !source.desk.can_tear(tab) {
        return None;
    }
    let torn = source.desk.tear_tab(tab);
    source.apply(torn.effects);
    let id = target.desk.receive_tab(torn.value?, None);
    move_page(&mut target.desk.workspace, id, pane, position);
    target.relayout();
    Some(id)
}
