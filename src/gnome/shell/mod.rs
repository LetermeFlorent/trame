mod header;
mod loader;
mod notices;
mod scaled;
#[cfg(test)]
mod tests;
mod wire;

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use trame::locale::Strings;
use trame::ui::frame::shown_width;
use trame::ui::{PanelSide, SidebarMode};
use trame::workspace::Workspace;

pub use header::command_label;
pub use notices::{Notices, sentence};
pub use scaled::zoom_of;
pub use wire::wire;

use super::sidebar::{RAIL_WIDTH, Sidebar};
use super::state::WindowState;

const SIDEBAR_ICON: &str = "sidebar-show-symbolic";
const NARROW: f32 = 600.0;
const PERCENT: f32 = 100.0;
const EDGE_WIDTH: i32 = 6;
const MAX_WINDOW_SHARE: f64 = 0.5;
const EDGE_CURSOR: &str = "col-resize";

pub struct Shell {
    pub title: adw::WindowTitle,
    pub split: adw::OverlaySplitView,
    pub sidebar: Sidebar,
    pub syncing: Cell<bool>,
    pub notices: Notices,
    pub confirm: RefCell<Option<adw::AlertDialog>>,
    pub edge: gtk::Box,
    loader: loader::Loader,
    scaled: scaled::Scaled,
    narrow: adw::Breakpoint,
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
        let (header, title, toggle, menu) = header_bar();
        let notices = Notices::new(content);
        let view = notices.view(&header);
        let sidebar = Sidebar::new(env!("CARGO_PKG_NAME"));
        let split = adw::OverlaySplitView::builder()
            .sidebar(&sidebar.view)
            .sidebar_width_unit(adw::LengthUnit::Px)
            .sidebar_width_fraction(MAX_WINDOW_SHARE)
            .content(&view)
            .build();
        let edge = edge();
        split
            .bind_property("show-sidebar", &toggle, "active")
            .bidirectional()
            .sync_create()
            .build();
        let narrow = narrow(&split);
        window.add_breakpoint(narrow.clone());
        let (cover, loader) = loader::cover(&seam(&split, &sidebar.view, &edge));
        let scaled = scaled::Scaled::new(&cover);
        window.set_content(Some(&scaled));
        sidebar.attach(&WidgetExt::display(window));
        let shell = Self {
            title,
            split,
            sidebar,
            syncing: Cell::new(false),
            notices,
            confirm: RefCell::new(None),
            edge,
            loader,
            scaled,
            narrow,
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
        self.rescale(f32::from(desk.preferences.interface_size) / PERCENT);
        self.notices.sync(desk);
        self.sync_side(s.metrics.panel);
        self.sync_width(&desk.workspace);
        self.syncing.set(false);
        self.loader.ready();
    }

    fn sync_side(&self, panel: PanelSide) {
        let side = match panel {
            PanelSide::Left => gtk::PackType::Start,
            PanelSide::Right => gtk::PackType::End,
        };
        if self.split.sidebar_position() != side {
            self.split.set_sidebar_position(side);
        }
    }

    fn sync_width(&self, ws: &Workspace) {
        let collapsed = self.split.is_collapsed();
        let rail = ws.sidebar == SidebarMode::Rail && !collapsed;
        self.sidebar.set_rail(rail);
        let width = match rail {
            true => RAIL_WIDTH,
            false => f64::from(shown_width(ws.sidebar_width)),
        };
        let least = if rail { width } else { 0.0 };
        self.split.set_min_sidebar_width(least);
        self.split.set_max_sidebar_width(width);
        let open = ws.sidebar != SidebarMode::Hidden;
        self.edge.set_visible(!collapsed && open);
        if !collapsed && self.split.shows_sidebar() != open {
            self.split.set_show_sidebar(open);
        }
    }

    fn rescale(&self, scale: f32) {
        if (scaled::zoom_of(&self.split) - scale).abs() > f32::EPSILON {
            self.scaled.set_scale(scale);
            self.narrow.set_condition(Some(&condition(scale)));
        }
    }
}

fn header_bar() -> (
    adw::HeaderBar,
    adw::WindowTitle,
    gtk::ToggleButton,
    gtk::MenuButton,
) {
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
    (header, title, toggle, menu)
}

fn edge() -> gtk::Box {
    let edge = gtk::Box::new(gtk::Orientation::Vertical, 0);
    edge.set_cursor_from_name(Some(EDGE_CURSOR));
    edge
}

fn seam(split: &adw::OverlaySplitView, side: &adw::ToolbarView, edge: &gtk::Box) -> gtk::Overlay {
    let seam = gtk::Overlay::builder().child(split).build();
    seam.add_overlay(edge);
    let (split, side) = (split.downgrade(), side.downgrade());
    seam.connect_get_child_position(move |seam, _| {
        let (split, side) = (split.upgrade()?, side.upgrade()?);
        let bounds = side.compute_bounds(seam)?;
        let x = match split.sidebar_position() {
            gtk::PackType::Start => bounds.x() + bounds.width(),
            _ => bounds.x(),
        };
        let left = x.round() as i32 - EDGE_WIDTH / 2;
        Some(gtk::gdk::Rectangle::new(left, 0, EDGE_WIDTH, seam.height()))
    });
    seam
}

fn condition(scale: f32) -> adw::BreakpointCondition {
    adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        f64::from(NARROW * scale),
        adw::LengthUnit::Sp,
    )
}

fn narrow(split: &adw::OverlaySplitView) -> adw::Breakpoint {
    let breakpoint = adw::Breakpoint::new(condition(1.0));
    breakpoint.add_setter(split, "collapsed", Some(&true.to_value()));
    breakpoint.add_setter(split, "show-sidebar", Some(&false.to_value()));
    breakpoint
}
