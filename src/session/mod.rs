#[cfg(any(test, feature = "dump"))]
mod dump;
mod event;
pub(crate) mod journal;
mod launch;
pub mod pty;
mod replay;
mod sync;
mod threads;
mod title;
mod transcript;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::log_error;
use crate::term::Terminal;
use event::Route;
pub use event::{Notifier, SessionEvent, SessionId};
use journal::Journal;
pub use launch::SessionOptions;
use pty::{Pty, PtySize};
pub use title::starting_label;
pub use transcript::{
    MAX_TRANSCRIPT_BYTES, Recorded, TRANSCRIPT_SAVE_INTERVAL, TranscriptCopy, Transcripts,
};

const ENTER: [&[u8]; 2] = [b"\r", b"\r\n"];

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
        if bytes.is_empty() {
            return;
        }
        if ENTER.contains(&bytes.as_slice()) {
            self.terminal().screen_mut().ask(None);
        }
        let _ = self.input.send(bytes);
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
