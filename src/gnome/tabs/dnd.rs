use std::cell::Cell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use trame::host::key::WindowKey;
use trame::session::SessionId;
use trame::workspace::PaneId;

use super::carry::{carry_tab, move_page};
use super::pages::{page_session, page_term};
use crate::gnome::fleet::OpenSpec;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

thread_local! {
    static CARRIED: Cell<Option<(WindowKey, SessionId)>> = const { Cell::new(None) };
}

pub fn wire(ctx: &Rc<WindowCtx>, view: &adw::TabView, pane: PaneId) {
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
    let weak = Rc::downgrade(ctx);
    view.connect_create_window(move |view| {
        let c = live(&weak)?;
        let id = view.selected_page().as_ref().and_then(page_session)?;
        glib::idle_add_local_once(move || torn_out(&c, id));
        None
    });
}

fn live(weak: &Weak<WindowCtx>) -> Option<Rc<WindowCtx>> {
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
    if let Some(term) = view.selected_page().as_ref().and_then(page_term) {
        term.grab_focus();
    }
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

fn torn_out(ctx: &Rc<WindowCtx>, id: SessionId) {
    let torn = {
        let mut s = ctx.state.borrow_mut();
        if !s.desk.can_tear(id) {
            return;
        }
        let torn = s.desk.tear_tab(id);
        s.apply(torn.effects);
        torn.value
    };
    refresh(ctx);
    if let (Some(torn), Some(fleet)) = (torn, ctx.fleet.upgrade()) {
        fleet.borrow_mut().open_carried(OpenSpec::Torn(torn));
    }
    settle_now(ctx);
}
