mod color;
pub mod confirm;
mod create;
mod files;
mod icon;
mod rename;
mod ssh;
#[cfg(test)]
mod tests;

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use gtk::{gdk, glib};
use trame::theme::{Swatch, Theme};
use trame::ui::frame::{EditTarget, MenuEntry};

use crate::gnome::pixels;
use crate::gnome::prefs::icon_button;
use crate::gnome::shell::sentence;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::commit;

pub use create::new_file;
pub use files::choose_folder;

const SHEET_WIDTH: i32 = 380;
const GRID_MIN_COLUMNS: u32 = 5;
const GRID_MAX_COLUMNS: u32 = 9;
const GRID_GAP: u32 = 6;
const CHIP_SIZE: i32 = 32;

thread_local! {
    static CHIPS: RefCell<Option<(gtk::CssProvider, String)>> = const { RefCell::new(None) };
}

pub fn open(ctx: &Rc<WindowCtx>, target: EditTarget, entry: MenuEntry) {
    match (entry, target) {
        (MenuEntry::Rename, _) => rename::open(ctx, target),
        (MenuEntry::Color, _) => color::open(ctx, target),
        (MenuEntry::Icon, EditTarget::Instance(id)) => icon::open(ctx, id),
        (MenuEntry::Folder, _) => files::change_folder(ctx, target),
        (MenuEntry::Ssh, _) => ssh::open(ctx, target),
        _ => {}
    }
}

fn sheet(title: &str, page: &adw::PreferencesPage) -> adw::Dialog {
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(page));
    adw::Dialog::builder()
        .title(title)
        .content_width(SHEET_WIDTH)
        .child(&view)
        .build()
}

fn section(page: &adw::PreferencesPage, rows: &[&gtk::Widget]) {
    let group = adw::PreferencesGroup::new();
    rows.iter().for_each(|row| group.add(*row));
    page.add(&group);
}

fn then_close(
    ctx: &Rc<WindowCtx>,
    dialog: &adw::Dialog,
    run: impl Fn(&Rc<WindowCtx>) + 'static,
) -> impl Fn() + 'static {
    let (weak, dialog) = (Rc::downgrade(ctx), dialog.clone());
    move || {
        dialog.close();
        if let Some(c) = weak.upgrade() {
            run(&c);
        }
    }
}

pub fn heading(text: &str) -> String {
    sentence(&text.to_lowercase())
}

fn grid() -> gtk::FlowBox {
    gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(GRID_MIN_COLUMNS)
        .max_children_per_line(GRID_MAX_COLUMNS)
        .column_spacing(GRID_GAP)
        .row_spacing(GRID_GAP)
        .build()
}

fn chip(theme: &Theme, swatch: Option<Swatch>, selected: bool, tip: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .css_classes(["circular", "trame-chip"])
        .tooltip_text(tip)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(tip)]);
    match swatch {
        Some(swatch) => button.add_css_class(&chip_class(theme, swatch)),
        None => button.set_icon_name("action-unavailable-symbolic"),
    }
    if selected {
        button.set_icon_name("object-select-symbolic");
    }
    button
}

fn chip_class(theme: &Theme, swatch: Swatch) -> String {
    let color = theme.swatch(swatch);
    let hex = |[r, g, b]: [u8; 3]| format!("{r:02x}{g:02x}{b:02x}");
    let (fill, ink) = (hex(color.to_rgb8()), hex(color.ink().to_rgb8()));
    let class = format!("trame-chip-{fill}");
    let rule = format!("button.{class} {{ background: #{fill}; color: #{ink}; }}\n");
    CHIPS.with_borrow_mut(|chips| {
        let (provider, css) = chips.get_or_insert_with(attach_chips);
        if !css.contains(&rule) {
            css.push_str(&rule);
            provider.load_from_string(css);
        }
    });
    class
}

fn attach_chips() -> (gtk::CssProvider, String) {
    let provider = gtk::CssProvider::new();
    let mut scales = vec![1.0];
    if let Some(display) = gdk::Display::default() {
        let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
        gtk::style_context_add_provider_for_display(&display, &provider, priority);
        scales = pixels::display_scales(&display);
    }
    let size = pixels::css_px(CHIP_SIZE, &scales);
    let css =
        format!("button.trame-chip {{ min-width: {size}; min-height: {size}; padding: 0; }}\n");
    (provider, css)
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
