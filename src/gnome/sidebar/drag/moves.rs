use trame::desk::MovedInstance;
use trame::workspace::{InstanceId, Workspace};

use crate::gnome::state::WindowState;

const MIN_TO_GIVE: usize = 2;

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
    let Some(moved) = give_out(source, id) else {
        return false;
    };
    let effects = target.desk.receive_instance(moved, to);
    target.apply(effects);
    true
}

pub fn can_give(source: &WindowState) -> bool {
    source.desk.workspace.instances.len() >= MIN_TO_GIVE
}

pub fn give_out(source: &mut WindowState, id: InstanceId) -> Option<MovedInstance> {
    if !can_give(source) {
        return None;
    }
    let moved = source.desk.give_instance(id);
    source.apply(moved.effects);
    moved.value
}
