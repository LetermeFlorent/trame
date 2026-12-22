use std::path::Path;

use adw::prelude::*;
use gtk::{gio, glib};
use trame::workspace::FileEntry;

use super::Opener;
use super::live::{self, Listed, Rest};

const FOLDER_ICON: &str = "folder-symbolic";
const FILE_ICON: &str = "text-x-generic-symbolic";
const ROW_SPACING: i32 = 6;

pub(super) fn model(root: &Path, listed: &Listed) -> gtk::SingleSelection {
    let folders = listed.clone();
    let tree = gtk::TreeListModel::new(
        live::filled(root.to_path_buf(), listed),
        false,
        false,
        move |item| {
            let entry = entry_of(item)?;
            entry
                .folder
                .then(|| live::filled(entry.path, &folders).upcast::<gio::ListModel>())
        },
    );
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

fn load_more(row: &gtk::TreeListRow) {
    let Some(item) = row.item().and_downcast::<glib::BoxedAnyObject>() else {
        return;
    };
    glib::idle_add_local_once(move || {
        if let Ok(rest) = item.try_borrow::<Rest>() {
            rest.show_page();
        }
    });
}
