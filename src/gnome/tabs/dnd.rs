use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use trame::host::key::WindowKey;
use trame::session::SessionId;
use trame::workspace::{DropTarget, PaneId, Workspace};

use super::carry::{CARRIED, CLAIMED, carry_tab};
use super::lone::torn_out;
use super::pages::{page_session, page_term};
use crate::gnome::panes::{wire_bar_drop, wire_body_drop};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

pub fn wire(ctx: &Rc<WindowCtx>, view: &adw::TabView, pane: PaneId) {
    wire_body_drop(ctx, view, pane);
    if let Some(bar) = view.prev_sibling().and_downcast::<adw::TabBar>() {
        wire_bar_drop(ctx, &bar, pane);
        super::lone::wire_lone_drag(ctx, view, &bar);
    }
    let weak = Rc::downgrade(ctx);
    view.connect_page_reordered(move |view, page, position| {
        if let (Some(c), Some(id)) = (live(&weak), page_session(page)) {
            moved(&c, view, id, (pane, position));
        }
    });
    let weak = Rc::downgrade(ctx);
    view.connect_page_detached(move |view, page, _| {
        let live = live(&weak).filter(|_| view.is_transferring_page());
        if let (Some(c), Some(id)) = (live, page_session(page)) {
            CARRIED.set(Some((c.key, id)));
        }
    });
    let weak = Rc::downgrade(ctx);
    view.connect_page_attached(move |view, page, position| {
        let Some(c) = live(&weak) else {
            return;
        };
        let Some((from, id)) = CARRIED.take() else {
            return;
        };
        if from == c.key {
            return moved(&c, view, id, (pane, position));
        }
        arrived(&c, (view, page), (from, id), (pane, position));
    });
    wire_create_window(ctx, view);
}

fn wire_create_window(ctx: &Rc<WindowCtx>, view: &adw::TabView) {
    let weak = Rc::downgrade(ctx);
    view.connect_create_window(move |view| {
        if let Some(landed) = CLAIMED.take() {
            glib::idle_add_local_once(landed);
            return Some(view.clone());
        }
        let c = live(&weak)?;
        let id = view.selected_page().as_ref().and_then(page_session)?;
        glib::idle_add_local_once(move || torn_out(&c, id));
        None
    });
}

pub fn live(weak: &Weak<WindowCtx>) -> Option<Rc<WindowCtx>> {
    weak.upgrade().filter(|c| !c.shell.syncing.get())
}

fn moved(ctx: &Rc<WindowCtx>, view: &adw::TabView, id: SessionId, (pane, position): (PaneId, i32)) {
    let mut s = ctx.state.borrow_mut();
    if move_page(&mut s.desk.workspace, id, pane, position as usize) {
        s.relayout();
    }
    drop(s);
    let (c, view) = (Rc::clone(ctx), view.clone());
    glib::idle_add_local_once(move || {
        refresh(&c);
        focus_selected(&view);
    });
}

fn focus_selected(view: &adw::TabView) {
    let Some(page) = view.selected_page() else {
        return;
    };
    match page_term(&page) {
        Some(term) => term.grab_focus(),
        None => page.child().child_focus(gtk::DirectionType::TabForward),
    };
}

fn arrived(
    ctx: &Rc<WindowCtx>,
    (view, page): (&adw::TabView, &adw::TabPage),
    (from, id): (WindowKey, SessionId),
    (pane, position): (PaneId, i32),
) {
    let Some(fleet) = ctx.fleet.upgrade() else {
        return;
    };
    if let Ok(fleet) = fleet.try_borrow()
        && let Some(source) = fleet.window(from)
    {
        let mut source = source.state.borrow_mut();
        carry_tab(
            &mut source,
            &mut ctx.state.borrow_mut(),
            id,
            (pane, position as usize),
        );
    }
    let (c, view, page) = (Rc::clone(ctx), view.clone(), page.clone());
    glib::idle_add_local_once(move || {
        c.shell.syncing.set(true);
        if (0..view.n_pages()).any(|i| view.nth_page(i) == page) {
            view.close_page(&page);
        }
        c.shell.syncing.set(false);
        refresh(&c);
        focus_selected(&view);
        if let Some(fleet) = c.fleet.upgrade()
            && let Some(source) = fleet.borrow().window(from)
        {
            (source.refresh)();
        }
        settle_now(&c);
    });
}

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
