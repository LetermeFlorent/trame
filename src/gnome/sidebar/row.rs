use std::cell::RefCell;

use adw::prelude::*;
use trame::desk::Desk;
use trame::theme::{Appearance, Emblem, Swatch};
use trame::workspace::Instance;

use super::emblem::{Swatches, show};

const AVATAR_SIZE: i32 = 24;
const ROW_SPACING: i32 = 12;

type Look = (Emblem, Option<Swatch>, bool, Appearance);

pub struct Row {
    pub widget: gtk::ListBoxRow,
    avatar: adw::Avatar,
    name: gtk::Label,
    count: gtk::Label,
    look: RefCell<Option<Look>>,
    class: RefCell<Option<String>>,
}

impl Row {
    pub fn new() -> Self {
        let avatar = adw::Avatar::new(AVATAR_SIZE, None, false);
        let name = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        let line = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
        line.append(&avatar);
        line.append(&name);
        line.append(&count);
        let widget = gtk::ListBoxRow::builder().child(&line).build();
        Self {
            widget,
            avatar,
            name,
            count,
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
