use adw::prelude::*;
use gtk::pango;
use trame::locale::Strings;

use super::{MARGIN, pango_markup, scrolled};

const EDIT_ICON: &str = "document-edit-symbolic";
const EDIT: &str = "edit";
const PREVIEW: &str = "preview";

pub fn markdown_views(
    overlay: &gtk::Overlay,
    source: &gtk::Widget,
    text: &gtk::TextView,
    strings: &Strings,
) {
    let preview = preview_label();
    render(&preview, &text.buffer());
    let stack = gtk::Stack::new();
    stack.add_named(source, Some(EDIT));
    stack.add_named(&scrolled(&preview), Some(PREVIEW));
    stack.set_visible_child_name(PREVIEW);
    overlay.set_child(Some(&stack));
    let toggle = edit_toggle(strings);
    let text = text.clone();
    toggle.connect_toggled(move |toggle| {
        let editing = toggle.is_active();
        if !editing {
            render(&preview, &text.buffer());
        }
        stack.set_visible_child_name(if editing { EDIT } else { PREVIEW });
        if editing {
            text.grab_focus();
        }
    });
    overlay.add_overlay(&toggle);
}

fn preview_label() -> gtk::Label {
    gtk::Label::builder()
        .use_markup(true)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .selectable(true)
        .xalign(0.0)
        .yalign(0.0)
        .valign(gtk::Align::Start)
        .margin_start(MARGIN)
        .margin_end(MARGIN)
        .margin_top(MARGIN)
        .margin_bottom(MARGIN)
        .build()
}

fn edit_toggle(strings: &Strings) -> gtk::ToggleButton {
    gtk::ToggleButton::builder()
        .icon_name(EDIT_ICON)
        .tooltip_text(strings.edit_preview)
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(MARGIN)
        .margin_end(MARGIN)
        .css_classes(["osd", "circular"])
        .build()
}

fn render(preview: &gtk::Label, buffer: &gtk::TextBuffer) {
    let (start, end) = buffer.bounds();
    preview.set_markup(&pango_markup(&buffer.text(&start, &end, true)));
}
