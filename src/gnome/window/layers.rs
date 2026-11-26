use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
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
}

fn theme_and_maximize_signals(ctx: &Rc<WindowCtx>) {
    let weak = Rc::downgrade(ctx);
    adw::StyleManager::default().connect_dark_notify(move |mgr| {
        if let Some(c) = weak.upgrade()
            && mgr.system_supports_color_schemes()
        {
            let app = if mgr.is_dark() {
                Appearance::Dark
            } else {
                Appearance::Light
            };
            c.state.borrow_mut().set_appearance(app);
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
