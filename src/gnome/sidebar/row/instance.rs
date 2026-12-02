use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Desk;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::ui::frame::SidebarItem;
use trame::workspace::{Instance, InstanceId};

use super::chevron::chevron;
use super::{Handler, ROW_SPACING, RowAction, close_button, emit, name_label, wire_row};
use crate::gnome::sidebar::emblem::{Paint, Swatches, restyle, show};
use crate::gnome::sidebar::weave::Slot;

const AVATAR_SIZE: i32 = 24;
const END_SPACING: i32 = 2;
const FOLD_GAP: i32 = 8;
const WEAVE_SIZE: i32 = 18;
const COUNT_MARGIN: i32 = 12;

type Look = (Emblem, Option<Swatch>, bool, bool, Appearance);

pub struct InstanceRow {
    pub widget: gtk::ListBoxRow,
    pub id: InstanceId,
    avatar: adw::Avatar,
    slot: Slot,
    pub(in crate::gnome::sidebar) name: gtk::Label,
    pub(in crate::gnome::sidebar) ends: gtk::Overlay,
    count: gtk::Label,
    chevron: gtk::DrawingArea,
    folded: Rc<Cell<bool>>,
    look: RefCell<Option<Look>>,
}

fn fold_button(chevron: &gtk::DrawingArea, id: InstanceId, handler: &Handler) -> gtk::Button {
    let fold = gtk::Button::builder().child(chevron).build();
    fold.add_css_class("flat");
    fold.set_valign(gtk::Align::Center);
    fold.set_margin_end(FOLD_GAP - END_SPACING);
    let on_fold = handler.clone();
    fold.connect_clicked(move |_| emit(&on_fold, RowAction::Fold(id)));
    fold
}

impl InstanceRow {
    pub(super) fn new(id: InstanceId, handler: &Handler) -> Self {
        let item = SidebarItem::Instance(id);
        let avatar = adw::Avatar::new(AVATAR_SIZE, None, false);
        let name = name_label();
        name.add_css_class("heading");
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        let folded = Rc::new(Cell::new(false));
        let chevron = chevron(folded.clone());
        let (actions, ends) = row_ends(&chevron, &count, id, handler);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        let slot = Slot::new(&avatar, WEAVE_SIZE);
        line.append(slot.widget());
        line.append(&name);
        line.append(&ends);
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        wire_row(
            &widget,
            actions.upcast_ref(),
            Some(count.upcast_ref()),
            item,
            handler,
        );
        Self {
            widget,
            id,
            avatar,
            slot,
            name,
            ends,
            count,
            chevron,
            folded,
            look: RefCell::new(None),
        }
    }

    pub fn update(&self, inst: &Instance, desk: &Desk, phase: f32) {
        self.rename(&inst.shown_name(desk.strings.instance_name));
        let count = inst.tab_count().to_string();
        if self.count.text() != count {
            self.count.set_text(&count);
        }
        if self.folded.replace(inst.folded) != inst.folded {
            self.chevron.queue_draw();
        }
        let working = inst.tabs().into_iter().any(|id| desk.sessions.working(id));
        self.slot.update(working, phase);
    }

    fn rename(&self, name: &str) {
        if self.name.text().as_str() == name {
            return;
        }
        self.name.set_text(name);
        self.avatar.set_text(Some(name));
        let label = gtk::accessible::Property::Label(name);
        self.widget.update_property(&[label]);
        if self.widget.has_tooltip() {
            self.widget.set_tooltip_text(Some(name));
        }
        self.look.replace(None);
    }

    pub fn paint(&self, inst: &Instance, desk: &Desk, swatches: &Swatches) {
        let emblem = desk.workspace.shown_emblem(inst);
        let image = matches!(emblem, Emblem::Image(id) if desk.icons.pixels(id).is_some());
        let theme = &desk.theme;
        let look = Some((emblem, inst.color, image, inst.fill, theme.appearance));
        if *self.look.borrow() != look {
            show(&self.avatar, emblem, &desk.icons);
            let class = |paint| inst.color.map(|c| swatches.class_for(theme, c, paint));
            restyle(&self.avatar, class(Paint::Avatar).as_deref());
            let row = class(if inst.fill { Paint::Fill } else { Paint::Tint });
            restyle(&self.widget, row.as_deref());
            self.look.replace(look);
        }
    }
}

fn row_ends(
    chevron: &gtk::DrawingArea,
    count: &gtk::Label,
    id: InstanceId,
    handler: &Handler,
) -> (gtk::Box, gtk::Overlay) {
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, END_SPACING);
    actions.append(&fold_button(chevron, id, handler));
    actions.append(&close_button(SidebarItem::Instance(id), handler));
    count.set_halign(gtk::Align::End);
    count.set_valign(gtk::Align::Center);
    count.set_margin_end(COUNT_MARGIN);
    count.set_can_target(false);
    let ends = gtk::Overlay::builder().child(&actions).build();
    ends.add_overlay(count);
    (actions, ends)
}
