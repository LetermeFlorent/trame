use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use super::WindowCtx;
use super::setup::current_appearance;
use super::timer::{refresh, settle_now};
use crate::gnome::notify;

pub fn wire_picture(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.picture.on_state(move |open| {
        if let Some(c) = weak.upgrade() {
            c.state.borrow_mut().picture_open = open;
            refresh(&c);
        }
    });
}

pub fn window_signals(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.window.connect_close_request(move |_| {
        if let Some(c) = weak.upgrade() {
            c.state.borrow_mut().ask_close(trame::desk::Closing::Window);
            refresh(&c);
            settle_now(&c);
        }
        glib::Propagation::Stop
    });
    let weak = Rc::downgrade(ctx);
    ctx.window.connect_is_active_notify(move |_| {
        if let Some(c) = weak.upgrade() {
            sync_focus(&c);
        }
    });
    theme_and_maximize_signals(ctx);
    visibility_signals(ctx);
}

fn visibility_signals(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    ctx.window.connect_realize(move |win| {
        let Some(surface) = win.surface().and_downcast::<gdk::Toplevel>() else {
            return;
        };
        let weak = weak.clone();
        surface.connect_state_notify(move |_| {
            if let Some(c) = weak.upgrade() {
                sync_shown(&c);
                sync_focus(&c);
            }
        });
    });
    let weak = Rc::downgrade(ctx);
    ctx.window.connect_visible_notify(move |_| {
        if let Some(c) = weak.upgrade() {
            sync_shown(&c);
        }
    });
}

fn surface_state(c: &WindowCtx) -> gdk::ToplevelState {
    let surface = c.window.surface().and_downcast::<gdk::Toplevel>();
    surface.map_or(gdk::ToplevelState::empty(), |s| s.state())
}

fn sync_focus(c: &Rc<WindowCtx>) {
    let in_front = surface_state(c).contains(gdk::ToplevelState::FOCUSED);
    let focused = in_front || c.window.is_active();
    let before = std::mem::replace(&mut c.state.borrow_mut().focused, focused);
    if before == focused {
        return;
    }
    if focused {
        notify::seen(c);
    }
    refresh(c);
}

fn sync_shown(c: &Rc<WindowCtx>) {
    let state = surface_state(c);
    if c.state.borrow_mut().set_shown(c.window.is_visible(), state) {
        refresh(c);
        settle_now(c);
    }
}

fn theme_and_maximize_signals(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    adw::StyleManager::default().connect_dark_notify(move |_| {
        if let Some(c) = weak.upgrade() {
            c.state.borrow_mut().set_appearance(current_appearance());
            refresh(&c);
        }
    });
    let weak = Rc::downgrade(ctx);
    ctx.window.connect_maximized_notify(move |win| {
        if let Some(c) = weak.upgrade() {
            c.state.borrow_mut().maximized = win.is_maximized();
            c.state.borrow_mut().relayout();
            refresh(&c);
        }
    });
}
