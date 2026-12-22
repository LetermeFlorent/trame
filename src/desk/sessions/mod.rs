mod deferred;
mod remotes;
mod screens;
mod secrets;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::preferences::{DEFAULT_HISTORY_LINES, SecretAnswer};
use crate::session::pty::{ShellCommand, default_shell};
use crate::session::{Notifier, Session, SessionId, SessionOptions, starting_label};
use crate::term::ReportedColors;
use crate::workspace::Workspace;

pub use deferred::Waiting;
pub use remotes::RETRY;

pub struct Leaving {
    session: Option<Session>,
    origin: Option<PathBuf>,
    waiting: Option<Waiting>,
}

pub struct ShellStart<'a> {
    pub cwd: Option<&'a Path>,
    pub size: (usize, usize),
    pub colors: ReportedColors,
    pub transcript: &'a [u8],
}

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

    pub fn spawn(&mut self, id: SessionId, start: &ShellStart) -> io::Result<()> {
        let cwd = start.cwd.filter(|path| path.is_dir());
        let options = SessionOptions {
            shell: &self.shell,
            cwd,
            rows: start.size.0,
            cols: start.size.1,
            history: self.history,
            colors: start.colors,
            transcript: start.transcript,
        };
        let session = Session::spawn(id, &options, self.notify.clone())?;
        self.remotes.remove(&id);
        self.prepare(&session);
        self.map.insert(id, session);
        if let Some(path) = cwd {
            self.origins.insert(id, path.to_path_buf());
        }
        Ok(())
    }

    pub fn attach(&mut self, id: SessionId, name: &str, start: &ShellStart) -> io::Result<()> {
        let options = SessionOptions {
            shell: &self.shell,
            cwd: None,
            rows: start.size.0,
            cols: start.size.1,
            history: self.history,
            colors: start.colors,
            transcript: start.transcript,
        };
        let session = Session::attach(id, name, &options, self.notify.clone())?;
        self.remotes.remove(&id);
        self.prepare(&session);
        self.map.insert(id, session);
        Ok(())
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

    pub fn working(&self, id: SessionId) -> bool {
        self.get(id)
            .is_some_and(|session| session.terminal().screen().program_working())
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

    pub fn hand_off(&mut self, id: SessionId) -> Leaving {
        self.answers.remove(&id);
        self.remotes.remove(&id);
        Leaving {
            session: self.map.remove(&id),
            origin: self.origins.remove(&id),
            waiting: self.waiting.remove(&id),
        }
    }

    pub fn take_in(&mut self, leaving: Leaving) -> SessionId {
        let id = self.reserve();
        if let Some(mut session) = leaving.session {
            session.hand_over(id, self.notify.clone());
            self.prepare(&session);
            self.map.insert(id, session);
        }
        if let Some(origin) = leaving.origin {
            self.origins.insert(id, origin);
        }
        if let Some(waiting) = leaving.waiting {
            self.waiting.insert(id, waiting);
        }
        id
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
