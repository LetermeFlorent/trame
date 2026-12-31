use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Desk;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::ui::frame::SidebarItem;
use trame::workspace::{Instance, InstanceId};

use super::chevron::{actions, chevron};
use super::{Handler, ROW_SPACING, asks_mark, name_label, row_ends, show_mark, wire_row};
use crate::gnome::sidebar::emblem::{Paint, Swatches, restyle, show};
use crate::gnome::sidebar::weave::Slot;

const AVATAR_SIZE: i32 = 20;
const WEAVE_SIZE: i32 = 16;
const COUNT_MARGIN: i32 = 4;

type Look = (Emblem, Option<Swatch>, bool, bool, Appearance);

pub struct InstanceRow {
    pub widget: gtk::ListBoxRow,
    pub id: InstanceId,
    front: gtk::Overlay,
    avatar: adw::Avatar,
    pub(super) slot: Slot,
    pub(in crate::gnome::sidebar) name: gtk::Label,
    pub(in crate::gnome::sidebar) ends: gtk::Overlay,
    count: gtk::Label,
    mark: gtk::Label,
    chevron: gtk::DrawingArea,
    folded: Rc<Cell<bool>>,
    pub(in crate::gnome::sidebar) rail: Cell<bool>,
    look: RefCell<Option<Look>>,
}

fn count_label() -> gtk::Label {
    let count = gtk::Label::new(None);
    count.add_css_class("dim-label");
    count.set_margin_end(COUNT_MARGIN);
    count
}

fn front(slot: &Slot, mark: &gtk::Label) -> gtk::Overlay {
    mark.set_halign(gtk::Align::End);
    mark.set_valign(gtk::Align::Start);
    let front = gtk::Overlay::builder().child(slot.widget()).build();
    front.add_overlay(mark);
    front
}

impl InstanceRow {
    pub(super) fn new(id: InstanceId, handler: &Handler) -> Self {
        let item = SidebarItem::Instance(id);
        let avatar = adw::Avatar::new(AVATAR_SIZE, None, false);
        let name = name_label();
        name.add_css_class("heading");
        let count = count_label();
        let folded = Rc::new(Cell::new(false));
        let chevron = chevron(folded.clone());
        let actions = actions(&chevron, id, handler);
        let ends = row_ends(&actions, &count);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        let slot = Slot::new(&avatar, WEAVE_SIZE);
        let mark = asks_mark();
        let front = front(&slot, &mark);
        line.append(&front);
        line.append(&name);
        line.append(&ends);
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        wire_row(
            &widget,
            actions.upcast_ref(),
            count.upcast_ref(),
            item,
            handler,
        );
        Self {
            widget,
            id,
            front,
            avatar,
            slot,
            name,
            ends,
            count,
            mark,
            chevron,
            folded,
            rail: Cell::new(false),
            look: RefCell::new(None),
        }
    }

    pub fn update(&self, inst: &Instance, desk: &Desk) {
        self.rename(&inst.shown_name(desk.strings.instance_name));
        let count = inst.tab_count().to_string();
        if self.count.text() != count {
            self.count.set_text(&count);
        }
        if self.folded.replace(inst.folded) != inst.folded {
            self.chevron.queue_draw();
        }
        let alone = self.show_front();
        let tabs = || inst.tabs().into_iter().filter(|_| alone);
        let asking = tabs().find(|id| desk.sessions.needs_answer(*id));
        let question = asking.and_then(|id| desk.sessions.question(id));
        show_mark(&self.mark, asking.is_some(), question.as_deref());
        self.slot
            .set_working(tabs().any(|id| desk.sessions.working(id)));
    }

    pub(in crate::gnome::sidebar) fn show_front(&self) -> bool {
        let alone = self.folded.get() || self.rail.get();
        if self.front.get_visible() != alone {
            self.front.set_visible(alone);
        }
        alone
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
