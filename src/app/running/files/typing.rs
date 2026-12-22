use winit::event::KeyEvent;

use trame::session::SessionId;
use trame::ui::chrome::with_ruler;
use trame::workspace::{Document, Ruler};

use super::keys::{Act, act};
use crate::app::running::Running;
use crate::app::running::keys::read_clipboard;

impl Running {
    pub(in crate::app::running) fn active_document(&self) -> Option<SessionId> {
        let id = self.desk.workspace.active_tab()?;
        self.documents.contains_key(&id).then_some(id)
    }

    pub(in crate::app::running) fn document_key(&mut self, event: &KeyEvent) -> bool {
        let Some(id) = self.active_document() else {
            return false;
        };
        let platform = self.metrics.platform;
        let text = event.text.as_deref();
        if let Some(act) = act(&event.logical_key, text, self.modifiers, platform) {
            self.document_act(id, act);
        }
        true
    }

    fn document_act(&mut self, id: SessionId, act: Act) {
        match act {
            Act::Copy => return self.copy_document(id),
            Act::Paste => return self.paste_document(id),
            Act::Cut => self.copy_document(id),
            _ => {}
        }
        self.edit_document(id, |document, ruler| match act {
            Act::Go(step) => document.go(step, ruler),
            Act::Extend(step) => document.extend(step, ruler),
            Act::Erase(step) => _ = document.erase(step),
            Act::Insert(text) => _ = document.insert(text),
            Act::Cut => _ = document.cut(),
            Act::SelectAll => document.select_all(),
            Act::Undo => _ = document.undo(),
            Act::Redo => _ = document.redo(),
            Act::Save => document.save_logged(),
            Act::Copy | Act::Paste => {}
        });
    }

    pub(in crate::app::running) fn document_text(&mut self, text: &str) -> bool {
        let Some(id) = self.active_document() else {
            return false;
        };
        self.edit_document(id, |document, _| _ = document.insert(text));
        true
    }

    pub(in crate::app::running) fn copy_document(&self, id: SessionId) {
        let document = self.documents.get(&id);
        if let Some(text) = document.and_then(Document::selected_text) {
            self.copied.write(&text);
        }
    }

    fn paste_document(&mut self, id: SessionId) {
        if let Some(text) = read_clipboard() {
            self.edit_document(id, |document, _| _ = document.insert(&text));
        }
    }

    fn edit_document(&mut self, id: SessionId, act: impl FnOnce(&mut Document, &mut Ruler)) {
        let shown = self.frame.panes.iter().find(|pane| pane.active == Some(id));
        if let Some((pane, document)) = shown.zip(self.documents.get_mut(&id)) {
            with_ruler(&mut self.text, &self.metrics, pane, |ruler| {
                act(document, ruler);
                document.reveal(ruler);
            });
            self.window.request_redraw();
        }
    }
}
