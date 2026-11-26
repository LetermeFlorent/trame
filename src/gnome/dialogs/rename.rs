use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::desk::Edit;
use trame::ui::frame::EditTarget;

use super::commit;
use crate::gnome::window::WindowCtx;

const APPLY: &str = "apply";
const CANCEL: &str = "cancel";

pub fn open(ctx: &Rc<WindowCtx>, target: EditTarget) {
    let (strings, original) = {
        let state = ctx.state.borrow();
        (state.desk.strings, state.name_of(target))
    };
    let entry = gtk::Entry::builder()
        .text(&original)
        .activates_default(true)
        .build();
    entry.update_property(&[gtk::accessible::Property::Label(strings.rename)]);
    let dialog = adw::AlertDialog::new(Some(strings.rename), None);
    dialog.add_responses(&[(CANCEL, strings.cancel), (APPLY, strings.apply)]);
    dialog.set_response_appearance(APPLY, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(APPLY));
    dialog.set_close_response(CANCEL);
    dialog.set_extra_child(Some(&entry));
    let focus = entry.clone();
    let weak = Rc::downgrade(ctx);
    dialog.connect_response(Some(APPLY), move |_, _| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        let edit = Edit::Name {
            text: entry.text().into(),
            original: original.clone(),
        };
        commit(&c, |s| s.edit(target, edit));
    });
    dialog.present(Some(&ctx.window));
    glib::idle_add_local_once(move || {
        focus.grab_focus();
    });
}
