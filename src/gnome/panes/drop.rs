use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib, graphene};
use trame::geometry::{Point, Rect};
use trame::ui::drop::DropMark;
use trame::workspace::{DropTarget, InstanceId, PaneId};

use super::mark::{Spot, bar_target, body_target, tab_rects};

type FindSpot =
    dyn Fn(&WindowCtx, &gtk::DropTarget, f64, f64) -> Option<(DropTarget, Option<DropMark>)>;
use super::session_at;
use crate::gnome::input::file_drop::apply_file_drop;
use crate::gnome::tabs::{fits, land, tab_types};
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::refresh;

pub fn attach_drop(ctx: &Rc<WindowCtx>) {
    super::mark::attach(ctx);
    super::handle::wire_escape(ctx);
    let drop_target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let weak = Rc::downgrade(ctx);
    drop_target.connect_drop(move |_, val, x, y| {
        let Some(c) = weak
            .upgrade()
            .filter(|c| c.window.visible_dialog().is_none())
        else {
            return false;
        };
        let Ok(list) = val.get::<gdk::FileList>() else {
            return false;
        };
        let files: Vec<_> = list
            .files()
            .into_iter()
            .filter_map(|f: gio::File| f.path())
            .collect();
        let refs: Vec<&Path> = files.iter().map(Path::new).collect();
        let at = graphene::Point::new(x as f32, y as f32);
        let at = c.window.compute_point(&c.stack, &at);
        let stack = c.stack.upcast_ref();
        let tab = at.and_then(|at| session_at(stack, at.x().into(), at.y().into()));
        let mut s = c.state.borrow_mut();
        let inst = s.desk.workspace.active_instance();
        let pane = tab.and_then(|(id, ..)| inst?.find(id));
        let ok = apply_file_drop(&mut s, pane, &refs);
        drop(s);
        if ok {
            refresh(&c);
            if !c.window.is_active() {
                c.window.present();
            }
        }
        ok
    });
    ctx.window.add_controller(drop_target);
}

pub fn wire_body_drop(ctx: &Rc<WindowCtx>, view: &adw::TabView, pane: PaneId) {
    let spot = move |instance, body: &gtk::Widget, at| {
        let size = Rect::new(0.0, 0.0, body.width() as f32, body.height() as f32);
        body_target(instance, pane, size, at)
    };
    wire_target(ctx, view.upcast_ref(), &tab_types(), spot);
}

pub fn wire_bar_drop(ctx: &Rc<WindowCtx>, bar: &adw::TabBar, pane: PaneId) {
    let spot = move |instance, bar: &gtk::Widget, at| {
        let tabs = tab_rects(bar);
        bar_target(instance, pane, &tabs, at)
    };
    wire_target(ctx, bar.upcast_ref(), &[gtk::Widget::static_type()], spot);
}

fn wire_target(
    ctx: &Rc<WindowCtx>,
    widget: &gtk::Widget,
    types: &[glib::Type],
    spot: impl Fn(InstanceId, &gtk::Widget, Point) -> Spot + 'static,
) {
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::MOVE);
    target.set_types(types);
    target.set_propagation_phase(gtk::PropagationPhase::Capture);
    let spot: Rc<FindSpot> = Rc::new(
        move |c: &WindowCtx, target: &gtk::DropTarget, x: f64, y: f64| {
            let instance = c.state.borrow().desk.workspace.active_instance()?.id;
            let widget = target.widget()?;
            let found = spot(instance, &widget, Point::new(x as f32, y as f32));
            found.map(|(to, mark)| (to, super::mark::to_layer(c, &widget, mark)))
        },
    );
    let (weak, find) = (Rc::downgrade(ctx), Rc::clone(&spot));
    target.connect_motion(move |target, x, y| {
        let Some(c) = weak.upgrade() else {
            return gdk::DragAction::empty();
        };
        let found = find(&c, target, x, y).filter(|(to, _)| fits(&c, *to));
        super::mark::show(&c, found.and_then(|(_, mark)| mark));
        gdk::DragAction::MOVE
    });
    wire_leave_and_drop(ctx, &target, spot);
    widget.add_controller(target);
}

fn wire_leave_and_drop(ctx: &Rc<WindowCtx>, target: &gtk::DropTarget, spot: Rc<FindSpot>) {
    let weak = Rc::downgrade(ctx);
    target.connect_leave(move |_| {
        if let Some(c) = weak.upgrade() {
            super::mark::show(&c, None);
        }
    });
    let weak = Rc::downgrade(ctx);
    target.connect_drop(move |target, _, x, y| {
        let Some(c) = weak.upgrade() else {
            return false;
        };
        super::mark::show(&c, None);
        spot(&c, target, x, y).is_some_and(|(to, _)| land(&c, target, to))
    });
}
