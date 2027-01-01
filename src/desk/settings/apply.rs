use crate::preferences::{Preferences, Recall};

use super::Desk;

impl Desk {
    pub(super) fn apply_preferences(&mut self, previous: &Preferences) {
        let current = &self.preferences;
        self.workspace.set_numbering(current.numbering);
        let wanted = current.power_switches();
        if previous.power_switches() != wanted {
            self.power.set_enabled(wanted);
        }
        let keeps_text = current.recalls(Recall::Text);
        if previous.recalls(Recall::Text) != keeps_text {
            self.sessions.set_keeps_recent(keeps_text);
            match keeps_text {
                true => self.transcripts.hurry(),
                false => {
                    self.transcripts.clear();
                    self.closed.forget_texts();
                }
            }
        }
        if previous.history_lines != current.history_lines {
            self.sessions.set_history(current.history_lines);
        }
        if previous.program_clipboard != current.program_clipboard {
            self.sessions
                .set_program_clipboard(current.program_clipboard);
        }
    }
}
