mod drag;
mod drop;
mod emblem;
mod menu;
mod rail;
mod row;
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
pub use rail::RAIL_WIDTH;
pub use row::RowAction;
use row::{END_CLASS, Handler, Row};

use super::pixels;

const ADD_ICON: &str = "list-add-symbolic";
const TREE_MENU_CSS: &str =
    "popover.trame-tree-menu > contents > scrolledwindow { margin-top: 1px; margin-bottom: 1px; }";
const END_SIZE: i32 = 24;

pub struct Sidebar {
    pub view: adw::ToolbarView,
    pub list: gtk::ListBox,
    pub add: gtk::Button,
    header: adw::HeaderBar,
    rows: RefCell<Vec<Row>>,
    rail: Cell<bool>,
    handler: Handler,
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
            header,
            rows: RefCell::new(Vec::new()),
            rail: Cell::new(false),
            handler: Handler::default(),
            swatches: Swatches::default(),
        }
    }

    pub fn dock(&self, section: &gtk::Box, bar: &gtk::Box) {
        let Some(list) = self.view.content() else {
            return;
        };
        self.view.set_content(None::<&gtk::Widget>);
        let split = gtk::Paned::builder()
            .orientation(gtk::Orientation::Vertical)
            .start_child(&list)
            .end_child(section)
            .shrink_start_child(false)
            .shrink_end_child(false)
            .build();
        self.view.set_content(Some(&split));
        self.view.add_bottom_bar(bar);
    }

    pub fn attach(&self, display: &gtk::gdk::Display) {
        self.swatches.attach(display);
        let ends = gtk::CssProvider::new();
        let size = pixels::css_px(END_SIZE, &pixels::display_scales(display));
        ends.load_from_string(&format!(
            "button.{END_CLASS} {{ min-width: {size}; min-height: {size}; padding: 0; }}\n{TREE_MENU_CSS}"
        ));
        gtk::style_context_add_provider_for_display(
            display,
            &ends,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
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
