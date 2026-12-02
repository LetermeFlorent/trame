use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::theme::Appearance;

use super::WindowCtx;
use super::timer::{refresh, settle_now};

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
    ctx.window.connect_is_active_notify(move |win| {
        if let Some(c) = weak.upgrade() {
            let focused = win.is_active();
            c.state.borrow_mut().focused = focused;
            if focused {
                c.notices.borrow_mut().clear(Some(&c.app));
            }
            refresh(&c);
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

fn sync_shown(c: &Rc<WindowCtx>) {
    let surface = c.window.surface().and_downcast::<gdk::Toplevel>();
    let state = surface.map_or(gdk::ToplevelState::empty(), |s| s.state());
    if c.state.borrow_mut().set_shown(c.window.is_visible(), state) {
        refresh(c);
        settle_now(c);
    }
}

fn theme_and_maximize_signals(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    adw::StyleManager::default().connect_dark_notify(move |mgr| {
        if let Some(c) = weak.upgrade()
            && mgr.system_supports_color_schemes()
        {
            let appearance = if mgr.is_dark() {
                Appearance::Dark
            } else {
                Appearance::Light
            };
            c.state.borrow_mut().set_appearance(appearance);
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
