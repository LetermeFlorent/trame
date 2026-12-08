use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use trame::log_error;

const PAUSE: Duration = Duration::from_millis(700);

pub struct Saver {
    path: PathBuf,
    buffer: gtk::TextBuffer,
    pending: RefCell<Option<glib::SourceId>>,
    dirty: Cell<bool>,
}

impl Saver {
    pub fn watch(path: PathBuf, buffer: &gtk::TextBuffer) -> Rc<Self> {
        let saver = Rc::new(Self {
            path,
            buffer: buffer.clone(),
            pending: RefCell::new(None),
            dirty: Cell::new(false),
        });
        let weak = Rc::downgrade(&saver);
        buffer.connect_changed(move |_| {
            if let Some(saver) = weak.upgrade() {
                schedule(&saver);
            }
        });
        saver
    }

    pub fn flush(&self) {
        if let Some(id) = self.pending.take() {
            id.remove();
        }
        if !self.dirty.replace(false) {
            return;
        }
        let (start, end) = self.buffer.bounds();
        let text = self.buffer.text(&start, &end, true);
        if let Err(error) = std::fs::write(&self.path, text.as_bytes()) {
            self.dirty.set(true);
            log_error!("a file could not be saved: {error}");
        }
    }
}

fn schedule(saver: &Rc<Saver>) {
    saver.dirty.set(true);
    if let Some(old) = saver.pending.take() {
        old.remove();
    }
    let weak = Rc::downgrade(saver);
    let id = glib::timeout_add_local_once(PAUSE, move || {
        if let Some(saver) = weak.upgrade() {
            saver.pending.take();
            saver.flush();
        }
    });
    saver.pending.replace(Some(id));
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.flush();
    }
}
