use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Edit;
use trame::theme::{Emblem, Letters};
use trame::ui::frame::EditTarget;
use trame::workspace::InstanceId;

use super::files::pick_image;
use super::{commit, grid, heading, section, sheet, then_close};
use crate::gnome::sidebar::icon_name;
use crate::gnome::window::WindowCtx;

pub fn open(ctx: &Rc<WindowCtx>, id: InstanceId) {
    let target = EditTarget::Instance(id);
    let (strings, current) = {
        let state = ctx.state.borrow();
        (state.desk.strings, state.desk.emblem_of(target))
    };
    let page = adw::PreferencesPage::new();
    let flow = grid();
    section(&page, &[flow.upcast_ref()]);
    let shown = match current {
        Some(Emblem::Letters(l)) => l.to_string(),
        _ => String::new(),
    };
    let letters = adw::EntryRow::builder()
        .title(heading(strings.letters_or_image))
        .text(&shown)
        .show_apply_button(true)
        .build();
    let image = adw::ActionRow::builder()
        .title(strings.image)
        .activatable(true)
        .build();
    image.add_prefix(&gtk::Image::from_icon_name("image-x-generic-symbolic"));
    section(&page, &[letters.upcast_ref(), image.upcast_ref()]);
    let dialog = sheet(strings.change_icon, &page);
    for emblem in Emblem::ALL {
        let picked = current == Some(emblem);
        flow.append(&emblem_button(ctx, &dialog, target, emblem, picked));
    }
    wire_letters(ctx, &dialog, &letters, target);
    let pick = then_close(ctx, &dialog, move |c| pick_image(c, id));
    image.connect_activated(move |_| pick());
    dialog.present(Some(&ctx.window));
}

fn emblem_button(
    ctx: &Rc<WindowCtx>,
    dialog: &adw::Dialog,
    target: EditTarget,
    emblem: Emblem,
    picked: bool,
) -> gtk::ToggleButton {
    let name = String::from(emblem);
    let button = gtk::ToggleButton::builder()
        .icon_name(icon_name(emblem).unwrap_or_default())
        .tooltip_text(&name)
        .active(picked)
        .css_classes(["flat"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(&name)]);
    let pick = then_close(ctx, dialog, move |c| {
        commit(c, |s| s.edit(target, Edit::Emblem(emblem)));
    });
    button.connect_clicked(move |_| pick());
    button
}

fn wire_letters(
    ctx: &Rc<WindowCtx>,
    dialog: &adw::Dialog,
    letters: &adw::EntryRow,
    target: EditTarget,
) {
    let (weak, shut) = (Rc::downgrade(ctx), dialog.clone());
    letters.connect_apply(move |row| {
        let Some(edit) = letters_edit(&row.text()) else {
            return row.add_css_class("error");
        };
        shut.close();
        if let Some(c) = weak.upgrade() {
            commit(&c, |s| s.edit(target, edit));
        }
    });
}

pub fn letters_edit(text: &str) -> Option<Edit> {
    Letters::parse(text).map(|l| Edit::Emblem(Emblem::Letters(l)))
}
