use std::cell::RefCell;
use std::path::{Path, PathBuf};

use adw::prelude::*;
use gtk::{gio, glib};
use trame::log_error;
use trame::workspace::{FileEntry, list_capped};

use super::Opener;

const FOLDER_ICON: &str = "folder-symbolic";
const FILE_ICON: &str = "text-x-generic-symbolic";
const ROW_SPACING: i32 = 6;
const PAGE: usize = 300;

struct Rest {
    entries: RefCell<Vec<FileEntry>>,
    store: glib::WeakRef<gio::ListStore>,
}

pub(super) fn model(root: &Path) -> gtk::SingleSelection {
    let tree = gtk::TreeListModel::new(filled(root.to_path_buf()), false, false, |item| {
        let entry = entry_of(item)?;
        entry
            .folder
            .then(|| filled(entry.path).upcast::<gio::ListModel>())
    });
    gtk::SingleSelection::builder()
        .model(&tree)
        .autoselect(false)
        .can_unselect(true)
        .build()
}

pub(super) fn list_view(opener: &Opener) -> gtk::ListView {
    let list = gtk::ListView::builder()
        .factory(&factory())
        .single_click_activate(true)
        .build();
    list.add_css_class("navigation-sidebar");
    let opener = opener.clone();
    list.connect_activate(move |view, position| {
        let row = view
            .model()
            .and_then(|m| m.item(position))
            .and_downcast::<gtk::TreeListRow>();
        if let Some(row) = row {
            activate(&row, &opener);
        }
    });
    list
}

fn activate(row: &gtk::TreeListRow, opener: &Opener) {
    let Some(entry) = row.item().as_ref().and_then(entry_of) else {
        return;
    };
    match entry.opened() {
        Some(path) => {
            if let Some(run) = opener.borrow().as_ref() {
                run(path.to_path_buf());
            }
        }
        None => row.set_expanded(!row.is_expanded()),
    }
}

fn factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&row_widget()));
        }
    });
    factory.connect_bind(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            bind(item);
        }
    });
    factory
}

fn row_widget() -> gtk::TreeExpander {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, ROW_SPACING);
    row.append(&gtk::Image::new());
    row.append(
        &gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build(),
    );
    gtk::TreeExpander::builder().child(&row).build()
}

fn bind(item: &gtk::ListItem) {
    let row = item.item().and_downcast::<gtk::TreeListRow>();
    let expander = item.child().and_downcast::<gtk::TreeExpander>();
    let (Some(row), Some(expander)) = (row, expander) else {
        return;
    };
    expander.set_list_row(Some(&row));
    let Some(content) = expander.child() else {
        return;
    };
    let Some(entry) = row.item().as_ref().and_then(entry_of) else {
        if let Some(label) = content.last_child().and_downcast::<gtk::Label>() {
            label.set_label("\u{2026}");
        }
        load_more(&row);
        return;
    };
    if let Some(icon) = content.first_child().and_downcast::<gtk::Image>() {
        icon.set_icon_name(Some(if entry.folder { FOLDER_ICON } else { FILE_ICON }));
    }
    if let Some(label) = content.last_child().and_downcast::<gtk::Label>() {
        label.set_label(&entry.name);
    }
}

pub(super) fn entry_of(item: &glib::Object) -> Option<FileEntry> {
    let boxed = item.downcast_ref::<glib::BoxedAnyObject>()?;
    boxed
        .try_borrow::<FileEntry>()
        .ok()
        .map(|entry| entry.clone())
}

fn filled(folder: PathBuf) -> gio::ListStore {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let target = store.clone();
    glib::spawn_future_local(async move {
        match gio::spawn_blocking(move || list_capped(&folder, usize::MAX)).await {
            Ok(Ok(entries)) => push_page(&target, entries),
            Ok(Err(e)) => log_error!("a folder could not be listed: {e}"),
            Err(_) => log_error!("a folder listing stopped"),
        }
    });
    store
}

fn push_page(store: &gio::ListStore, mut entries: Vec<FileEntry>) {
    let rest = entries.split_off(entries.len().min(PAGE));
    let mut items: Vec<_> = entries.into_iter().map(glib::BoxedAnyObject::new).collect();
    if !rest.is_empty() {
        items.push(glib::BoxedAnyObject::new(Rest {
            entries: RefCell::new(rest),
            store: store.downgrade(),
        }));
    }
    store.extend_from_slice(&items);
}

fn load_more(row: &gtk::TreeListRow) {
    let Some(item) = row.item().and_downcast::<glib::BoxedAnyObject>() else {
        return;
    };
    let (rest, store) = match item.try_borrow::<Rest>() {
        Ok(rest) => (rest.entries.take(), rest.store.upgrade()),
        Err(_) => return,
    };
    let Some(store) = store.filter(|_| !rest.is_empty()) else {
        return;
    };
    glib::idle_add_local_once(move || {
        if let Some(at) = store.find(&item) {
            store.remove(at);
        }
        push_page(&store, rest);
    });
}
