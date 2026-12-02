use trame::geometry::Point;
use trame::input::{MouseAction, MouseButton};
use trame::session::SessionId;

use super::clicks::CLICK_KINDS;
use super::{Cell, Running};

impl Running {
    pub(super) fn press_in_pane(&mut self, id: SessionId, button: MouseButton, cell: Cell) {
        self.selecting.cell = Some(cell);
        if self.reports_mouse(id) {
            self.selecting.held = Some((id, button));
            self.send_report(id, MouseAction::Press, Some(button), cell);
        } else {
            self.begin_selection(id, cell);
        }
        self.changed();
    }

    pub(super) fn begin_selection(&mut self, id: SessionId, cell: Cell) {
        let count = self.selecting.count_click(cell);
        let extend = self.modifiers.shift_key() && count == 1;
        if let Some(session) = self.desk.sessions.get(id) {
            let mut terminal = session.terminal();
            let screen = terminal.screen_mut();
            if extend && screen.selection().is_some() {
                screen.extend_selection(cell.0, cell.1);
            } else {
                screen.start_selection(CLICK_KINDS[count - 1], cell.0, cell.1);
            }
        }
        self.selecting.drag = Some(id);
    }

    pub(super) fn drag_selection(&mut self, id: SessionId, point: Point) {
        let Some(cell) = self.cell_in_session(id, point) else {
            return;
        };
        if self.selecting.cell.replace(cell) == Some(cell) {
            return;
        }
        if let Some(session) = self.desk.sessions.get(id) {
            session
                .terminal()
                .screen_mut()
                .extend_selection(cell.0, cell.1);
        }
        self.window.request_redraw();
    }

    pub(super) fn terminal_release(&mut self, button: MouseButton) -> bool {
        if button == MouseButton::Left
            && let Some(id) = self.selecting.drag.take()
        {
            self.copy_primary(id);
            return true;
        }
        let Some((id, _)) = self.selecting.held.filter(|(_, held)| *held == button) else {
            return false;
        };
        self.selecting.held = None;
        if let Some(cell) = self
            .pointer
            .position
            .and_then(|point| self.cell_in_session(id, point))
        {
            self.send_report(id, MouseAction::Release, Some(button), cell);
        }
        true
    }
}
