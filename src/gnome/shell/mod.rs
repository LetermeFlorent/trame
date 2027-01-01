mod edge;
pub mod finder;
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

pub use finder::FindBar;
pub use header::command_label;
pub use notices::{Notices, sentence};
pub use scaled::zoom_of;
pub use wire::wire;

use super::sidebar::Sidebar;
use super::state::WindowState;

const NARROW: f32 = 600.0;
const PERCENT: f32 = 100.0;

pub struct Shell {
    pub title: gtk::Label,
    pub folder: gtk::Label,
    pub split: adw::OverlaySplitView,
    pub sidebar: Sidebar,
    pub toggle: gtk::ToggleButton,
    pub syncing: Cell<bool>,
    pub notices: Notices,
    pub finder: FindBar,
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
            folder,
            toggle,
            menu,
            notice,
        } = header::header_bar();
        let notices = Notices::new(content, notice);
        let view = notices.view(&bar);
        let finder = FindBar::new();
        view.add_top_bar(&finder.bar);
        let sidebar = Sidebar::new(env!("CARGO_PKG_NAME"));
        let split = edge::side_split(&sidebar, &view);
        let edge = edge::edge();
        let narrow = narrow(&split);
        window.add_breakpoint(narrow.clone());
        let (cover, loader) = loader::cover(&edge::seam(&split, &edge));
        let scaled = scaled::Scaled::new(&cover);
        window.set_content(Some(&scaled));
        sidebar.attach(&WidgetExt::display(window));
        let shell = Self {
            title,
            folder,
            split,
            sidebar,
            toggle,
            syncing: Cell::new(false),
            notices,
            finder,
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
        self.rescale(f32::from(desk.preferences.interface_size) / PERCENT);
        self.sync_side(s.metrics.panel);
        self.sync_width(&desk.workspace);
        self.notices
            .sync(desk, &self.sidebar.notice, self.toggle.is_active());
        self.finder.sync(desk);
        self.sidebar.sync(s);
        self.syncing.set(false);
        self.loader.ready();
    }

    pub fn show_overlay(&self, shown: bool) {
        let wanted = shown || self.toggle.is_active();
        self.split.set_show_sidebar(wanted);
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
