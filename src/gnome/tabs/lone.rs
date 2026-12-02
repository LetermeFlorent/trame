use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::session::SessionId;

use super::carry::CARRIED;
use super::pages::page_session;
use crate::gnome::fleet::OpenSpec;
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

pub fn wire_lone_drag(ctx: &Rc<WindowCtx>, view: &adw::TabView, bar: &adw::TabBar) {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    claim_before_reorder(&source, view);
    let (weak, view) = (Rc::downgrade(ctx), view.clone());
    source.connect_prepare(move |source, x, y| {
        let c = weak.upgrade().filter(|_| view.n_pages() == 1)?;
        let tab = tab_at(source.widget()?, x, y)?;
        let id = view.selected_page().as_ref().and_then(page_session)?;
        CARRIED.set(Some((c.key, id)));
        source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&tab))), 0, 0);
        Some(gdk::ContentProvider::for_value(&tab.to_value()))
    });
    let weak = Rc::downgrade(ctx);
    source.connect_drag_cancel(move |_, _, reason| {
        let carried = CARRIED.take();
        let c = weak
            .upgrade()
            .filter(|_| reason == gdk::DragCancelReason::NoTarget);
        if let (Some(c), Some((key, id))) = (c, carried)
            && key == c.key
        {
            glib::idle_add_local_once(move || torn_out(&c, id));
        }
        false
    });
    source.connect_drag_end(|_, _, _| CARRIED.set(None));
    bar.add_controller(source);
}

fn claim_before_reorder(source: &gtk::DragSource, view: &adw::TabView) {
    let start = Rc::new(Cell::new(None));
    let (armed, view) = (Rc::clone(&start), view.clone());
    source.connect_begin(move |source, seq| {
        let at = source.point(seq).filter(|_| view.n_pages() == 1);
        let on_tab = |(x, y)| source.widget().and_then(|bar| tab_at(bar, x, y));
        armed.set(at.filter(|at| on_tab(*at).is_some()));
    });
    source.connect_update(move |source, seq| {
        let (Some((x0, y0)), Some((x, y))) = (start.get(), source.point(seq)) else {
            return;
        };
        let Some(bar) = source.widget() else {
            return;
        };
        let threshold = f64::from(bar.settings().gtk_dnd_drag_threshold());
        if (x - x0).hypot(y - y0) >= threshold {
            start.set(None);
            source.set_state(gtk::EventSequenceState::Claimed);
        }
    });
}

fn tab_at(bar: gtk::Widget, x: f64, y: f64) -> Option<gtk::Widget> {
    let mut picked = bar.pick(x, y, gtk::PickFlags::DEFAULT);
    while let Some(widget) = picked {
        if widget.type_().name() == "AdwTab" {
            return Some(widget);
        }
        picked = widget.parent().filter(|p| *p != bar);
    }
    None
}

pub fn torn_out(ctx: &Rc<WindowCtx>, id: SessionId) {
    if !ctx.state.borrow().desk.can_tear(id) {
        return;
    }
    hand_out(ctx, |s| {
        let torn = s.desk.tear_tab(id);
        s.apply(torn.effects);
        torn.value.map(OpenSpec::Torn)
    });
}

pub fn hand_out(ctx: &Rc<WindowCtx>, take: impl FnOnce(&mut WindowState) -> Option<OpenSpec>) {
    let spec = take(&mut ctx.state.borrow_mut());
    refresh(ctx);
    if let (Some(spec), Some(fleet)) = (spec, ctx.fleet.upgrade()) {
        fleet.borrow_mut().open_carried(spec);
    }
    settle_now(ctx);
}
