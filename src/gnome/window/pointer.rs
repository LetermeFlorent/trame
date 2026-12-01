use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::geometry::Point;
use trame::session::SessionId;

use super::WindowCtx;
use super::timer::refresh;
use crate::gnome::input::scroll::scroll_lines;
use crate::gnome::input::update_modifiers;
use crate::gnome::panes::session_at;
use crate::gnome::shell::zoom_of;
use crate::gnome::state::WindowState;

pub(super) fn attach_pointer(ctx: &Rc<WindowCtx>) {
    let stack: &gtk::Widget = ctx.stack.upcast_ref();
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    let moved = Rc::downgrade(ctx);
    motion.connect_motion(move |ctrl, x, y| {
        if let Some(c) = moved.upgrade()
            && let Ok(mut s) = c.state.try_borrow_mut()
        {
            update_modifiers(&mut s, ctrl.current_event_state());
            s.pointer = Some(frame_point(&s, x, y));
        }
    });
    let left = Rc::downgrade(ctx);
    motion.connect_leave(move |_| {
        if let Some(c) = left.upgrade()
            && let Ok(mut s) = c.state.try_borrow_mut()
        {
            s.pointer = None;
        }
    });
    stack.add_controller(motion);
}

pub(super) fn frame_point(s: &WindowState, x: f64, y: f64) -> Point {
    let sc = s.window_scale.max(1.0);
    Point::new(x as f32 * sc, y as f32 * sc)
}

pub(super) fn attach_scroll(ctx: &Rc<WindowCtx>) {
    let flags = gtk::EventControllerScrollFlags::BOTH_AXES;
    let scroll = gtk::EventControllerScroll::new(flags);
    scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
    let target = Rc::downgrade(ctx);
    scroll.connect_scroll(move |ctrl, _, dy| {
        let Some(c) = target.upgrade() else {
            return glib::Propagation::Proceed;
        };
        if c.state.borrow().picture_open {
            return glib::Propagation::Proceed;
        }
        let pixel = ctrl.unit() == gdk::ScrollUnit::Surface;
        let mut s = c.state.borrow_mut();
        let Some(target) = s.pointer.and_then(|at| terminal_at(&c, &s, at)) else {
            return glib::Propagation::Proceed;
        };
        let dy = if pixel {
            dy as f32 / zoom_of(&c.stack)
        } else {
            dy as f32
        };
        scroll_lines(&mut s, dy, pixel, target);
        drop(s);
        refresh(&c);
        glib::Propagation::Stop
    });
    ctx.stack.add_controller(scroll);
}

fn terminal_at(ctx: &WindowCtx, s: &WindowState, at: Point) -> Option<(SessionId, Point)> {
    let sc = s.window_scale.max(1.0);
    let (x, y) = (f64::from(at.x / sc), f64::from(at.y / sc));
    let (id, x, y) = session_at(ctx.stack.upcast_ref(), x, y)?;
    Some((id, Point::new(x as f32, y as f32)))
}
