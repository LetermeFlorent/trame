mod drag;
mod emblem;
mod menu;
mod moves;
mod row;
mod sync;
#[cfg(test)]
mod tests;

use std::cell::RefCell;

use adw::prelude::*;
use trame::workspace::InstanceId;

pub use drag::wire_drag;
use emblem::Swatches;
pub use emblem::icon_name;
pub use menu::wire_menu;
use row::Row;

const ADD_ICON: &str = "list-add-symbolic";

pub struct Sidebar {
    pub view: adw::ToolbarView,
    pub list: gtk::ListBox,
    pub add: gtk::Button,
    rows: RefCell<Vec<(InstanceId, Row)>>,
    swatches: Swatches,
}

impl Sidebar {
    pub fn new(title: &str) -> Self {
        let add = gtk::Button::from_icon_name(ADD_ICON);
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(title, "")));
        header.pack_end(&add);
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&scroll));
        Self {
            view,
            list,
            add,
            rows: RefCell::new(Vec::new()),
            swatches: Swatches::default(),
        }
    }

    pub fn attach(&self, display: &gtk::gdk::Display) {
        self.swatches.attach(display);
    }

    pub fn instance_at(&self, row: &gtk::ListBoxRow) -> Option<InstanceId> {
        let rows = self.rows.borrow();
        rows.iter()
            .find(|(_, r)| r.widget == *row)
            .map(|(id, _)| *id)
    }
}
