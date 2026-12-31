use std::time::Instant;

use crate::preferences::{Preferences, Recall};
use crate::session::{Session, SessionId};
use crate::term::ReportedColors;

use super::Sessions;

impl Sessions {
    pub(super) fn prepare(&self, session: &Session) {
        let mut terminal = session.terminal();
        let screen = terminal.screen_mut();
        screen.set_clipboard_writes(self.program_clipboard);
        drop(terminal);
        session.keep_recent(self.keeps_recent);
    }

    pub fn working(&self, id: SessionId) -> bool {
        self.get(id)
            .is_some_and(|session| session.terminal().screen().program_working())
    }

    pub fn needs_answer(&self, id: SessionId) -> bool {
        self.get(id)
            .is_some_and(|session| session.terminal().screen().program_asking())
    }

    pub fn question(&self, id: SessionId) -> Option<String> {
        let terminal = self.get(id)?.terminal();
        terminal.screen().question().map(str::to_owned)
    }

    pub fn resting(&self, id: SessionId) -> bool {
        self.get(id)
            .is_some_and(|session| session.terminal().screen().program_resting())
    }

    pub fn quiet_deadline(&self, now: Instant) -> Option<Instant> {
        self.map
            .values()
            .filter_map(|session| session.terminal().screen().program_working_until(now))
            .min()
    }

    pub fn follow_preferences(&mut self, preferences: &Preferences) {
        self.set_history(preferences.history_lines);
        self.set_program_clipboard(preferences.program_clipboard);
        self.set_keeps_recent(preferences.recalls(Recall::Text));
    }

    pub fn set_keeps_recent(&mut self, kept: bool) {
        self.keeps_recent = kept;
        for session in self.map.values() {
            session.keep_recent(kept);
        }
    }

    pub fn set_colors(&self, colors: ReportedColors) {
        for session in self.map.values() {
            session.terminal().screen_mut().set_reported_colors(colors);
        }
    }

    pub fn set_history(&mut self, lines: usize) {
        self.history = lines;
        for session in self.map.values() {
            session.terminal().screen_mut().set_history(lines);
        }
    }

    pub fn set_program_clipboard(&mut self, allowed: bool) {
        self.program_clipboard = allowed;
        for session in self.map.values() {
            session
                .terminal()
                .screen_mut()
                .set_clipboard_writes(allowed);
        }
    }
}
