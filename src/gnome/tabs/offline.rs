use std::rc::Weak;

use adw::prelude::*;
use trame::desk::{Desk, Effects};
use trame::locale::Strings;
use trame::session::SessionId;

use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

pub const TERM: &str = "term";
const OFFLINE: &str = "offline";
const BUTTON_GAP: i32 = 12;

type Act = fn(&mut Desk, SessionId) -> Effects;

pub fn show(stack: &gtk::Stack, ctx: &Weak<WindowCtx>, id: SessionId, offline: bool) {
    let shown = stack.visible_child_name().as_deref() == Some(OFFLINE);
    if offline == shown {
        return;
    }
    if let Some(old) = stack.child_by_name(OFFLINE) {
        stack.remove(&old);
    }
    if !offline {
        stack.set_visible_child_name(TERM);
        return;
    }
    let Some(strings) = ctx.upgrade().map(|c| c.state.borrow().desk.strings) else {
        return;
    };
    stack.add_named(&status_page(ctx, id, strings), Some(OFFLINE));
    stack.set_visible_child_name(OFFLINE);
}

fn status_page(ctx: &Weak<WindowCtx>, id: SessionId, strings: &Strings) -> adw::StatusPage {
    let buttons = gtk::Box::new(gtk::Orientation::Vertical, BUTTON_GAP);
    buttons.set_halign(gtk::Align::Center);
    let reconnect = button(ctx, id, strings.reconnect, Desk::reconnect);
    reconnect.add_css_class("suggested-action");
    buttons.append(&reconnect);
    buttons.append(&button(ctx, id, strings.disconnect, Desk::disconnect));
    adw::StatusPage::builder()
        .icon_name("network-offline-symbolic")
        .title(strings.waiting_connection)
        .child(&buttons)
        .build()
}

fn button(ctx: &Weak<WindowCtx>, id: SessionId, label: &str, act: Act) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("pill");
    let ctx = ctx.clone();
    button.connect_clicked(move |_| {
        let Some(c) = ctx.upgrade() else {
            return;
        };
        let mut s = c.state.borrow_mut();
        let effects = act(&mut s.desk, id);
        s.apply(effects);
        drop(s);
        refresh(&c);
        settle_now(&c);
    });
    button
}
