mod connections;
pub mod density;
mod display;
mod general;
pub mod hosts;
mod instances;
mod keys;
mod rows;
mod stats;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::gnome::dialogs::on_return;
use crate::gnome::window::WindowCtx;
use rows::RowSync;

const WIDTH: i32 = 740;
const HEIGHT: i32 = 500;

pub fn install(ctx: &Rc<WindowCtx>) {
    density::apply(ctx.state.borrow().desk.preferences.density);
    let action = gio::SimpleAction::new("preferences", None);
    let weak = Rc::downgrade(ctx);
    action.connect_activate(move |_, _| {
        if let Some(c) = weak.upgrade() {
            open(&c, None);
        }
    });
    ctx.window.add_action(&action);
    let shortcuts = gio::SimpleAction::new("shortcuts", None);
    let weak = Rc::downgrade(ctx);
    shortcuts.connect_activate(move |_, _| {
        if let Some(c) = weak.upgrade() {
            keys::show(&c);
        }
    });
    ctx.window.add_action(&shortcuts);
}

pub fn open(ctx: &Rc<WindowCtx>, shown: Option<glib::GString>) {
    let (strings, platform) = {
        let s = ctx.state.borrow();
        (s.desk.strings, s.metrics.platform)
    };
    let dialog = adw::PreferencesDialog::builder()
        .title(strings.settings)
        .search_enabled(true)
        .content_width(WIDTH)
        .content_height(HEIGHT)
        .build();
    let rows = RowSync::new(ctx, &dialog);
    let pages = [
        general::general(&rows, strings),
        display::display(&rows, strings),
        display::system(&rows, strings),
        connections::page(&rows, strings),
        keys::editable(&rows, keys::KeyLabels { strings, platform }),
    ];
    pages.iter().for_each(|page| dialog.add(page));
    if let Some(name) = shown {
        dialog.set_visible_page_name(&name);
    }
    rows.sync();
    let again = Rc::downgrade(&rows);
    on_return(ctx, dialog.upcast_ref(), move || {
        if let Some(rows) = again.upgrade() {
            rows.sync();
        }
    });
    let kept = Rc::clone(&rows);
    dialog.connect_closed(move |_| kept.clear());
    dialog.present(Some(&ctx.window));
}

fn reopen(ctx: &Rc<WindowCtx>, dialog: &adw::PreferencesDialog) {
    let shown = dialog.visible_page_name();
    let (ctx, dialog) = (Rc::downgrade(ctx), dialog.clone());
    glib::idle_add_local_once(move || {
        dialog.force_close();
        if let Some(ctx) = ctx.upgrade() {
            open(&ctx, shown);
        }
    });
}

fn page(
    name: &str,
    (title, icon): (&str, &str),
    groups: &[adw::PreferencesGroup],
) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title(title)
        .icon_name(icon)
        .build();
    page.set_name(Some(name));
    groups.iter().for_each(|group| page.add(group));
    page
}

pub fn group(title: Option<&str>, rows: &[gtk::Widget]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    if let Some(title) = title {
        group.set_title(&crate::gnome::dialogs::heading(title));
    }
    rows.iter().for_each(|row| group.add(row));
    group
}

pub fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tip)
        .valign(gtk::Align::Center)
        .build();
    button.add_css_class("flat");
    button.update_property(&[gtk::accessible::Property::Label(tip)]);
    button
}
