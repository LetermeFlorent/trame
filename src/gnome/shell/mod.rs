mod header;
mod loader;
mod notices;
#[cfg(test)]
mod tests;
mod wire;

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use trame::locale::Strings;
use trame::ui::{PanelSide, SidebarMode};

pub use header::command_label;
pub use notices::{Notices, sentence};
pub use wire::wire;

use super::sidebar::Sidebar;
use super::state::WindowState;

const SIDEBAR_ICON: &str = "sidebar-show-symbolic";
const NARROW: &str = "max-width: 600sp";

pub struct Shell {
    pub title: adw::WindowTitle,
    pub split: adw::OverlaySplitView,
    pub sidebar: Sidebar,
    pub syncing: Cell<bool>,
    pub notices: Notices,
    pub confirm: RefCell<Option<adw::AlertDialog>>,
    loader: loader::Loader,
    toggle: gtk::ToggleButton,
    menu: gtk::MenuButton,
    strings: Cell<&'static Strings>,
}

impl Shell {
    pub fn new(
        window: &adw::ApplicationWindow,
        content: &impl IsA<gtk::Widget>,
        strings: &'static Strings,
    ) -> Self {
        let title = adw::WindowTitle::new("", "");
        let menu = gtk::MenuButton::builder()
            .icon_name(header::MENU_ICON)
            .primary(true)
            .build();
        let toggle = gtk::ToggleButton::builder().icon_name(SIDEBAR_ICON).build();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));
        header.pack_start(&toggle);
        header.pack_end(&menu);
        let notices = Notices::new(content);
        let view = notices.view(&header);
        let sidebar = Sidebar::new(env!("CARGO_PKG_NAME"));
        let split = adw::OverlaySplitView::builder()
            .sidebar(&sidebar.view)
            .content(&view)
            .build();
        split
            .bind_property("show-sidebar", &toggle, "active")
            .bidirectional()
            .sync_create()
            .build();
        window.add_breakpoint(narrow(&split));
        let (cover, loader) = loader::cover(&split);
        window.set_content(Some(&cover));
        sidebar.attach(&WidgetExt::display(window));
        let shell = Self {
            title,
            split,
            sidebar,
            syncing: Cell::new(false),
            notices,
            confirm: RefCell::new(None),
            loader,
            toggle,
            menu,
            strings: Cell::new(strings),
        };
        shell.label(strings);
        shell
    }

    pub fn sync(&self, window: &adw::ApplicationWindow, s: &WindowState) {
        self.syncing.set(true);
        let desk = &s.desk;
        if !std::ptr::eq(self.strings.get(), desk.strings) {
            self.label(desk.strings);
        }
        self.sync_title(window, desk);
        self.sidebar.sync(s);
        self.notices.sync(desk);
        let side = match s.metrics.panel {
            PanelSide::Left => gtk::PackType::Start,
            PanelSide::Right => gtk::PackType::End,
        };
        if self.split.sidebar_position() != side {
            self.split.set_sidebar_position(side);
        }
        let open = desk.workspace.sidebar == SidebarMode::Open;
        if !self.split.is_collapsed() && self.split.shows_sidebar() != open {
            self.split.set_show_sidebar(open);
        }
        self.syncing.set(false);
        self.loader.ready();
    }
}

fn narrow(split: &adw::OverlaySplitView) -> adw::Breakpoint {
    let condition = adw::BreakpointCondition::parse(NARROW).expect("breakpoint condition");
    let breakpoint = adw::Breakpoint::new(condition);
    breakpoint.add_setter(split, "collapsed", Some(&true.to_value()));
    breakpoint.add_setter(split, "show-sidebar", Some(&false.to_value()));
    breakpoint
}
