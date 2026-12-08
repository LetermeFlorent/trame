mod edge;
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
use trame::ui::PanelSide;

pub use header::command_label;
pub use notices::{Notices, sentence};
pub use scaled::zoom_of;
pub use wire::wire;

use super::filetree::FilePanel;
use super::sidebar::Sidebar;
use super::state::WindowState;

const NARROW: f32 = 600.0;
const PERCENT: f32 = 100.0;
const MAX_WINDOW_SHARE: f64 = 0.5;

pub struct Shell {
    pub title: adw::WindowTitle,
    pub split: adw::OverlaySplitView,
    pub sidebar: Sidebar,
    pub files: FilePanel,
    pub toggle: gtk::ToggleButton,
    pub files_toggle: gtk::ToggleButton,
    pub syncing: Cell<bool>,
    pub notices: Notices,
    pub confirm: RefCell<Option<adw::AlertDialog>>,
    pub edge: gtk::Box,
    loader: loader::Loader,
    scaled: scaled::Scaled,
    narrow: adw::Breakpoint,
    menu: gtk::MenuButton,
    strings: Cell<&'static Strings>,
}

impl Shell {
    pub fn new(
        window: &adw::ApplicationWindow,
        content: &impl IsA<gtk::Widget>,
        strings: &'static Strings,
    ) -> Self {
        let header::Header {
            bar,
            title,
            toggle,
            files_toggle,
            menu,
        } = header::header_bar();
        let notices = Notices::new(content);
        let view = notices.view(&bar);
        let sidebar = Sidebar::new(env!("CARGO_PKG_NAME"));
        let files = FilePanel::new();
        let (side, split) = side_split(&sidebar, &files, &view);
        let edge = edge::edge();
        let narrow = narrow(&split);
        window.add_breakpoint(narrow.clone());
        let (cover, loader) = loader::cover(&edge::seam(&split, &side, &edge));
        let scaled = scaled::Scaled::new(&cover);
        window.set_content(Some(&scaled));
        sidebar.attach(&WidgetExt::display(window));
        let shell = Self {
            title,
            split,
            sidebar,
            files,
            toggle,
            files_toggle,
            syncing: Cell::new(false),
            notices,
            confirm: RefCell::new(None),
            edge,
            loader,
            scaled,
            narrow,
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
        self.files.sync(&desk.workspace.file_tree);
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

    fn rescale(&self, scale: f32) {
        if (scaled::zoom_of(&self.split) - scale).abs() > f32::EPSILON {
            self.scaled.set_scale(scale);
            self.narrow.set_condition(Some(&condition(scale)));
        }
    }
}

fn side_split(
    sidebar: &Sidebar,
    files: &FilePanel,
    view: &adw::ToolbarView,
) -> (gtk::Box, adw::OverlaySplitView) {
    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side.append(&sidebar.view);
    side.append(&files.view);
    let split = adw::OverlaySplitView::builder()
        .sidebar(&side)
        .sidebar_width_unit(adw::LengthUnit::Px)
        .sidebar_width_fraction(MAX_WINDOW_SHARE)
        .content(view)
        .build();
    (side, split)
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
