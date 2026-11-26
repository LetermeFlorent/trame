use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::desk::{Confirm, Question};
use trame::locale::Strings;

use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{refresh, settle_now};

pub const CANCEL: &str = "cancel";
pub const CONFIRM: &str = "confirm";

pub fn sync(ctx: &Rc<WindowCtx>) {
    let question = {
        let mut s = ctx.state.borrow_mut();
        let question = s.desk.question();
        if question.is_none() {
            s.desk.closing = None;
        }
        question
    };
    let open = ctx.shell.confirm.borrow().clone();
    match (question, open) {
        (Some(q), None) => present(ctx, &q),
        (None, Some(dialog)) => {
            ctx.shell.confirm.replace(None);
            dialog.force_close();
        }
        _ => {}
    }
}

pub fn confirm_label(
    strings: &Strings,
    confirm: Confirm,
) -> (&'static str, adw::ResponseAppearance) {
    match confirm {
        Confirm::Close => (strings.close, adw::ResponseAppearance::Destructive),
        Confirm::Remove => (strings.remove, adw::ResponseAppearance::Destructive),
        Confirm::Restart => (strings.restart, adw::ResponseAppearance::Suggested),
        Confirm::Paste => (strings.paste, adw::ResponseAppearance::Suggested),
    }
}

fn present(ctx: &Rc<WindowCtx>, q: &Question) {
    let strings = ctx.state.borrow().desk.strings;
    let (label, look) = confirm_label(strings, q.confirm);
    let dialog = adw::AlertDialog::new(Some(&q.title), Some(&q.body));
    dialog.add_responses(&[(CANCEL, strings.cancel), (CONFIRM, label)]);
    dialog.set_response_appearance(CONFIRM, look);
    dialog.set_default_response(Some(CONFIRM));
    dialog.set_close_response(CANCEL);
    let weak = Rc::downgrade(ctx);
    dialog.connect_response(None, move |dialog, response| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        if c.shell.confirm.borrow().as_ref() != Some(dialog) {
            return;
        }
        c.shell.confirm.replace(None);
        let mut s = c.state.borrow_mut();
        let effects = s.desk.settle_closing(response == CONFIRM);
        s.apply(effects);
        drop(s);
        refresh(&c);
        settle_now(&c);
    });
    ctx.shell.confirm.replace(Some(dialog.clone()));
    dialog.present(Some(&ctx.window));
}

pub fn on_return(ctx: &Rc<WindowCtx>, dialog: &adw::Dialog, again: impl Fn() + 'static) {
    let (watched, again) = (dialog.downgrade(), Rc::new(again));
    let handler = ctx.window.connect_visible_dialog_notify(move |window| {
        let shown = watched.upgrade();
        if shown.is_some() && window.visible_dialog() == shown {
            let again = Rc::clone(&again);
            glib::idle_add_local_once(move || again());
        }
    });
    let (window, handler) = (ctx.window.clone(), RefCell::new(Some(handler)));
    dialog.connect_closed(move |_| {
        if let Some(handler) = handler.take() {
            window.disconnect(handler);
        }
    });
}
