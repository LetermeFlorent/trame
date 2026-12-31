use std::io;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::files::write_atomic;
use crate::log_error;
use crate::workspace::{Snapshot, WindowSnapshot, Workspace};

use super::{Slot, write};

const SAVE_INTERVAL: Duration = Duration::from_secs(1);

pub struct Saver {
    slot: Slot,
    last_layout: Option<Workspace>,
    last_write: Option<Instant>,
    last_window: Option<WindowSnapshot>,
    dirty: bool,
    failing: bool,
    pending: Option<JoinHandle<io::Result<()>>>,
}

impl Saver {
    pub fn new(slot: Slot) -> Self {
        Self {
            slot,
            last_layout: None,
            last_write: None,
            last_window: None,
            dirty: false,
            failing: false,
            pending: None,
        }
    }

    pub fn owns(&self) -> bool {
        self.slot.owns()
    }

    pub fn keeps_session(&self) -> bool {
        self.slot.owns() && !self.failing
    }

    pub fn transcript_dir(&self) -> Option<PathBuf> {
        self.slot.transcript_dir()
    }

    pub fn slot(&self) -> &Slot {
        &self.slot
    }

    pub fn stop(&mut self) {
        self.wait_for_write();
        self.slot = Slot::new(None, self.slot.index());
    }

    pub fn baseline(&mut self, workspace: &Workspace) {
        self.last_layout = Some(workspace.clone());
    }

    pub fn touch(&mut self) {
        self.dirty = true;
    }

    pub fn watch(&mut self, workspace: &Workspace) {
        if self.last_layout.as_ref() != Some(workspace) {
            self.last_layout = Some(workspace.clone());
            self.dirty = true;
        }
    }

    pub fn remember_window(&mut self, window: Option<WindowSnapshot>) -> Option<WindowSnapshot> {
        if window.is_some() {
            self.last_window = window;
        }
        self.last_window
    }

    pub fn due(&self, now: Instant) -> Option<Instant> {
        if !self.slot.owns() {
            return None;
        }
        let next = self.last_write.map_or(now, |last| last + SAVE_INTERVAL);
        match (self.writing(), self.dirty) {
            (true, _) => Some(next.max(now + SAVE_INTERVAL)),
            (false, true) => Some(next),
            (false, false) => None,
        }
    }

    pub fn writing(&self) -> bool {
        self.pending.is_some()
    }

    pub fn settle(&mut self) {
        if self.pending.as_ref().is_some_and(JoinHandle::is_finished) {
            self.wait_for_write();
        }
    }

    pub fn save_later(&mut self, snapshot: &Snapshot) {
        if self.writing() {
            return;
        }
        self.last_write = Some(Instant::now());
        let Some(path) = self.slot.session_path() else {
            return;
        };
        let text = match snapshot.to_json() {
            Ok(text) => text,
            Err(error) => return self.record(Err(io::Error::other(error))),
        };
        self.dirty = false;
        let spawned = thread::Builder::new()
            .name("trame-save".into())
            .spawn(move || write_atomic(&path, text.as_bytes()));
        match spawned {
            Ok(handle) => self.pending = Some(handle),
            Err(error) => self.record(Err(error)),
        }
    }

    pub fn save(&mut self, snapshot: &Snapshot) {
        self.wait_for_write();
        self.last_write = Some(Instant::now());
        let Some(path) = self.slot.session_path() else {
            return;
        };
        self.dirty = false;
        self.record(write(&path, snapshot));
    }

    fn wait_for_write(&mut self) {
        if let Some(handle) = self.pending.take() {
            let result = handle
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("the save stopped halfway")));
            self.record(result);
        }
    }

    fn record(&mut self, result: io::Result<()>) {
        match result {
            Ok(()) => self.failing = false,
            Err(error) => {
                if !self.failing {
                    log_error!("the session could not be saved: {error}");
                }
                self.failing = true;
                self.dirty = true;
            }
        }
    }
}
