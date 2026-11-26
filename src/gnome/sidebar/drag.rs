use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::host::key::WindowKey;
use trame::workspace::{InstanceId, Workspace};

use crate::gnome::fleet::OpenSpec;
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

type Carried = (WindowKey, InstanceId);
const MIN_TO_GIVE: usize = 2;

pub fn wire_drag(ctx: &Rc<WindowCtx>) {
    let list = &ctx.shell.sidebar.list;
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .build();
    let weak = Rc::downgrade(ctx);
    source.connect_prepare(move |source, _, y| {
        let c = live(&weak)?;
        let row = c.shell.sidebar.list.row_at_y(y as i32)?;
        let id = c.shell.sidebar.instance_at(&row)?;
        source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&row))), 0, 0);
        let value = pack((c.key, id)).to_value();
        Some(gdk::ContentProvider::for_value(&value))
    });
    let weak = Rc::downgrade(ctx);
    source.connect_drag_cancel(move |_, drag, reason| {
        let value = drag.content().value(u64::static_type()).ok();
        let carried = value.and_then(|v| v.get::<u64>().ok()).map(unpack);
        if let (Some(c), Some((key, id))) = (live(&weak), carried)
            && key == c.key
            && reason == gdk::DragCancelReason::NoTarget
        {
            glib::idle_add_local_once(move || given_out(&c, id));
        }
        false
    });
    list.add_controller(source);
    let target = gtk::DropTarget::new(u64::static_type(), gdk::DragAction::MOVE);
    let weak = Rc::downgrade(ctx);
    target.connect_drop(move |_, value, x, y| {
        let (Some(c), Ok(packed)) = (live(&weak), value.get::<u64>()) else {
            return false;
        };
        let to = drop_row(&c, x, y);
        glib::idle_add_local_once(move || dropped(&c, unpack(packed), to));
        true
    });
    ctx.window.add_controller(target);
}

fn drop_row(ctx: &WindowCtx, x: f64, y: f64) -> Option<usize> {
    let list = &ctx.shell.sidebar.list;
    let at = gtk::graphene::Point::new(x as f32, y as f32);
    let at = ctx.window.compute_point(list, &at)?;
    let (x, y) = (f64::from(at.x()), f64::from(at.y()));
    let row = list.row_at_y(y as i32).filter(|_| list.contains(x, y))?;
    Some(row.index().max(0) as usize)
}

fn live(weak: &Weak<WindowCtx>) -> Option<Rc<WindowCtx>> {
    weak.upgrade().filter(|c| !c.shell.syncing.get())
}

fn pack((key, id): Carried) -> u64 {
    (u64::from(key.0) << u32::BITS) | u64::from(id.0)
}

fn unpack(value: u64) -> Carried {
    let key = WindowKey((value >> u32::BITS) as u32);
    (key, InstanceId(value as u32))
}

fn dropped(ctx: &Rc<WindowCtx>, (from, id): Carried, to: Option<usize>) {
    if from == ctx.key {
        let mut s = ctx.state.borrow_mut();
        let last = s.desk.workspace.instances.len().saturating_sub(1);
        if move_row(&mut s.desk.workspace, id, to.unwrap_or(last)) {
            s.relayout();
        }
        drop(s);
        return refresh(ctx);
    }
    let Some(fleet) = ctx.fleet.upgrade() else {
        return;
    };
    let carried = fleet.borrow().window(from).map(|source| {
        let mut source = source.state.borrow_mut();
        carry_instance(&mut source, &mut ctx.state.borrow_mut(), id, to)
    });
    if carried != Some(true) {
        return;
    }
    refresh(ctx);
    if let Some(source) = fleet.borrow().window(from) {
        (source.refresh)();
    }
    settle_now(ctx);
}

fn given_out(ctx: &Rc<WindowCtx>, id: InstanceId) {
    let moved = {
        let mut s = ctx.state.borrow_mut();
        if s.desk.workspace.instances.len() < MIN_TO_GIVE {
            return;
        }
        let moved = s.desk.give_instance(id);
        s.apply(moved.effects);
        moved.value
    };
    refresh(ctx);
    if let (Some(moved), Some(fleet)) = (moved, ctx.fleet.upgrade()) {
        fleet.borrow_mut().open_carried(OpenSpec::Moved(moved));
    }
    settle_now(ctx);
}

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
