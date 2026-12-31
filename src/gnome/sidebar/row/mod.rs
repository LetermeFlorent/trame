mod chevron;
mod instance;
mod tab;

use std::cell::RefCell;
use std::rc::Rc;

use crate::gnome::sidebar::weave::Slot;
use adw::prelude::*;
use gtk::glib;
use trame::ui::frame::SidebarItem;
use trame::workspace::InstanceId;

pub use instance::InstanceRow;
use tab::TabRow;

const ROW_SPACING: i32 = 8;
const CLOSE_ICON: &str = "window-close-symbolic";
const END_CLASS: &str = "trame-row-end";
const ACTIONS_CLASS: &str = "trame-row-actions";
const REST_CLASS: &str = "trame-row-rest";
const ASKS_CLASS: &str = "trame-asks";

#[derive(Clone, Copy)]
pub enum RowAction {
    Fold(InstanceId),
    Close(SidebarItem),
    Rename(SidebarItem),
}

pub type Handler = Rc<RefCell<Option<Box<dyn Fn(RowAction)>>>>;

pub enum Row {
    Instance(InstanceRow),
    Tab(TabRow),
}

impl Row {
    pub fn new(item: SidebarItem, handler: &Handler) -> Self {
        match item {
            SidebarItem::Instance(id) => Self::Instance(InstanceRow::new(id, handler)),
            SidebarItem::Tab(id) => Self::Tab(TabRow::new(id, handler)),
        }
    }

    pub fn widget(&self) -> &gtk::ListBoxRow {
        match self {
            Self::Instance(row) => &row.widget,
            Self::Tab(row) => &row.widget,
        }
    }

    pub fn slot(&self) -> &Slot {
        match self {
            Self::Instance(row) => &row.slot,
            Self::Tab(row) => &row.slot,
        }
    }

    pub fn item(&self) -> SidebarItem {
        match self {
            Self::Instance(row) => SidebarItem::Instance(row.id),
            Self::Tab(row) => SidebarItem::Tab(row.id),
        }
    }
}

fn name_label() -> gtk::Label {
    gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build()
}

fn emit(handler: &Handler, action: RowAction) {
    let handler = handler.clone();
    glib::idle_add_local_once(move || {
        if let Some(run) = handler.borrow().as_ref() {
            run(action);
        }
    });
}

fn close_button(item: SidebarItem, handler: &Handler) -> gtk::Button {
    let close = gtk::Button::from_icon_name(CLOSE_ICON);
    close.add_css_class("flat");
    close.add_css_class(END_CLASS);
    close.set_valign(gtk::Align::Center);
    let handler = handler.clone();
    close.connect_clicked(move |_| emit(&handler, RowAction::Close(item)));
    close
}

fn wire_row(
    widget: &gtk::ListBoxRow,
    actions: &gtk::Widget,
    rest: &gtk::Widget,
    item: SidebarItem,
    handler: &Handler,
) {
    actions.add_css_class(ACTIONS_CLASS);
    rest.add_css_class(REST_CLASS);
    rest.set_can_target(false);
    let hover = gtk::EventControllerMotion::new();
    hover
        .bind_property("contains-pointer", actions, "can-target")
        .sync_create()
        .build();
    widget.add_controller(hover);
    let click = gtk::GestureClick::new();
    let handler = handler.clone();
    click.connect_pressed(move |_, presses, _, _| {
        if presses == 2 {
            emit(&handler, RowAction::Rename(item));
        }
    });
    widget.add_controller(click);
}

fn row_ends(actions: &impl IsA<gtk::Widget>, rest: &impl IsA<gtk::Widget>) -> gtk::Overlay {
    rest.set_halign(gtk::Align::End);
    rest.set_valign(gtk::Align::Center);
    let ends = gtk::Overlay::builder().child(actions).build();
    ends.add_overlay(rest);
    ends
}

fn asks_mark() -> gtk::Label {
    let mark = gtk::Label::builder()
        .label("?")
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    mark.add_css_class(ASKS_CLASS);
    mark
}

fn show_mark(mark: &gtk::Label, asks: bool, question: Option<&str>) {
    if mark.get_visible() != asks {
        mark.set_visible(asks);
    }
    if mark.tooltip_text().as_deref() != question {
        mark.set_tooltip_text(question);
    }
}
