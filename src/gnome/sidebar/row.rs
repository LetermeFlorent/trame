use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::desk::Desk;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::ui::frame::SidebarItem;
use trame::workspace::{Instance, InstanceId};

use super::emblem::{Swatches, show};
use super::tab_row::TabRow;

const AVATAR_SIZE: i32 = 24;
const ROW_SPACING: i32 = 12;
const END_SPACING: i32 = 2;
const CLOSE_ICON: &str = "window-close-symbolic";
const OPEN_ICON: &str = "pan-down-symbolic";
const FOLDED_ICON: &str = "pan-end-symbolic";

type Look = (Emblem, Option<Swatch>, bool, Appearance);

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

    pub fn item(&self) -> SidebarItem {
        match self {
            Self::Instance(row) => SidebarItem::Instance(row.id),
            Self::Tab(row) => SidebarItem::Tab(row.id),
        }
    }
}

pub struct InstanceRow {
    pub widget: gtk::ListBoxRow,
    pub id: InstanceId,
    avatar: adw::Avatar,
    name: gtk::Label,
    count: gtk::Label,
    fold: gtk::Button,
    look: RefCell<Option<Look>>,
    class: RefCell<Option<String>>,
}

impl InstanceRow {
    fn new(id: InstanceId, handler: &Handler) -> Self {
        let item = SidebarItem::Instance(id);
        let avatar = adw::Avatar::new(AVATAR_SIZE, None, false);
        let name = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        name.add_css_class("heading");
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        let fold = gtk::Button::from_icon_name(OPEN_ICON);
        fold.add_css_class("flat");
        fold.set_valign(gtk::Align::Center);
        let on_fold = handler.clone();
        fold.connect_clicked(move |_| emit(&on_fold, RowAction::Fold(id)));
        let close = close_button(item, handler);
        let ends = gtk::Box::new(gtk::Orientation::Horizontal, END_SPACING);
        ends.append(&count);
        ends.append(&fold);
        ends.append(&close);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        line.append(&avatar);
        line.append(&name);
        line.append(&ends);
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        wire_row(&widget, &close, item, handler);
        Self {
            widget,
            id,
            avatar,
            name,
            count,
            fold,
            look: RefCell::new(None),
            class: RefCell::new(None),
        }
    }

    pub fn update(&self, inst: &Instance, desk: &Desk, swatches: &Swatches) {
        let name = inst.shown_name(desk.strings.instance_name);
        if self.name.text().as_str() != &*name {
            self.name.set_text(&name);
            self.avatar.set_text(Some(&name));
            self.look.replace(None);
        }
        let count = inst.tab_count().to_string();
        if self.count.text() != count {
            self.count.set_text(&count);
        }
        let chevron = if inst.folded { FOLDED_ICON } else { OPEN_ICON };
        if self.fold.icon_name().as_deref() != Some(chevron) {
            self.fold.set_icon_name(chevron);
        }
        let image = matches!(inst.emblem, Emblem::Image(id) if desk.icons.pixels(id).is_some());
        let look = Some((inst.emblem, inst.color, image, desk.theme.appearance));
        if *self.look.borrow() != look {
            show(&self.avatar, inst.emblem, &desk.icons);
            self.paint(inst.color.map(|c| swatches.class_for(&desk.theme, c)));
            self.look.replace(look);
        }
    }

    fn paint(&self, class: Option<String>) {
        if let Some(old) = self.class.take() {
            self.avatar.remove_css_class(&old);
        }
        if let Some(new) = &class {
            self.avatar.add_css_class(new);
        }
        self.class.replace(class);
    }
}

pub(super) fn emit(handler: &Handler, action: RowAction) {
    let handler = handler.clone();
    glib::idle_add_local_once(move || {
        if let Some(run) = handler.borrow().as_ref() {
            run(action);
        }
    });
}

pub(super) fn close_button(item: SidebarItem, handler: &Handler) -> gtk::Button {
    let close = gtk::Button::from_icon_name(CLOSE_ICON);
    close.add_css_class("flat");
    close.set_valign(gtk::Align::Center);
    let handler = handler.clone();
    close.connect_clicked(move |_| emit(&handler, RowAction::Close(item)));
    reveal(&close, false);
    close
}

pub(super) fn wire_row(
    widget: &gtk::ListBoxRow,
    close: &gtk::Button,
    item: SidebarItem,
    handler: &Handler,
) {
    let hover = gtk::EventControllerMotion::new();
    let shown = close.clone();
    hover.connect_enter(move |_, _, _| reveal(&shown, true));
    let hidden = close.clone();
    hover.connect_leave(move |_| reveal(&hidden, false));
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

fn reveal(close: &gtk::Button, shown: bool) {
    close.set_opacity(if shown { 1.0 } else { 0.0 });
    close.set_can_target(shown);
}
