use std::path::PathBuf;
use std::time::Instant;

use trame::geometry::Point;
use trame::ui::chrome::{document_line, document_rows, document_style};
use trame::ui::frame::PaneFrame;
use trame::workspace::{Document, shown_text};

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

    pub(in crate::app::running) fn place_document_cursor(&mut self, point: Point) {
        let Some(pane) = self
            .frame
            .panes
            .iter()
            .find(|pane| pane.body.contains(point))
        else {
            return;
        };
        let pane: PaneFrame = pane.clone();
        let Some(id) = pane.active else {
            return;
        };
        let metrics = self.metrics;
        let Some(document) = self.documents.get_mut(&id) else {
            return;
        };
        if !document.takes_input() {
            return;
        }
        let height = document_line(&metrics);
        let offset = ((point.y - pane.terminal.y) / height).floor().max(0.0) as usize;
        let line = (document.first() + offset).min(document.lines().len() - 1);
        let text = &document.lines()[line];
        let style = document_style(&metrics);
        let wanted = point.x - pane.terminal.x;
        let starts: Vec<usize> = text.char_indices().map(|(index, _)| index).collect();
        let shown = |end: usize| shown_text(&text[..end]);
        let past =
            starts.partition_point(|&end| self.text.layout(&shown(end), style).width < wanted);
        let column = starts.get(past).copied().unwrap_or(text.len());
        document.place(line, column);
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
        let rows = document_rows(pane, &self.metrics);
        let Some(document) = pane.active.and_then(|id| self.documents.get_mut(&id)) else {
            return false;
        };
        document.scroll_by(-lines, rows);
        self.window.request_redraw();
        true
    }
}
