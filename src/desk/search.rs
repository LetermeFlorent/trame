use crate::session::{Session, SessionId};
use crate::term::{Step, Tally};

use super::Desk;

#[derive(Default)]
pub struct Finder {
    open: bool,
    text: String,
    on: Option<SessionId>,
}

impl Finder {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

impl Desk {
    pub fn open_search(&mut self) {
        self.finder.open = true;
        self.follow_search();
    }

    pub fn close_search(&mut self) {
        self.finder.open = false;
        self.follow_search();
    }

    pub fn search(&mut self, text: &str) {
        text.clone_into(&mut self.finder.text);
        self.follow_search();
    }

    pub fn step_search(&mut self, step: Step) {
        self.follow_search();
        if let Some(session) = self.searched() {
            session.terminal().screen_mut().step_search(step);
        }
    }

    pub fn search_tally(&self) -> Option<Tally> {
        self.searched()?.terminal().screen().search_tally()
    }

    pub fn search_found(&self) -> bool {
        self.search_tally().is_some_and(|tally| tally.total > 0)
    }

    pub fn search_count(&self) -> String {
        match self.search_tally() {
            _ if self.finder.text.trim().is_empty() => String::new(),
            None => String::new(),
            Some(Tally { total: 0, .. }) => self.strings.no_result.to_owned(),
            Some(Tally { rank, total }) => format!("{rank} / {total}"),
        }
    }

    pub fn follow_search(&mut self) {
        let active = self.workspace.active_tab().filter(|_| self.finder.open);
        if self.finder.on != active {
            self.release_search();
            self.finder.on = active;
        }
        if let Some(session) = self.searched() {
            session.terminal().screen_mut().search(&self.finder.text);
        }
    }

    pub(super) fn release_search(&mut self) {
        if let Some(session) = self.searched() {
            session.terminal().screen_mut().stop_search();
        }
        self.finder.on = None;
    }

    fn searched(&self) -> Option<&Session> {
        self.sessions.get(self.finder.on?)
    }
}
