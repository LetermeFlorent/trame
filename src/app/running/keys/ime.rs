use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::Ime;

use trame::geometry::{Point, Rect};
use trame::ui::terminal::{CursorPlace, Preedit};

use crate::app::running::Running;

impl Running {
    pub(in crate::app::running) fn ime(&mut self, ime: Ime) {
        self.view.preedit = None;
        match ime {
            Ime::Commit(text) if self.ime.is_some() && !self.frame.blocked => {
                if !self.document_text(&text) {
                    self.write_to_active(|_| text.into_bytes())
                }
            }
            Ime::Preedit(text, cursor) if !text.is_empty() => {
                self.view.preedit = Some(Preedit { text, cursor })
            }
            _ => {}
        }
        self.window.request_redraw();
    }

    pub(in crate::app::running) fn sync_ime(&mut self) {
        let wanted = self.view.window_focused
            && !self.frame.blocked
            && self.desk.closing.is_none()
            && self.picture.is_none()
            && self.menu.is_none()
            && self.editing.is_none()
            && self.setting_field.is_none()
            && self.settings.is_none();
        if !wanted {
            if self.ime.take().is_some() {
                self.window.set_ime_allowed(false);
                self.view.preedit = None;
            }
            return;
        }
        let area = self.ime_area().or(self.ime).unwrap_or_default();
        if self.ime == Some(area) {
            return;
        }
        if self.ime.is_none() {
            self.window.set_ime_allowed(true);
        }
        self.ime = Some(area);
        self.window.set_ime_cursor_area(
            PhysicalPosition::new(area.x, area.y),
            PhysicalSize::new(area.width, area.height),
        );
    }

    fn ime_area(&self) -> Option<Rect> {
        let pane = self.frame.panes.iter().find(|pane| pane.focused)?;
        let id = pane.active?;
        let session = self.desk.sessions.get(id)?;
        let terminal = session.terminal();
        let place = CursorPlace::caret(terminal.screen())?;
        let metrics = self.text.cell_metrics();
        let scroll = (self.motion.scroll_offset(id) * metrics.height).round();
        let origin = Point::new(pane.terminal.x, pane.terminal.y + scroll);
        let cell = place.rect(origin, &metrics);
        let Some(preedit) = &self.view.preedit else {
            return Some(cell);
        };
        let right = origin.x + terminal.screen().grid().cols() as f32 * metrics.width;
        let bounds = (origin.x, right);
        Some(preedit.place(cell, bounds, &metrics).caret.unwrap_or(cell))
    }
}
