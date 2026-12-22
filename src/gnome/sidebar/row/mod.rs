mod chevron;
mod instance;
mod tab;

use std::cell::RefCell;
use std::rc::Rc;

use crate::gnome::sidebar::weave::Slot;
use adw::prelude::*;
use gtk::glib;
use trame::ui::frame::SidebarItem;
use trame::ui::motion::DURATION;
use trame::workspace::InstanceId;

pub use instance::InstanceRow;
use tab::TabRow;

const ROW_SPACING: i32 = 12;
const CLOSE_ICON: &str = "window-close-symbolic";
pub(super) const END_CLASS: &str = "trame-row-end";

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
    count: Option<&gtk::Widget>,
    item: SidebarItem,
    handler: &Handler,
) {
    actions.set_opacity(0.0);
    actions.set_can_target(false);
    let hover = gtk::EventControllerMotion::new();
    let fade = Fade::default();
    let pair = (actions.clone(), count.cloned());
    let (shown, shown_fade) = (pair.clone(), fade.clone());
    hover.connect_enter(move |_, _, _| reveal(&shown, &shown_fade, true));
    hover.connect_leave(move |_| reveal(&pair, &fade, false));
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

type Fade = Rc<RefCell<Option<adw::TimedAnimation>>>;

fn reveal((actions, count): &(gtk::Widget, Option<gtk::Widget>), fade: &Fade, shown: bool) {
    actions.set_can_target(shown);
    let weak = actions.downgrade();
    let count = count.as_ref().map(|c| c.downgrade());
    let target = adw::CallbackAnimationTarget::new(move |value| {
        if let Some(actions) = weak.upgrade() {
            actions.set_opacity(value);
        }
        if let Some(count) = count.as_ref().and_then(|c| c.upgrade()) {
            count.set_opacity(1.0 - value);
        }
    });
    let to = if shown { 1.0 } else { 0.0 };
    let animation = adw::TimedAnimation::new(
        actions,
        actions.opacity(),
        to,
        DURATION.as_millis() as u32,
        target,
    );
    animation.set_easing(adw::Easing::EaseOutCubic);
    animation.play();
    fade.replace(Some(animation));
}
