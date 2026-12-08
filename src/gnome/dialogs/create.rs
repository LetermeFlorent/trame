use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use trame::log_error;

use super::confirm::CANCEL;
use crate::gnome::tabs::open_editor;
use crate::gnome::window::WindowCtx;

const APPLY: &str = "apply";

pub fn new_file(ctx: &Rc<WindowCtx>, root: PathBuf, folder: bool) {
    let strings = ctx.state.borrow().desk.strings;
    let title = if folder {
        strings.new_folder
    } else {
        strings.new_file
    };
    let entry = gtk::Entry::builder().activates_default(true).build();
    entry.update_property(&[gtk::accessible::Property::Label(title)]);
    let dialog = adw::AlertDialog::new(Some(title), None);
    dialog.add_responses(&[(CANCEL, strings.cancel), (APPLY, strings.apply)]);
    dialog.set_response_appearance(APPLY, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(APPLY));
    dialog.set_close_response(CANCEL);
    dialog.set_extra_child(Some(&entry));
    let focus = entry.clone();
    let weak = Rc::downgrade(ctx);
    dialog.connect_response(Some(APPLY), move |_, _| {
        let Some(c) = weak.upgrade() else {
            return;
        };
        let Some(path) = target(&root, &entry.text()) else {
            return;
        };
        match make(&path, folder) {
            Ok(()) => {
                c.shell.files.reload();
                if !folder {
                    open_editor(&c, path);
                }
            }
            Err(error) => log_error!("a new file could not be made: {error}"),
        }
    });
    dialog.present(Some(&ctx.window));
    glib::idle_add_local_once(move || {
        focus.grab_focus();
    });
}

pub(super) fn target(root: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim().trim_end_matches('/');
    let relative = Path::new(name);
    let plain = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    (!name.is_empty() && plain).then(|| root.join(relative))
}

fn make(path: &Path, folder: bool) -> io::Result<()> {
    if folder {
        return fs::create_dir_all(path);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(drop)
}
