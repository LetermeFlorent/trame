mod drag;
mod drop;
mod emblem;
mod menu;
mod notice;
mod rail;
mod row;
pub mod stats;
mod sync;
#[cfg(test)]
mod tests;
pub mod weave;

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use trame::theme::{Swatch, Theme};
use trame::ui::frame::SidebarItem;
use trame::workspace::InstanceId;

pub use drag::wire_drag;
pub use emblem::Paint;
use emblem::Swatches;
pub use emblem::{icon_name, restyle};
pub use menu::wire_menu;
pub use notice::{News, Notice};
pub use rail::RAIL_WIDTH;
pub use row::RowAction;
use row::{Handler, Row};
use stats::Stats;

const ADD_ICON: &str = "list-add-symbolic";

pub struct Sidebar {
    pub view: adw::ToolbarView,
    pub list: gtk::ListBox,
    pub add: gtk::Button,
    header: adw::HeaderBar,
    rows: RefCell<Vec<Row>>,
    rail: Cell<bool>,
    handler: Handler,
    swatches: Swatches,
    pub stats: Stats,
    pub notice: Notice,
}

impl Sidebar {
    pub fn new(title: &str) -> Self {
        let add = gtk::Button::from_icon_name(ADD_ICON);
        add.set_valign(gtk::Align::Center);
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
        let stats = Stats::new();
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&scroll);
        body.append(&stats.widget);
        let notice = Notice::line();
        body.append(&notice.button);
        view.set_content(Some(&body));
        Self {
            view,
            list,
            add,
            header,
            rows: RefCell::new(Vec::new()),
            rail: Cell::new(false),
            handler: Handler::default(),
            swatches: Swatches::default(),
            stats,
            notice,
        }
    }

    pub fn attach(&self, display: &gtk::gdk::Display) {
        self.swatches.attach(display);
    }

    pub fn class_for(&self, theme: &Theme, swatch: Swatch, paint: Paint) -> String {
        self.swatches.class_for(theme, swatch, paint)
    }

    pub fn on_action(&self, run: impl Fn(RowAction) + 'static) {
        *self.handler.borrow_mut() = Some(Box::new(run));
    }

    pub fn item_at(&self, row: &gtk::ListBoxRow) -> Option<SidebarItem> {
        let rows = self.rows.borrow();
        rows.iter().find(|r| r.widget() == row).map(Row::item)
    }

    pub fn instance_at(&self, row: &gtk::ListBoxRow) -> Option<InstanceId> {
        match self.item_at(row)? {
            SidebarItem::Instance(id) => Some(id),
            SidebarItem::Tab(_) => None,
        }
    }

    pub fn slot_at(&self, row: &gtk::ListBoxRow) -> Option<usize> {
        let rows = self.rows.borrow();
        let at = rows.iter().position(|r| r.widget() == row)?;
        let owners = rows[..=at].iter().filter(|r| matches!(r, Row::Instance(_)));
        Some(owners.count().saturating_sub(1))
    }
}
