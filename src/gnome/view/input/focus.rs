use gtk::prelude::*;

use super::mods;
use crate::gnome::view::{TermView, hover, live};

pub fn focus_watch(view: &TermView, im: &gtk::IMMulticontext) -> gtk::EventControllerFocus {
    let focus = gtk::EventControllerFocus::new();
    let entered_im = im.clone();
    let entered_view = view.downgrade();
    focus.connect_enter(move |focus| {
        entered_im.focus_in();
        if let Some(view) = entered_view.upgrade() {
            live::focused(&view);
        }
        if let Some(widget) = focus.widget() {
            widget.queue_draw();
        }
    });
    let left_im = im.clone();
    let left_view = view.downgrade();
    focus.connect_leave(move |focus| {
        left_im.focus_out();
        if let Some(view) = left_view.upgrade() {
            mods::clear_mods(&view);
            hover::clear_hover(&view);
        }
        if let Some(widget) = focus.widget() {
            widget.queue_draw();
        }
    });
    focus
}
