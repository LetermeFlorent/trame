use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use trame::ui::SidebarMode;
use trame::ui::frame::{dragged_width, shown_width};
use trame::workspace::Workspace;

use super::Shell;
use crate::gnome::filetree::FilePanel;
use crate::gnome::sidebar::{RAIL_WIDTH, Sidebar};
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;
use crate::gnome::window::timer::{commit, relayout};

const EDGE_WIDTH: i32 = 6;
const EDGE_CURSOR: &str = "col-resize";
const MAX_WINDOW_SHARE: f64 = 0.5;

impl Shell {
    pub(super) fn sync_width(&self, ws: &Workspace) {
        let collapsed = self.split.is_collapsed();
        let tree = ws.file_tree.open;
        let rail = ws.sidebar == SidebarMode::Rail && !collapsed && !tree;
        self.sidebar.set_rail(rail);
        let width = match rail {
            true => RAIL_WIDTH,
            false => f64::from(shown_width(ws.sidebar_width)),
        };
        let least = if rail { width } else { 0.0 };
        self.split.set_min_sidebar_width(least);
        self.split.set_max_sidebar_width(width);
        let hierarchy = ws.sidebar != SidebarMode::Hidden;
        self.sidebar.view.set_visible(hierarchy);
        self.files.view.set_visible(tree);
        let open = hierarchy || tree;
        self.edge.set_visible(!collapsed && open);
        if !collapsed && self.split.shows_sidebar() != open {
            self.split.set_show_sidebar(open);
        }
        let shown = !collapsed || self.split.shows_sidebar();
        self.toggle.set_active(hierarchy && shown);
        self.files_toggle.set_active(tree && shown);
    }
}

pub(super) fn side_split(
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

pub(super) fn edge() -> gtk::Box {
    let edge = gtk::Box::new(gtk::Orientation::Vertical, 0);
    edge.set_cursor_from_name(Some(EDGE_CURSOR));
    edge
}

pub(super) fn seam(
    split: &adw::OverlaySplitView,
    side: &gtk::Box,
    edge: &gtk::Box,
) -> gtk::Overlay {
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

pub(super) fn wire_edge(ctx: &Rc<WindowCtx>) {
    let drag = gtk::GestureDrag::new();
    let grab = Rc::new(Cell::new((0.0, None)));
    let (begun, held) = (Rc::downgrade(ctx), grab.clone());
    drag.connect_drag_begin(move |gesture, _, _| {
        let Some(c) = begun.upgrade() else {
            return;
        };
        let shown = c.shell.split.sidebar().map_or(0, |side| side.width()) as f32;
        let start = c.state.borrow().desk.workspace.sidebar_width;
        let offset = pointer_width(&c, gesture).map_or(0.0, |at| shown - at);
        held.set((offset, start));
    });
    let (moved, held) = (Rc::downgrade(ctx), grab.clone());
    drag.connect_drag_update(move |gesture, _, _| {
        let Some(c) = moved.upgrade() else {
            return;
        };
        if let Some(at) = pointer_width(&c, gesture) {
            let (offset, start) = held.get();
            relayout(&c, |s| resize(s, at + offset, start));
        }
    });
    let ended = Rc::downgrade(ctx);
    drag.connect_drag_end(move |gesture, dx, _| {
        let Some(c) = ended.upgrade() else {
            return;
        };
        let at = pointer_width(&c, gesture).filter(|_| dx != 0.0);
        commit(&c, |s| {
            if let Some(at) = at {
                let (offset, start) = grab.get();
                resize(s, at + offset, start);
            }
        });
    });
    ctx.shell.edge.add_controller(drag);
}

fn pointer_width(ctx: &WindowCtx, gesture: &gtk::GestureDrag) -> Option<f32> {
    let split = &ctx.shell.split;
    let (x, y) = gesture.point(None)?;
    let at = gtk::graphene::Point::new(x as f32, y as f32);
    let at = ctx.shell.edge.compute_point(split, &at)?;
    Some(match split.sidebar_position() {
        gtk::PackType::Start => at.x(),
        _ => split.width() as f32 - at.x(),
    })
}

pub(super) fn resize(s: &mut WindowState, width: f32, start: Option<f32>) {
    let ws = &mut s.desk.workspace;
    let width = dragged_width(width);
    ws.sidebar_width = width.or(start);
    if ws.sidebar != SidebarMode::Hidden {
        ws.sidebar = match width {
            Some(_) => SidebarMode::Open,
            None => SidebarMode::Rail,
        };
    }
}
