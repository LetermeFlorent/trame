use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use trame::workspace::PAGE;

use super::{Listed, Rest, filled, refresh_all};
use crate::gnome::actions::tests::with_gtk;
use crate::gnome::filetree::listing::entry_of;

const WAIT: Duration = Duration::from_secs(20);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("trame-live-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    fn file(&self, name: &str) {
        fs::write(self.0.join(name), "").expect("a file");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn names(store: &gio::ListStore) -> Vec<String> {
    store
        .iter::<glib::Object>()
        .map(|item| entry_of(&item.expect("an item")).map_or("...".to_owned(), |entry| entry.name))
        .collect()
}

fn wait_for(store: &gio::ListStore, what: &str, ready: impl Fn(&[String]) -> bool) {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + WAIT;
    while !ready(&names(store)) {
        assert!(Instant::now() < deadline, "{what}: {:?}", names(store));
        while context.iteration(false) {}
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn listed(folder: &Path, listed: &Listed) -> gio::ListStore {
    filled(folder.to_path_buf(), listed)
}

fn new_renamed_and_deleted_entries_show_by_themselves() {
    let folder = Folder::new("follow");
    folder.file("b");
    folder.file("d");
    fs::create_dir(folder.0.join("sub")).expect("a folder");
    let store = listed(&folder.0, &Listed::default());
    wait_for(&store, "first listing", |names| names == ["sub", "b", "d"]);
    let kept = store.item(0).expect("the folder row");
    folder.file("c");
    wait_for(&store, "created", |names| names == ["sub", "b", "c", "d"]);
    fs::rename(folder.0.join("b"), folder.0.join("z")).expect("renamed");
    wait_for(&store, "renamed", |names| names == ["sub", "c", "d", "z"]);
    fs::remove_file(folder.0.join("d")).expect("deleted");
    wait_for(&store, "deleted", |names| names == ["sub", "c", "z"]);
    fs::create_dir(folder.0.join("Alpha")).expect("a folder");
    wait_for(&store, "folder", |names| {
        names == ["Alpha", "sub", "c", "z"]
    });
    assert_eq!(store.item(1).as_ref(), Some(&kept));
    fs::remove_dir_all(&folder.0).expect("deleted");
    wait_for(&store, "all gone", <[String]>::is_empty);
}

fn a_big_folder_stays_on_its_pages_while_it_changes() {
    let folder = Folder::new("pages");
    let count = PAGE * 2 + 50;
    for number in 0..count {
        folder.file(&format!("f{number:04}"));
    }
    let every = Listed::default();
    let store = listed(&folder.0, &every);
    let paged = |pages: usize| move |names: &[String]| names.len() == PAGE * pages + 1;
    wait_for(&store, "first page", paged(1));
    let more = || {
        let item = store.item(store.n_items() - 1).expect("the last row");
        let item = item
            .downcast::<glib::BoxedAnyObject>()
            .expect("a boxed row");
        item.borrow::<Rest>().show_page();
    };
    more();
    assert!(paged(2)(&names(&store)));
    folder.file("a-first");
    wait_for(&store, "a new first", |names| {
        names[0] == "a-first" && paged(2)(names)
    });
    more();
    let all = names(&store);
    assert_eq!(all.len(), count + 1);
    assert!(all.is_sorted() && !all.contains(&"...".to_owned()));
    for number in 10..count {
        fs::remove_file(folder.0.join(format!("f{number:04}"))).expect("deleted");
    }
    wait_for(&store, "nearly empty", |names| names.len() == 11);
    let before = every.borrow().len();
    refresh_all(&every);
    drop(store);
    assert!(before == 1 && every.borrow()[0].upgrade().is_none());
}

#[test]
fn the_tree_follows_its_folders() {
    with_gtk(|| {
        new_renamed_and_deleted_entries_show_by_themselves();
        a_big_folder_stays_on_its_pages_while_it_changes();
    });
}
