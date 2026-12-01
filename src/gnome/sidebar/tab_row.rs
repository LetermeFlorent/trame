use std::cell::Cell;

use adw::prelude::*;
use gtk::gdk;
use trame::session::SessionId;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::ui::frame::SidebarItem;

use super::emblem::{icon_name, restyle};
use super::row::{Handler, RowAction, close_button, emit, wire_row};
use super::weave::Slot;

const INDENT: i32 = 18;
const ROW_SPACING: i32 = 12;
const WEAVE_SIZE: i32 = 14;

pub struct TabRow {
    pub widget: gtk::ListBoxRow,
    pub id: SessionId,
    slot: Slot,
    icon: gtk::Image,
    name: gtk::Label,
    look: Cell<Option<(Option<Swatch>, Appearance)>>,
}

impl TabRow {
    pub fn new(id: SessionId, handler: &Handler) -> Self {
        let item = SidebarItem::Tab(id);
        let icon = gtk::Image::from_icon_name(icon_name(Emblem::Terminal).unwrap_or_default());
        let slot = Slot::new(&icon, WEAVE_SIZE);
        slot.widget().set_margin_start(INDENT);
        let name = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let close = close_button(item, handler);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        line.append(slot.widget());
        line.append(&name);
        line.append(&close);
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        wire_row(&widget, close.upcast_ref(), None, item, handler);
        let middle = gtk::GestureClick::builder()
            .button(gdk::BUTTON_MIDDLE)
            .build();
        let on_close = handler.clone();
        middle.connect_released(move |gesture, _, _, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            emit(&on_close, RowAction::Close(item));
        });
        widget.add_controller(middle);
        Self {
            widget,
            id,
            slot,
            icon,
            name,
            look: Cell::new(None),
        }
    }

    pub fn paint(&self, look: (Option<Swatch>, Appearance), class: impl Fn(Swatch) -> String) {
        if self.look.replace(Some(look)) != Some(look) {
            restyle(&self.icon, look.0.map(class).as_deref());
        }
    }

    pub fn update(&self, title: &str, working: bool, phase: f32) {
        self.slot.update(working, phase);
        if self.name.text().as_str() != title {
            self.name.set_text(title);
        }
    }
}
