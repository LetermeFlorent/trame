use winit::event::ElementState;

use trame::geometry::Point;
use trame::ui::frame::{dragged_width, tree_height};
use trame::ui::{PanelSide, SidebarMode};

use super::Drag;
use crate::app::running::Running;

#[derive(Clone, Copy)]
pub(in crate::app::running) struct SidebarDrag {
    width: Option<f32>,
    mode: SidebarMode,
    peek: bool,
}

impl Running {
    pub(super) fn sidebar_drag(&self) -> SidebarDrag {
        SidebarDrag {
            width: self.desk.workspace.sidebar_width,
            mode: self.desk.workspace.sidebar,
            peek: self.peek,
        }
    }

    pub(super) fn drag_sidebar(&mut self, drag: SidebarDrag, point: Point) {
        let side = self.frame.side;
        let reach = match self.metrics.panel {
            PanelSide::Left => point.x - side.x,
            PanelSide::Right => side.right() - point.x,
        };
        let pointer = reach / self.metrics.scale;
        let width = dragged_width(pointer);
        self.desk.workspace.sidebar_width = width.or(drag.width);
        if self.narrow() {
            if self.peek != width.is_some() {
                self.peek = width.is_some();
                self.motion.animate_next();
            }
            return;
        }
        let mode = match width {
            Some(_) => SidebarMode::Open,
            None => SidebarMode::Rail,
        };
        if mode != self.desk.workspace.sidebar {
            self.desk.workspace.sidebar = mode;
            self.motion.animate_next();
        }
    }

    pub(super) fn drag_files_split(&mut self, point: Point) {
        let (Some(files), Some(sidebar)) = (&self.frame.files, &self.frame.sidebar) else {
            return;
        };
        let scale = self.metrics.scale;
        let room = (files.toggle.y - sidebar.rect.y) / scale;
        let wanted = (files.toggle.y - point.y) / scale;
        self.desk.workspace.file_tree.height = Some(tree_height(Some(wanted), room));
    }

    pub(in crate::app::running::pointer) fn fold_peek(&mut self, state: ElementState) {
        let released = state == ElementState::Released;
        let still = matches!(
            self.drag,
            None | Some(Drag::Pending(..) | Drag::PendingInstance(..))
        );
        let folds = self
            .pointer
            .position
            .is_some_and(|point| self.frame.folds_overlay(point, released));
        if self.peek && folds && still {
            self.peek = false;
            self.motion.animate_next();
            self.changed();
        }
    }

    pub(super) fn restore_sidebar(&mut self, drag: SidebarDrag) {
        if drag.mode != self.desk.workspace.sidebar || drag.peek != self.peek {
            self.motion.animate_next();
        }
        self.desk.workspace.sidebar_width = drag.width;
        self.desk.workspace.sidebar = drag.mode;
        self.peek = drag.peek;
    }
}
