use trame::workspace::{InstanceId, Workspace};

use crate::gnome::state::WindowState;

pub(super) const MIN_TO_GIVE: usize = 2;

pub fn move_row(ws: &mut Workspace, id: InstanceId, to: usize) -> bool {
    let Some(from) = ws.instance_index(id) else {
        return false;
    };
    let moved = ws.move_instance(from, to);
    if moved {
        ws.renumber_after_move();
    }
    moved
}

pub fn carry_instance(
    source: &mut WindowState,
    target: &mut WindowState,
    id: InstanceId,
    to: Option<usize>,
) -> bool {
    if source.desk.workspace.instances.len() < MIN_TO_GIVE {
        return false;
    }
    let moved = source.desk.give_instance(id);
    source.apply(moved.effects);
    let Some(moved) = moved.value else {
        return false;
    };
    let effects = target.desk.receive_instance(moved, to);
    target.apply(effects);
    true
}
