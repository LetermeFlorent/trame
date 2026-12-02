use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::host::key::WindowKey;
use trame::session::SessionId;
use trame::workspace::{DropTarget, PaneId};

use super::dnd::move_page;
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

pub type Carried = (WindowKey, SessionId);

thread_local! {
    pub static CARRIED: Cell<Option<Carried>> = const { Cell::new(None) };
    pub static CLAIMED: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

pub fn tab_types() -> [glib::Type; 2] {
    [adw::TabPage::static_type(), gtk::Widget::static_type()]
}

pub fn fits(ctx: &WindowCtx, to: DropTarget) -> bool {
    let Some((from, id)) = CARRIED.get() else {
        return false;
    };
    if from == ctx.key {
        return ctx.state.borrow().desk.workspace.clone().move_tab(id, to);
    }
    let fleet = ctx.fleet.upgrade();
    let fleet = fleet.as_ref().map(|f| f.borrow());
    let source = fleet.as_ref().and_then(|f| f.window(from));
    source.is_some_and(|w| w.state.borrow().desk.can_tear(id))
}

pub fn land(ctx: &Rc<WindowCtx>, target: &gtk::DropTarget, to: DropTarget) -> bool {
    let fitting = fits(ctx, to);
    let Some(carried) = CARRIED.take() else {
        return false;
    };
    let c = Rc::clone(ctx);
    let run = move || match fitting {
        true => dropped(&c, carried, to),
        false => refresh(&c),
    };
    let page = adw::TabPage::static_type();
    let drop = target.current_drop();
    let drag = drop.filter(|d| d.formats().contains_type(page));
    let Some(drag) = drag.and_then(|d| d.drag()) else {
        glib::idle_add_local_once(run);
        return true;
    };
    CLAIMED.replace(Some(Box::new(run)));
    drag.connect_dnd_finished(|_| drain());
    drag.connect_cancel(|_, _| drain());
    true
}

fn drain() {
    if let Some(run) = CLAIMED.take() {
        glib::idle_add_local_once(run);
    }
}

fn dropped(ctx: &Rc<WindowCtx>, (from, id): Carried, to: DropTarget) {
    if from == ctx.key {
        let mut s = ctx.state.borrow_mut();
        if s.desk.workspace.move_tab(id, to) {
            s.relayout();
        }
        drop(s);
        refresh(ctx);
        return settle_now(ctx);
    }
    carry_from(ctx, from, |source, target| carry_to(source, target, id, to));
}

pub fn carry_from(
    ctx: &Rc<WindowCtx>,
    from: WindowKey,
    carry: impl FnOnce(&mut WindowState, &mut WindowState) -> bool,
) {
    let Some(fleet) = ctx.fleet.upgrade() else {
        return;
    };
    let carried = fleet.borrow().window(from).map(|source| {
        let mut source = source.state.borrow_mut();
        carry(&mut source, &mut ctx.state.borrow_mut())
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

pub fn carry_tab(
    source: &mut WindowState,
    target: &mut WindowState,
    tab: SessionId,
    (pane, position): (PaneId, usize),
) -> Option<SessionId> {
    let id = receive(source, target, tab)?;
    move_page(&mut target.desk.workspace, id, pane, position);
    target.relayout();
    Some(id)
}

pub fn carry_to(
    source: &mut WindowState,
    target: &mut WindowState,
    tab: SessionId,
    to: DropTarget,
) -> bool {
    let Some(id) = receive(source, target, tab) else {
        return false;
    };
    let to = match to {
        DropTarget::Swap { instance, pane } => DropTarget::Tabs {
            instance,
            pane,
            index: None,
        },
        to => to,
    };
    target.desk.workspace.move_tab(id, to);
    target.relayout();
    true
}

fn receive(
    source: &mut WindowState,
    target: &mut WindowState,
    tab: SessionId,
) -> Option<SessionId> {
    if !source.desk.can_tear(tab) {
        return None;
    }
    let torn = source.desk.tear_tab(tab);
    source.apply(torn.effects);
    Some(target.desk.receive_tab(torn.value?, None))
}
