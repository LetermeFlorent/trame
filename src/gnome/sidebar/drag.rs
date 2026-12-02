use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::host::key::WindowKey;
use trame::ui::frame::SidebarItem;
use trame::workspace::InstanceId;

use super::moves::{MIN_TO_GIVE, carry_instance, move_row, wire_tab_drop};
use crate::gnome::fleet::OpenSpec;
use crate::gnome::tabs::{CARRIED, torn_out};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

type CarriedInstance = (WindowKey, InstanceId);

pub fn wire_drag(ctx: &Rc<WindowCtx>) {
    ctx.shell.sidebar.list.add_controller(drag_source(ctx));
    wire_tab_drop(ctx);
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

fn drag_source(ctx: &Rc<WindowCtx>) -> gtk::DragSource {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .build();
    let weak = Rc::downgrade(ctx);
    source.connect_prepare(move |source, _, y| {
        let c = live(&weak)?;
        let row = c.shell.sidebar.list.row_at_y(y as i32)?;
        let value = drag_value(&c, &row)?;
        source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&row))), 0, 0);
        Some(gdk::ContentProvider::for_value(&value))
    });
    cancel_to_window(ctx, &source);
    source.connect_drag_end(|_, drag, _| {
        if drag.content().value(u64::static_type()).is_err() {
            CARRIED.set(None);
        }
    });
    source
}

fn cancel_to_window(ctx: &Rc<WindowCtx>, source: &gtk::DragSource) {
    let weak = Rc::downgrade(ctx);
    source.connect_drag_cancel(move |_, drag, reason| {
        let value = drag.content().value(u64::static_type()).ok();
        let carried = value.and_then(|v| v.get::<u64>().ok()).map(unpack);
        let tab = CARRIED.take().filter(|_| carried.is_none());
        let Some(c) = live(&weak).filter(|_| reason == gdk::DragCancelReason::NoTarget) else {
            return false;
        };
        if let Some((_, id)) = carried.filter(|(key, _)| *key == c.key) {
            glib::idle_add_local_once(move || given_out(&c, id));
        } else if let Some((_, id)) = tab.filter(|(key, _)| *key == c.key) {
            glib::idle_add_local_once(move || torn_out(&c, id));
        }
        false
    });
}

fn drop_row(ctx: &WindowCtx, x: f64, y: f64) -> Option<usize> {
    let list = &ctx.shell.sidebar.list;
    let at = gtk::graphene::Point::new(x as f32, y as f32);
    let at = ctx.window.compute_point(list, &at)?;
    let (x, y) = (f64::from(at.x()), f64::from(at.y()));
    let row = list.row_at_y(y as i32).filter(|_| list.contains(x, y))?;
    ctx.shell.sidebar.slot_at(&row)
}

fn drag_value(c: &WindowCtx, row: &gtk::ListBoxRow) -> Option<glib::Value> {
    if let Some(id) = c.shell.sidebar.instance_at(row) {
        return Some(pack((c.key, id)).to_value());
    }
    let SidebarItem::Tab(id) = c.shell.sidebar.item_at(row)? else {
        return None;
    };
    CARRIED.set(Some((c.key, id)));
    Some(row.upcast_ref::<gtk::Widget>().to_value())
}

fn live(weak: &Weak<WindowCtx>) -> Option<Rc<WindowCtx>> {
    weak.upgrade().filter(|c| !c.shell.syncing.get())
}

pub(super) fn pack((key, id): CarriedInstance) -> u64 {
    (u64::from(key.0) << u32::BITS) | u64::from(id.0)
}

pub(super) fn unpack(value: u64) -> CarriedInstance {
    let key = WindowKey((value >> u32::BITS) as u32);
    (key, InstanceId(value as u32))
}

fn dropped(ctx: &Rc<WindowCtx>, (from, id): CarriedInstance, to: Option<usize>) {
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
