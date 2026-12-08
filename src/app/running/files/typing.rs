use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};

use trame::ui::chrome::document_rows;
use trame::workspace::{Document, Move};

use crate::app::running::Running;

impl Running {
    fn active_document(&mut self) -> Option<&mut Document> {
        let id = self.desk.workspace.active_tab()?;
        self.documents.get_mut(&id)
    }

    pub(in crate::app::running) fn document_key(&mut self, event: &KeyEvent) -> bool {
        let rows = self.active_rows();
        let ctrl = self.modifiers.control_key() || self.modifiers.alt_key();
        let Some(document) = self.active_document() else {
            return false;
        };
        match &event.logical_key {
            Key::Named(NamedKey::Enter) => _ = document.insert("\n"),
            Key::Named(NamedKey::Tab) => _ = document.insert("\t"),
            Key::Named(NamedKey::Backspace) => _ = document.erase_back(),
            Key::Named(NamedKey::Delete) => _ = document.erase_forward(),
            Key::Named(NamedKey::ArrowLeft) => document.go(Move::Left),
            Key::Named(NamedKey::ArrowRight) => document.go(Move::Right),
            Key::Named(NamedKey::ArrowUp) => document.go(Move::Up),
            Key::Named(NamedKey::ArrowDown) => document.go(Move::Down),
            Key::Named(NamedKey::Home) => document.go(Move::Home),
            Key::Named(NamedKey::End) => document.go(Move::End),
            Key::Named(NamedKey::PageUp) => document.go(Move::PageUp(rows)),
            Key::Named(NamedKey::PageDown) => document.go(Move::PageDown(rows)),
            _ if ctrl => {}
            _ => {
                let typed = event.text.as_deref().unwrap_or_default();
                if !typed.chars().any(char::is_control) {
                    document.insert(typed);
                }
            }
        }
        if document.preview().is_none() {
            document.reveal(rows);
        }
        self.window.request_redraw();
        true
    }

    pub(in crate::app::running) fn document_text(&mut self, text: &str) -> bool {
        let rows = self.active_rows();
        let Some(document) = self.active_document() else {
            return false;
        };
        document.insert(text);
        document.reveal(rows);
        self.window.request_redraw();
        true
    }

    fn active_rows(&self) -> usize {
        let id = self.desk.workspace.active_tab();
        self.frame
            .panes
            .iter()
            .find(|pane| pane.active.is_some() && pane.active == id)
            .map_or(1, |pane| document_rows(pane, &self.metrics))
    }
}
