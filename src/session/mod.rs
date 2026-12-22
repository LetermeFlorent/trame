#[cfg(any(test, feature = "dump"))]
mod dump;
pub(crate) mod journal;
pub mod pty;
mod replay;
mod sync;
mod threads;
mod title;
mod transcript;

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::log_error;
use crate::term::{ReportedColors, Terminal};
use journal::Journal;
use pty::{Attached, Pty, PtyOptions, PtySize, ShellCommand};
pub use title::starting_label;
pub use transcript::{
    MAX_TRANSCRIPT_BYTES, Recorded, TRANSCRIPT_SAVE_INTERVAL, TranscriptCopy, Transcripts,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    Output(SessionId),
    Exited(SessionId),
}

pub type Notifier = Arc<dyn Fn(SessionEvent) + Send + Sync>;

type Route = Arc<Mutex<(Notifier, SessionId)>>;

impl SessionEvent {
    fn for_session(self, id: SessionId) -> Self {
        match self {
            Self::Output(_) => Self::Output(id),
            Self::Exited(_) => Self::Exited(id),
        }
    }
}

fn routed(route: &Route) -> Notifier {
    let route = Arc::clone(route);
    Arc::new(move |event| {
        let (notify, id) = lock(&route).clone();
        notify(event.for_session(id));
    })
}

pub struct SessionOptions<'a> {
    pub shell: &'a ShellCommand,
    pub cwd: Option<&'a Path>,
    pub rows: usize,
    pub cols: usize,
    pub history: usize,
    pub colors: ReportedColors,
    pub transcript: &'a [u8],
}

pub struct Session {
    id: SessionId,
    terminal: Arc<Mutex<Terminal>>,
    input: Sender<Vec<u8>>,
    pending: Arc<AtomicBool>,
    route: Route,
    journal: Option<Arc<Journal>>,
    pty: Option<Pty>,
    tab: String,
    size: (usize, usize),
    wanted: Arc<Mutex<PtySize>>,
    shell: String,
}

impl Session {
    pub fn spawn(id: SessionId, options: &SessionOptions, notify: Notifier) -> io::Result<Self> {
        let rows = options.rows.max(1);
        let cols = options.cols.max(1);
        let spawned = pty::spawn(&PtyOptions {
            shell: options.shell,
            cwd: options.cwd,
            size: PtySize::new(rows, cols),
        })?;
        let started = Attached {
            spawned,
            backlog: Vec::new(),
            size: PtySize::new(rows, cols),
        };
        Self::start(id, options, started, notify)
    }

    pub fn attach(
        id: SessionId,
        name: &str,
        options: &SessionOptions,
        notify: Notifier,
    ) -> io::Result<Self> {
        let session = Self::start(id, options, pty::attach(name)?, notify)?;
        if let Some(pty) = &session.pty {
            pty.nudge(Arc::clone(&session.wanted));
        }
        Ok(session)
    }

    fn start(
        id: SessionId,
        options: &SessionOptions,
        started: Attached,
        notify: Notifier,
    ) -> io::Result<Self> {
        let Attached {
            spawned,
            backlog,
            size,
        } = started;
        let (rows, cols) = (usize::from(size.rows), usize::from(size.cols));
        let terminal = replay::restored(options, &backlog, (rows, cols));
        let terminal = Arc::new(Mutex::new(terminal));
        let journal = spawned.journal.map(Arc::new);
        let (input, queue) = mpsc::channel();
        let pending = Arc::new(AtomicBool::new(false));
        let route: Route = Arc::new(Mutex::new((notify, id)));
        let notify = routed(&route);
        threads::spawn_writer(spawned.writer, queue)?;
        threads::spawn_reader(threads::Reader {
            id,
            source: spawned.reader,
            shell: spawned.pty.process_id(),
            terminal: terminal.clone(),
            journal: journal.clone(),
            input: input.clone(),
            pending: pending.clone(),
            notify: notify.clone(),
        })?;
        threads::spawn_waiter(id, spawned.child, notify)?;
        Ok(Self {
            id,
            terminal,
            input,
            pending,
            route,
            journal,
            pty: Some(spawned.pty),
            tab: spawned.tab,
            size: (rows, cols),
            wanted: Arc::new(Mutex::new(PtySize::new(rows, cols))),
            shell: title::shell_name(&options.shell.program),
        })
    }

    pub fn live(&self) -> Option<&str> {
        self.pty.as_ref().and_then(Pty::live)
    }

    pub fn tab(&self) -> &str {
        &self.tab
    }

    pub fn detach(&mut self) {
        let quiet: Notifier = Arc::new(|_| {});
        *lock(&self.route) = (quiet, self.id);
        if let Some(pty) = &self.pty {
            pty.detach();
        }
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn hand_over(&mut self, id: SessionId, notify: Notifier) {
        self.id = id;
        *lock(&self.route) = (notify, id);
        self.pending.store(false, Ordering::Release);
    }

    pub fn terminal(&self) -> MutexGuard<'_, Terminal> {
        lock(&self.terminal)
    }

    pub fn shared_terminal(&self) -> Arc<Mutex<Terminal>> {
        Arc::clone(&self.terminal)
    }

    pub fn recorded(&self) -> Recorded {
        (Arc::clone(&self.terminal), self.journal.clone())
    }

    pub fn keep_recent(&self, kept: bool) {
        if let Some(journal) = &self.journal {
            journal.set_recording(kept);
        }
    }

    pub fn write(&self, bytes: impl Into<Vec<u8>>) {
        let bytes = bytes.into();
        if !bytes.is_empty() {
            let _ = self.input.send(bytes);
        }
    }

    pub fn take_output(&self) {
        self.pending.swap(false, Ordering::AcqRel);
    }

    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    pub fn resize(&mut self, rows: usize, cols: usize) {
        let size = (rows.max(1), cols.max(1));
        if size == self.size {
            return;
        }
        self.size = size;
        {
            let mut terminal = self.terminal();
            terminal.screen_mut().resize(size.0, size.1);
            if let Some(journal) = &self.journal {
                journal.record(&transcript::size_mark(size.0, size.1));
            }
        }
        if let Some(pty) = &self.pty {
            let mut wanted = lock(&self.wanted);
            *wanted = PtySize::new(size.0, size.1);
            if let Err(error) = pty.resize(*wanted) {
                log_error!("resizing the terminal failed: {error}");
            }
        }
    }

    pub fn shell_id(&self) -> Option<u32> {
        self.pty.as_ref().map(Pty::process_id)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(pty) = self.pty.take() {
            pty.release();
            let _ = thread::Builder::new()
                .name("trame-close".into())
                .spawn(move || drop(pty));
        }
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
