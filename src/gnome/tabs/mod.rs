mod adding;
mod bar;
mod carry;
mod dnd;
mod lone;
mod offline;
mod outside;
mod pages;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use trame::session::SessionId;
use trame::workspace::PaneId;

use super::actions::tab_menu;
use super::window::WindowCtx;
use super::window::timer::{commit, relayout, settle_now};

pub use carry::{CARRIED, carry_from, fits, land, tab_types};
pub use dnd::live;
pub use lone::{hand_out, torn_out};
pub use outside::{dropped_outside, watch_outside};
use pages::{HostBadge, page_session};

pub struct Leaf {
    pub widget: gtk::Box,
    view: adw::TabView,
    bar: adw::TabBar,
    host: HostBadge,
    ctx: Weak<WindowCtx>,
    painted: RefCell<Option<pages::TabLook>>,
}

impl Leaf {
    pub fn new(ctx: &Rc<WindowCtx>, pane: PaneId) -> Self {
        let view = adw::TabView::builder()
            .vexpand(true)
            .shortcuts(adw::TabViewShortcuts::NONE)
            .build();
        let bar = adw::TabBar::builder()
            .view(&view)
            .autohide(false)
            .expand_tabs(false)
            .build();
        let host = HostBadge::new();
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        actions.append(&host.widget);
        actions.append(&adding::buttons(ctx, pane));
        bar.set_end_action_widget(Some(&actions));
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.append(&bar);
        widget.append(&view);
        wire_selection(ctx, &view);
        wire_close(ctx, &view);
        wire_menu(ctx, &view);
        dnd::wire(ctx, &view, pane);
        bar::wire_bar(ctx, &bar, &view, pane);
        Self {
            widget,
            view,
            bar,
            host,
            ctx: Rc::downgrade(ctx),
            painted: RefCell::new(None),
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
        relayout(&c, |s| s.desk.workspace.activate_tab(id));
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

pub fn open_editor(ctx: &Rc<WindowCtx>, path: PathBuf) {
    relayout(ctx, |s| match s.desk.workspace.editor_tab(&path) {
        Some(id) => s.desk.workspace.activate_tab(id),
        None => {
            let id = s.desk.sessions.reserve();
            s.desk.workspace.open_editor(id, path);
        }
    });
    settle_now(ctx);
}

pub fn close_tab(ctx: &Rc<WindowCtx>, id: SessionId) {
    let exiting = ctx.exiting();
    commit(ctx, |s| {
        let effects = s.desk.close_tab(exiting, id);
        s.apply(effects);
    });
}
