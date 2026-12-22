use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gio, glib};
use trame::files::{Loaded, TextFile};
use trame::log_error;

const PAUSE: Duration = Duration::from_millis(700);
const SETTLE: Duration = Duration::from_millis(200);

pub struct Saver {
    file: RefCell<TextFile>,
    text: gtk::TextView,
    banner: adw::Banner,
    pending: RefCell<Option<glib::SourceId>>,
    dirty: Cell<bool>,
    adopting: Cell<bool>,
    looking: Cell<bool>,
    monitor: RefCell<Option<gio::FileMonitor>>,
}

impl Saver {
    pub fn watch(file: TextFile, text: &gtk::TextView, banner: &adw::Banner) -> Rc<Self> {
        let saver = Rc::new(Self {
            file: RefCell::new(file),
            text: text.clone(),
            banner: banner.clone(),
            pending: RefCell::new(None),
            dirty: Cell::new(false),
            adopting: Cell::new(false),
            looking: Cell::new(false),
            monitor: RefCell::new(None),
        });
        let weak = Rc::downgrade(&saver);
        text.buffer().connect_changed(move |_| {
            if let Some(saver) = weak.upgrade().filter(|saver| !saver.adopting.get()) {
                schedule(&saver);
            }
        });
        saver.watch_disk();
        saver
    }

    pub fn flush(&self) {
        if let Some(id) = self.pending.take() {
            id.remove();
        }
        if !self.dirty.replace(false) {
            return;
        }
        let buffer = self.text.buffer();
        let (start, end) = buffer.bounds();
        let text = buffer.text(&start, &end, true);
        match self.file.borrow_mut().save(&text) {
            Ok(None) => {}
            Ok(Some(kept)) => log_error!(
                "a file changed while it was edited, the other version is in {}",
                kept.display()
            ),
            Err(error) => {
                self.dirty.set(true);
                log_error!("a file could not be saved: {error}");
            }
        }
    }

    fn watch_disk(self: &Rc<Self>) {
        let file = gio::File::for_path(self.file.borrow().path());
        let flags = gio::FileMonitorFlags::WATCH_MOVES;
        let monitor = match file.monitor_file(flags, gio::Cancellable::NONE) {
            Ok(monitor) => monitor,
            Err(error) => return log_error!("a file is not watched: {error}"),
        };
        let weak = Rc::downgrade(self);
        monitor.connect_changed(move |_, _, _, _| {
            let Some(saver) = weak.upgrade().filter(|saver| !saver.looking.replace(true)) else {
                return;
            };
            let weak = Rc::downgrade(&saver);
            glib::timeout_add_local_once(SETTLE, move || {
                if let Some(saver) = weak.upgrade() {
                    saver.looking.set(false);
                    saver.follow();
                }
            });
        });
        self.monitor.replace(Some(monitor));
    }

    pub fn follow(&self) {
        if self.dirty.get() {
            return;
        }
        let reloaded = self.file.borrow_mut().reload();
        match reloaded {
            Ok(Some(loaded)) => {
                self.adopting.set(true);
                fill(&self.text, &self.banner, &loaded);
                self.adopting.set(false);
            }
            Ok(None) => {}
            Err(error) => log_error!("a changed file could not be read: {error}"),
        }
    }
}

pub fn fill(text: &gtk::TextView, banner: &adw::Banner, loaded: &Loaded) {
    let buffer = text.buffer();
    let (start, end) = buffer.bounds();
    let old = buffer.text(&start, &end, true);
    let same = |(a, b): &(char, char)| a == b;
    let head = old
        .chars()
        .zip(loaded.text.chars())
        .take_while(same)
        .count();
    let (old_length, new_length) = (old.chars().count(), loaded.text.chars().count());
    let most = old_length.min(new_length) - head;
    let ends = old.chars().rev().zip(loaded.text.chars().rev());
    let tail = ends.take(most).take_while(same).count();
    let mut start = buffer.iter_at_offset(head as i32);
    let mut end = buffer.iter_at_offset((old_length - tail) as i32);
    let fresh: String = loaded
        .text
        .chars()
        .skip(head)
        .take(new_length - tail - head)
        .collect();
    buffer.begin_user_action();
    buffer.delete(&mut start, &mut end);
    buffer.insert(&mut start, &fresh);
    buffer.end_user_action();
    text.set_editable(loaded.editable);
    text.set_cursor_visible(loaded.editable);
    banner.set_revealed(!loaded.editable && !loaded.text.is_empty());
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
        if let Some(monitor) = self.monitor.take() {
            monitor.cancel();
        }
        self.flush();
    }
}
