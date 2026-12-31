mod deferred;
mod leaving;
mod remotes;
mod screens;
mod secrets;
mod starting;

use std::collections::HashMap;
use std::path::PathBuf;

use crate::preferences::{DEFAULT_HISTORY_LINES, SecretAnswer};
use crate::session::pty::{ShellCommand, default_shell};
use crate::session::{Notifier, Session, SessionId, starting_label};
use crate::workspace::Workspace;

pub use deferred::Waiting;
pub use leaving::Leaving;
pub use remotes::RETRY;
pub use starting::ShellStart;

pub struct Sessions {
    map: HashMap<SessionId, Session>,
    origins: HashMap<SessionId, PathBuf>,
    waiting: HashMap<SessionId, Waiting>,
    answers: HashMap<SessionId, SecretAnswer>,
    remotes: HashMap<SessionId, remotes::Remote>,
    next: u64,
    shell: ShellCommand,
    notify: Notifier,
    history: usize,
    program_clipboard: bool,
    keeps_recent: bool,
}

impl Sessions {
    pub fn new(notify: Notifier) -> Self {
        Self {
            map: HashMap::new(),
            origins: HashMap::new(),
            waiting: HashMap::new(),
            answers: HashMap::new(),
            remotes: HashMap::new(),
            next: 0,
            shell: default_shell(),
            notify,
            history: DEFAULT_HISTORY_LINES,
            program_clipboard: true,
            keeps_recent: true,
        }
    }

    pub fn reserve(&mut self) -> SessionId {
        self.next += 1;
        SessionId(self.next)
    }

    pub fn live(&self, id: SessionId) -> Option<String> {
        self.get(id).and_then(Session::live).map(str::to_owned)
    }

    pub fn holds_live(&self, name: &str) -> bool {
        self.map
            .values()
            .any(|session| session.live() == Some(name))
    }

    pub fn in_tab(&self, tab: &str) -> Option<SessionId> {
        self.map
            .values()
            .find(|session| session.tab() == tab)
            .map(Session::id)
    }

    pub fn close_all(&mut self) {
        self.map.clear();
    }

    pub fn detach_all(&mut self) {
        self.map.values_mut().for_each(Session::detach);
    }

    pub fn get(&self, id: SessionId) -> Option<&Session> {
        self.map.get(&id)
    }

    pub fn active(&self, workspace: &Workspace) -> Option<&Session> {
        workspace.active_tab().and_then(|id| self.get(id))
    }

    pub fn resize(&mut self, id: SessionId, size: (usize, usize)) {
        if let Some(session) = self.map.get_mut(&id) {
            session.resize(size.0, size.1);
        }
    }

    pub fn remove(&mut self, id: SessionId) {
        self.origins.remove(&id);
        self.waiting.remove(&id);
        self.answers.remove(&id);
        self.remotes.remove(&id);
        self.map.remove(&id);
    }

    pub fn cwd(&self, id: SessionId) -> Option<PathBuf> {
        let known = self.map.get(&id).and_then(Session::cwd);
        known.or_else(|| self.origins.get(&id).cloned())
    }

    pub fn map(&self) -> &HashMap<SessionId, Session> {
        &self.map
    }

    pub fn label(&self, id: SessionId) -> String {
        if let Some(session) = self.map.get(&id) {
            return session.label();
        }
        if !self.waiting.contains_key(&id) {
            return String::new();
        }
        let cwd = self.origins.get(&id).map(PathBuf::as_path);
        starting_label(cwd, &self.shell.program)
    }

    pub fn output(&mut self, id: SessionId) {
        if let Some(session) = self.map.get(&id) {
            session.take_output();
        }
        self.answer_prompt(id);
    }
}
