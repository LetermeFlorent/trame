use std::cell::Cell;

use adw::prelude::*;
use gtk::gdk;
use trame::session::SessionId;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::ui::frame::SidebarItem;

use super::{
    Handler, ROW_SPACING, RowAction, asks_mark, close_button, emit, name_label, row_ends,
    show_mark, wire_row,
};
use crate::gnome::sidebar::emblem::{icon_name, restyle};
use crate::gnome::sidebar::weave::Slot;

const INDENT: i32 = 16;
const ICON_WIDTH: i32 = 18;
const WEAVE_SIZE: i32 = 14;
const LETTERS_CLASS: &str = "trame-letters";

type Look = (Option<Swatch>, Option<Emblem>, Appearance);

pub struct TabRow {
    pub widget: gtk::ListBoxRow,
    pub id: SessionId,
    pub(super) slot: Slot,
    mark: gtk::Label,
    icon: gtk::Image,
    letters: gtk::Label,
    name: gtk::Label,
    look: Cell<Option<Look>>,
}

fn close_on_middle_click(widget: &gtk::ListBoxRow, item: SidebarItem, handler: &Handler) {
    let middle = gtk::GestureClick::builder()
        .button(gdk::BUTTON_MIDDLE)
        .build();
    let on_close = handler.clone();
    middle.connect_released(move |gesture, _, _, _| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        emit(&on_close, RowAction::Close(item));
    });
    widget.add_controller(middle);
}

impl TabRow {
    pub fn new(id: SessionId, handler: &Handler) -> Self {
        let item = SidebarItem::Tab(id);
        let icon = gtk::Image::builder().width_request(ICON_WIDTH).build();
        let letters = gtk::Label::builder().width_request(ICON_WIDTH).build();
        letters.add_css_class(LETTERS_CLASS);
        icon.set_margin_start(INDENT);
        letters.set_margin_start(INDENT);
        let name = name_label();
        let close = close_button(item, handler);
        let mark = asks_mark();
        let slot = Slot::new(&mark, WEAVE_SIZE);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        line.append(&icon);
        line.append(&letters);
        line.append(&name);
        line.append(&row_ends(&close, slot.widget()));
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        wire_row(
            &widget,
            close.upcast_ref(),
            slot.widget().upcast_ref(),
            item,
            handler,
        );
        close_on_middle_click(&widget, item, handler);
        Self {
            widget,
            id,
            slot,
            mark,
            icon,
            letters,
            name,
            look: Cell::new(None),
        }
    }

    pub fn paint(&self, look: Look, class: impl Fn(Swatch) -> String) {
        if self.look.replace(Some(look)) == Some(look) {
            return;
        }
        let (color, emblem, _) = look;
        let class = color.map(class);
        let icon = icon_name(emblem.unwrap_or(Emblem::Terminal));
        self.icon.set_icon_name(icon);
        self.icon.set_visible(icon.is_some());
        self.letters.set_visible(icon.is_none());
        if let Some(Emblem::Letters(letters)) = emblem {
            self.letters.set_text(&letters.to_string());
        }
        restyle(&self.icon, class.as_deref());
        restyle(&self.letters, class.as_deref());
        restyle(self.slot.widget(), class.as_deref());
    }

    pub fn update(&self, title: &str, working: bool, asks: bool, question: Option<&str>) {
        self.slot.set_working(working && !asks);
        show_mark(&self.mark, asks, question);
        if self.widget.tooltip_text().as_deref() != question {
            self.widget.set_tooltip_text(question);
        }
        if self.name.text().as_str() != title {
            self.name.set_text(title);
        }
    }
}
