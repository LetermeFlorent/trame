use adw::prelude::*;
use trame::theme::Emblem;

use crate::gnome::sidebar::icon_name;
use crate::gnome::sidebar::weave::woven;
use crate::gnome::tabs::Leaf;

const TAB_ICON: i32 = 16;

impl Leaf {
    pub fn is_weaving(&self) -> bool {
        !self.working.borrow().is_empty()
    }

    pub fn weave(&self, step: u32) {
        let texture = self.woven(step);
        for page in self.working.borrow().iter() {
            page.set_icon(texture.as_ref());
        }
    }

    fn woven(&self, step: u32) -> Option<gtk::gdk::MemoryTexture> {
        woven(TAB_ICON * self.bar.scale_factor(), &self.bar.color(), step)
    }

    pub(super) fn sync_icon(&self, page: &adw::TabPage, emblem: Option<Emblem>, working: bool) {
        let mut weaving = self.working.borrow_mut();
        let at = weaving.iter().position(|known| known == page);
        if working && emblem.is_none() {
            if at.is_none() {
                page.set_icon(self.woven(0).as_ref());
                weaving.push(page.clone());
            }
            return;
        }
        if let Some(at) = at {
            weaving.swap_remove(at);
            page.set_icon(None::<&gtk::gio::Icon>);
        }
        let name = emblem.and_then(icon_name);
        let shown = page.icon().and_downcast::<gtk::gio::ThemedIcon>();
        let shown = shown.and_then(|icon| icon.names().first().cloned());
        if shown.as_deref() != name {
            page.set_icon(name.map(gtk::gio::ThemedIcon::new).as_ref());
        }
    }
}

pub(in crate::gnome::tabs) fn marked_title(emblem: Option<Emblem>, title: String) -> String {
    let Some(Emblem::Letters(letters)) = emblem else {
        return title;
    };
    let letters = letters.to_string();
    match letters.chars().all(char::is_alphanumeric) {
        true => format!("{letters} · {title}"),
        false => format!("{letters} {title}"),
    }
}
