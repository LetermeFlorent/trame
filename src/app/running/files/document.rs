use std::ops::BitOr;
use std::path::PathBuf;
use std::time::Instant;

use trame::geometry::Point;
use trame::session::SessionId;
use trame::ui::chrome::{document_spot, with_ruler};
use trame::workspace::{Document, Spot};

use super::LOOK_EVERY;
use crate::app::running::Running;

impl Running {
    pub(in crate::app::running) fn open_document(&mut self, path: PathBuf) {
        let workspace = &mut self.desk.workspace;
        match workspace.editor_tab(&path) {
            Some(id) => workspace.activate_tab(id),
            None => {
                let id = self.desk.sessions.reserve();
                self.desk.workspace.open_editor(id, path);
            }
        }
    }

    pub(in crate::app::running) fn sync_documents(&mut self) {
        let workspace = &self.desk.workspace;
        self.documents
            .retain(|id, _| workspace.locate(*id).is_some() && workspace.tab_editor(*id).is_some());
        let shown = self.frame.panes.iter().filter_map(|pane| pane.active);
        for id in shown.collect::<Vec<_>>() {
            if let Some(path) = self.desk.workspace.tab_editor(id) {
                let path = path.to_path_buf();
                self.documents
                    .entry(id)
                    .or_insert_with(|| Document::open(&path));
            }
        }
        for pane in &self.frame.panes {
            if let Some(document) = pane.active.and_then(|id| self.documents.get_mut(&id)) {
                with_ruler(&mut self.text, &self.metrics, pane, |ruler| {
                    document.arrange(ruler)
                });
            }
        }
        let documents = &self.documents;
        self.frame
            .mark_documents(|id| documents.get(&id).is_some_and(Document::is_markdown));
    }

    pub(in crate::app::running) fn save_documents(&mut self, now: Instant) -> Option<Instant> {
        let mut next = None;
        for document in self.documents.values_mut() {
            if document.save_at().is_some_and(|at| at <= now) {
                document.save_logged();
            }
            next = next.into_iter().chain(document.save_at()).min();
        }
        next
    }

    pub(in crate::app::running) fn flush_documents(&mut self) {
        for document in self.documents.values_mut() {
            document.save_logged();
        }
    }

    pub(in crate::app::running) fn toggle_document(&mut self, pane: trame::workspace::PaneId) {
        let id = self.frame.pane(pane).and_then(|pane| pane.active);
        if let Some(document) = id.and_then(|id| self.documents.get_mut(&id)) {
            document.toggle_preview();
        }
    }

    pub(in crate::app::running) fn follow_documents(&mut self, now: Instant) -> Option<Instant> {
        if self.documents.is_empty() || !self.view.window_focused {
            self.look_at = None;
            return None;
        }
        if self.look_at.is_none_or(|due| due <= now) {
            self.look_at = Some(now + LOOK_EVERY);
            let follow = |document: &mut Document| document.follow();
            if self
                .documents
                .values_mut()
                .map(follow)
                .fold(false, BitOr::bitor)
            {
                self.changed();
            }
        }
        self.look_at
    }

    pub(in crate::app::running) fn press_document(&mut self, point: Point) {
        self.pointer.document = None;
        let Some((id, spot)) = self.document_under(point) else {
            return;
        };
        let count = self.selecting.count_click(spot);
        let extend = self.modifiers.shift_key();
        let Some(document) = self.documents.get_mut(&id) else {
            return;
        };
        match count {
            1 => {
                document.place(spot, extend);
                self.pointer.document = Some(id);
            }
            2 => document.select_word(spot),
            _ => document.select_line(spot.0),
        }
    }

    pub(in crate::app::running) fn drag_document(&mut self, point: Point) -> bool {
        let Some(id) = self.pointer.document else {
            return false;
        };
        let shown = self.frame.panes.iter().find(|pane| pane.active == Some(id));
        let Some((pane, document)) = shown.zip(self.documents.get_mut(&id)) else {
            self.pointer.document = None;
            return false;
        };
        let beyond = match point.y {
            y if y < pane.terminal.y => -1,
            y if y >= pane.terminal.bottom() => 1,
            _ => 0,
        };
        with_ruler(&mut self.text, &self.metrics, pane, |ruler| {
            if beyond != 0 {
                document.scroll_by(beyond, ruler);
                document.arrange(ruler);
            }
        });
        let spot = document_spot(&mut self.text, &self.metrics, pane, document, point);
        if let Some(spot) = spot {
            document.place(spot, true);
        }
        self.window.request_redraw();
        true
    }

    fn document_under(&mut self, point: Point) -> Option<(SessionId, Spot)> {
        let mut panes = self.frame.panes.iter();
        let pane = panes.find(|pane| pane.body.contains(point))?;
        let id = pane.active?;
        let document = self.documents.get(&id)?;
        document_spot(&mut self.text, &self.metrics, pane, document, point).map(|spot| (id, spot))
    }

    pub(in crate::app::running) fn scroll_document(&mut self, lines: isize) -> bool {
        let Some(point) = self.pointer.position else {
            return false;
        };
        let Some(pane) = self
            .frame
            .panes
            .iter()
            .find(|pane| pane.body.contains(point))
        else {
            return false;
        };
        let Some(document) = pane.active.and_then(|id| self.documents.get_mut(&id)) else {
            return false;
        };
        with_ruler(&mut self.text, &self.metrics, pane, |ruler| {
            document.scroll_by(-lines, ruler)
        });
        self.window.request_redraw();
        true
    }
}
