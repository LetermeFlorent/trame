use adw::prelude::*;
use trame::session::SessionId;
use trame::theme::Emblem;
use trame::ui::frame::SidebarItem;

use super::emblem::icon_name;
use super::row::{Handler, close_button, wire_row};
use super::weave::Slot;

const INDENT: i32 = 18;
const ROW_SPACING: i32 = 12;
const WEAVE_SIZE: i32 = 14;

pub struct TabRow {
    pub widget: gtk::ListBoxRow,
    pub id: SessionId,
    slot: Slot,
    name: gtk::Label,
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
        Self {
            widget,
            id,
            slot,
            name,
        }
    }

    pub fn update(&self, title: &str, working: bool, phase: f32) {
        self.slot.update(working, phase);
        if self.name.text().as_str() != title {
            self.name.set_text(title);
        }
    }
}
