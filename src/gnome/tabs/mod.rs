mod adding;
mod carry;
mod dnd;
mod offline;
mod pages;
#[cfg(test)]
mod tests;

use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use trame::session::SessionId;
use trame::workspace::PaneId;

use super::actions::tab_menu;
use super::window::WindowCtx;
use super::window::timer::{refresh, settle_now};

use pages::page_session;

pub struct Leaf {
    pub widget: gtk::Box,
    view: adw::TabView,
    ctx: Weak<WindowCtx>,
}

impl Leaf {
    pub fn new(ctx: &Rc<WindowCtx>, pane: PaneId) -> Self {
        let view = adw::TabView::builder()
            .vexpand(true)
            .shortcuts(adw::TabViewShortcuts::NONE)
            .build();
        let bar = adw::TabBar::builder().view(&view).autohide(false).build();
        bar.set_end_action_widget(Some(&adding::buttons(ctx, pane)));
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.append(&bar);
        widget.append(&view);
        wire_selection(ctx, &view);
        wire_close(ctx, &view);
        wire_menu(ctx, &view);
        dnd::wire(ctx, &view, pane);
        Self {
            widget,
            view,
            ctx: Rc::downgrade(ctx),
        }
    }
}

fn wire_selection(ctx: &Rc<WindowCtx>, view: &adw::TabView) {
    let weak = Rc::downgrade(ctx);
    view.connect_selected_page_notify(move |view| {
        let idle = |c: &Rc<WindowCtx>| !c.shell.syncing.get() && !view.is_transferring_page();
        let Some(c) = weak.upgrade().filter(idle) else {
            return;
        };
        let Some(id) = view.selected_page().as_ref().and_then(page_session) else {
            return;
        };
        let mut s = c.state.borrow_mut();
        s.desk.workspace.activate_tab(id);
        s.relayout();
        drop(s);
        refresh(&c);
    });
}

fn wire_menu(ctx: &Rc<WindowCtx>, view: &adw::TabView) {
    view.set_menu_model(Some(&tab_menu(ctx.state.borrow().desk.strings)));
    let weak = Rc::downgrade(ctx);
    view.connect_setup_menu(move |_, page| {
        let id = page.and_then(page_session);
        if let (Some(c), Some(id)) = (weak.upgrade(), id) {
            c.menu_tab.set(Some(id));
        }
    });
}

fn wire_close(ctx: &Rc<WindowCtx>, view: &adw::TabView) {
    let weak = Rc::downgrade(ctx);
    view.connect_close_page(move |view, page| {
        let Some(c) = weak.upgrade().filter(|c| !c.shell.syncing.get()) else {
            return glib::Propagation::Proceed;
        };
        view.close_page_finish(page, false);
        if let Some(id) = page_session(page) {
            glib::idle_add_local_once(move || close_tab(&c, id));
        }
        glib::Propagation::Stop
    });
}

fn close_tab(ctx: &Rc<WindowCtx>, id: SessionId) {
    let exiting = ctx.fleet.upgrade().is_some_and(|f| f.borrow().exiting);
    let mut s = ctx.state.borrow_mut();
    let effects = s.desk.close_tab(exiting, id);
    s.apply(effects);
    drop(s);
    refresh(ctx);
    settle_now(ctx);
}
