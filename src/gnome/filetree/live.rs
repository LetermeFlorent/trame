use std::cell::{Cell, RefCell};
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use trame::log_error;
use trame::workspace::{FileEntry, PAGE, list_capped, splices};

use super::listing::entry_of;

const SETTLE: Duration = Duration::from_millis(150);
const LONGEST_SETTLE: Duration = Duration::from_secs(5);
const REST_FOR_WORK: u32 = 20;

pub(super) type Listed = Rc<RefCell<Vec<Weak<Folder>>>>;

pub(super) struct Folder {
    path: PathBuf,
    store: glib::WeakRef<gio::ListStore>,
    monitor: RefCell<Option<gio::FileMonitor>>,
    waiting: Cell<bool>,
    asked: Cell<u64>,
    settle: Cell<Duration>,
}

pub(super) struct Rest {
    folder: Weak<Folder>,
    entries: RefCell<Vec<FileEntry>>,
}

pub(super) fn filled(path: PathBuf, listed: &Listed) -> gio::ListStore {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let folder = Rc::new(Folder {
        path,
        store: store.downgrade(),
        monitor: RefCell::new(None),
        waiting: Cell::new(false),
        asked: Cell::new(0),
        settle: Cell::new(SETTLE),
    });
    folder.watch();
    folder.refresh();
    let mut known = listed.borrow_mut();
    known.retain(|folder| folder.strong_count() > 0);
    known.push(Rc::downgrade(&folder));
    store.add_weak_ref_notify_local(move || folder.stop());
    store
}

pub(super) fn refresh_all(listed: &Listed) {
    let folders: Vec<_> = listed.borrow().iter().filter_map(Weak::upgrade).collect();
    for folder in folders {
        folder.refresh();
    }
}

impl Folder {
    fn watch(self: &Rc<Self>) {
        let file = gio::File::for_path(&self.path);
        let flags = gio::FileMonitorFlags::WATCH_MOVES;
        let monitor = match file.monitor_directory(flags, gio::Cancellable::NONE) {
            Ok(monitor) => monitor,
            Err(error) => return log_error!("a folder is not watched: {error}"),
        };
        let folder = Rc::downgrade(self);
        monitor.connect_changed(move |_, _, _, event| {
            if let Some(folder) = folder.upgrade().filter(|_| moves_entries(event)) {
                folder.refresh_soon();
            }
        });
        self.monitor.replace(Some(monitor));
    }

    fn stop(&self) {
        if let Some(monitor) = self.monitor.take() {
            monitor.cancel();
        }
    }

    fn refresh_soon(self: &Rc<Self>) {
        if self.waiting.replace(true) {
            return;
        }
        let folder = Rc::downgrade(self);
        glib::timeout_add_local_once(self.settle.get(), move || {
            if let Some(folder) = folder.upgrade() {
                folder.waiting.set(false);
                folder.refresh();
            }
        });
    }

    fn refresh(self: &Rc<Self>) {
        let turn = self.asked.get() + 1;
        self.asked.set(turn);
        let folder = Rc::downgrade(self);
        let path = self.path.clone();
        glib::spawn_future_local(async move {
            let started = Instant::now();
            let listed = gio::spawn_blocking(move || list_capped(&path, usize::MAX)).await;
            let Some(folder) = folder.upgrade().filter(|folder| folder.asked.get() == turn) else {
                return;
            };
            let settle = started.elapsed() * REST_FOR_WORK;
            folder.settle.set(settle.clamp(SETTLE, LONGEST_SETTLE));
            match listed {
                Ok(listed) => folder.listed(listed),
                Err(_) => log_error!("a folder listing stopped"),
            }
        });
    }

    fn listed(self: &Rc<Self>, listed: io::Result<Vec<FileEntry>>) {
        match listed {
            Ok(entries) => self.show(entries),
            Err(error) if error.kind() == ErrorKind::NotFound => self.show(Vec::new()),
            Err(error) => log_error!("a folder could not be listed: {error}"),
        }
    }

    fn show(self: &Rc<Self>, mut entries: Vec<FileEntry>) {
        let Some(store) = self.store.upgrade() else {
            return;
        };
        let shown: Vec<FileEntry> = store
            .iter::<glib::Object>()
            .filter_map(|item| entry_of(&item.ok()?))
            .collect();
        let room = shown.len().div_ceil(PAGE).max(1) * PAGE;
        let rest = entries.split_off(entries.len().min(room));
        for splice in splices(&shown, entries) {
            let items: Vec<_> = splice
                .added
                .into_iter()
                .map(glib::BoxedAnyObject::new)
                .collect();
            store.splice(splice.at as u32, splice.removed as u32, &items);
        }
        self.keep_rest(&store, rest);
    }

    fn keep_rest(self: &Rc<Self>, store: &gio::ListStore, entries: Vec<FileEntry>) {
        let last = store.n_items().checked_sub(1);
        let item = last
            .and_then(|last| store.item(last))
            .and_downcast::<glib::BoxedAnyObject>();
        if let Some(item) = item
            && let Ok(rest) = item.try_borrow::<Rest>()
        {
            if entries.is_empty() {
                store.remove(store.n_items() - 1);
            }
            rest.entries.replace(entries);
            return;
        }
        if !entries.is_empty() {
            store.append(&glib::BoxedAnyObject::new(Rest {
                folder: Rc::downgrade(self),
                entries: RefCell::new(entries),
            }));
        }
    }
}

impl Rest {
    pub(super) fn show_page(&self) {
        let store = self.folder.upgrade().and_then(|f| f.store.upgrade());
        let Some(store) = store else {
            return;
        };
        let mut entries = self.entries.borrow_mut();
        let page = entries.len().min(PAGE);
        let items: Vec<_> = entries
            .drain(..page)
            .map(glib::BoxedAnyObject::new)
            .collect();
        let left = entries.len();
        drop(entries);
        if !items.is_empty() {
            let last = store.n_items() - 1;
            store.splice(last, u32::from(left == 0), &items);
        }
    }
}

fn moves_entries(event: gio::FileMonitorEvent) -> bool {
    use gio::FileMonitorEvent::{Created, Deleted, MovedIn, MovedOut, Renamed, Unmounted};
    matches!(
        event,
        Created | Deleted | MovedIn | MovedOut | Renamed | Unmounted
    )
}

#[cfg(test)]
mod tests;
