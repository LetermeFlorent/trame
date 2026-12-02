mod adding;
mod carry;
mod dnd;
mod lone;
mod offline;
mod pages;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::log_error;
use trame::session::SessionId;
use trame::ui::frame::{EditTarget, MenuEntry};
use trame::workspace::PaneId;

use super::actions::tab_menu;
use super::dialogs;
use super::window::WindowCtx;
use super::window::timer::{commit, relayout};

pub use carry::{CARRIED, carry_from, fits, land, tab_types};
pub use dnd::live;
pub use lone::{hand_out, torn_out};
use pages::{HostBadge, page_session};

const NEW_TAB: &str = "win.pane-new-tab";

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
        wire_bar(ctx, &bar, &view, pane);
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

#[derive(PartialEq)]
enum Spot {
    Tab,
    Control,
    Bar,
}

fn spot(bar: &gtk::Widget, x: f64, y: f64) -> Spot {
    let mut node = bar.pick(x, y, gtk::PickFlags::DEFAULT);
    while let Some(widget) = node {
        if &widget == bar {
            break;
        }
        if widget.type_().name() == "AdwTab" {
            return Spot::Tab;
        }
        if widget.is::<gtk::Button>() {
            return Spot::Control;
        }
        node = widget.parent();
    }
    Spot::Bar
}

fn wire_bar(ctx: &Rc<WindowCtx>, bar: &adw::TabBar, view: &adw::TabView, pane: PaneId) {
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_PRIMARY)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let weak = Rc::downgrade(ctx);
    let view = view.clone();
    click.connect_pressed(move |gesture, presses, x, y| {
        let (Some(c), Some(bar)) = (weak.upgrade(), gesture.widget()) else {
            return;
        };
        let control = gesture
            .current_event_state()
            .contains(gdk::ModifierType::CONTROL_MASK);
        match (spot(&bar, x, y), control, presses) {
            (Spot::Tab, true, _) => even_tabs(&c, pane),
            (Spot::Tab, false, 2) => rename_selected(&c, &view),
            (Spot::Bar, false, 2) => new_tab(&c, pane),
            _ => {}
        }
    });
    bar.add_controller(click);
}

fn even_tabs(c: &Rc<WindowCtx>, pane: PaneId) {
    commit(c, |s| {
        let instance = s.desk.workspace.active_instance();
        let first = instance.and_then(|i| i.panes.get(&pane)?.tabs.first().copied());
        if let Some(tab) = first {
            s.desk.workspace.toggle_even_tabs(tab);
        }
    });
}

fn rename_selected(c: &Rc<WindowCtx>, view: &adw::TabView) {
    if let Some(id) = view.selected_page().as_ref().and_then(page_session) {
        dialogs::open(c, EditTarget::Tab(id), MenuEntry::Rename);
    }
}

fn new_tab(c: &WindowCtx, pane: PaneId) {
    let target = pane.0.to_variant();
    let opened = WidgetExt::activate_action(&c.window, NEW_TAB, Some(&target));
    if let Err(error) = opened {
        log_error!("new tab action failed: {error}");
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

pub fn close_tab(ctx: &Rc<WindowCtx>, id: SessionId) {
    let exiting = ctx.exiting();
    commit(ctx, |s| {
        let effects = s.desk.close_tab(exiting, id);
        s.apply(effects);
    });
}
