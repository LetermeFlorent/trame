use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::desk::MovedInstance;
use trame::workspace::{DropTarget, InstanceId, Workspace};

use crate::gnome::panes::overlay_area;
use crate::gnome::state::WindowState;
use crate::gnome::tabs::{fits, land, tab_types};
use crate::gnome::window::WindowCtx;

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

pub fn row_target(ws: &Workspace, slot: usize) -> Option<DropTarget> {
    ws.instances
        .get(slot)
        .map(|inst| DropTarget::Instance(inst.id))
}

pub fn wire_tab_drop(ctx: &Rc<WindowCtx>) {
    let row_spot = |c: &WindowCtx, y: f64| {
        let row = c.shell.sidebar.list.row_at_y(y as i32)?;
        let slot = c.shell.sidebar.slot_at(&row)?;
        let to = row_target(&c.state.borrow().desk.workspace, slot)?;
        Some((row, to))
    };
    let rows = tab_target();
    let weak = Rc::downgrade(ctx);
    rows.connect_motion(move |_, _, y| {
        let Some(c) = weak.upgrade() else {
            return gdk::DragAction::empty();
        };
        let list = &c.shell.sidebar.list;
        match row_spot(&c, y).filter(|(_, to)| fits(&c, *to)) {
            Some((row, _)) => list.drag_highlight_row(&row),
            None => list.drag_unhighlight_row(),
        }
        gdk::DragAction::MOVE
    });
    let weak = Rc::downgrade(ctx);
    rows.connect_leave(move |_| {
        if let Some(c) = weak.upgrade() {
            c.shell.sidebar.list.drag_unhighlight_row();
        }
    });
    let weak = Rc::downgrade(ctx);
    rows.connect_drop(move |target, _, _, y| {
        let Some(c) = weak.upgrade() else {
            return false;
        };
        c.shell.sidebar.list.drag_unhighlight_row();
        row_spot(&c, y).is_some_and(|(_, to)| land(&c, target, to))
    });
    ctx.shell.sidebar.list.add_controller(rows);
    ctx.shell.sidebar.add.add_controller(add_target(ctx));
}

fn add_target(ctx: &Rc<WindowCtx>) -> gtk::DropTarget {
    let add = tab_target();
    let lit = overlay_area(ctx, &ctx.shell.sidebar.add);
    let (weak, shown) = (Rc::downgrade(ctx), lit.clone());
    add.connect_motion(move |_, _, _| {
        let fit = weak
            .upgrade()
            .is_some_and(|c| fits(&c, DropTarget::NewInstance));
        shown.set_visible(fit);
        match fit {
            true => gdk::DragAction::MOVE,
            false => gdk::DragAction::empty(),
        }
    });
    let shown = lit.clone();
    add.connect_leave(move |_| shown.set_visible(false));
    let weak = Rc::downgrade(ctx);
    add.connect_drop(move |target, _, _, _| {
        lit.set_visible(false);
        weak.upgrade()
            .is_some_and(|c| land(&c, target, DropTarget::NewInstance))
    });
    add
}

fn tab_target() -> gtk::DropTarget {
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::MOVE);
    target.set_types(&tab_types());
    target
}
