use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use trame::desk::Edit;
use trame::files::import_icon;
use trame::log_error;
use trame::ui::frame::EditTarget;
use trame::workspace::InstanceId;

use super::commit;
use crate::gnome::state::WindowState;
use crate::gnome::window::WindowCtx;

const IMAGE_TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

pub fn change_folder(ctx: &Rc<WindowCtx>, target: EditTarget) {
    let start = ctx.state.borrow().desk.folder_of(target.into());
    choose_folder(ctx, start, move |s, path| {
        s.edit(target, Edit::Folder(path))
    });
}

pub fn choose_folder(
    ctx: &Rc<WindowCtx>,
    start: Option<PathBuf>,
    done: impl FnOnce(&mut WindowState, PathBuf) + 'static,
) {
    let title = ctx.state.borrow().desk.strings.pick_folder;
    let dialog = gtk::FileDialog::builder().title(title).modal(true).build();
    if let Some(start) = start {
        dialog.set_initial_folder(Some(&gio::File::for_path(start)));
    }
    let weak = Rc::downgrade(ctx);
    let cancel = gio::Cancellable::NONE;
    dialog.select_folder(Some(&ctx.window), cancel, move |picked| {
        let path = picked.ok().and_then(|f| f.path());
        if let (Some(c), Some(path)) = (weak.upgrade(), path) {
            commit(&c, |s| done(s, path));
        }
    });
}

pub fn pick_image(ctx: &Rc<WindowCtx>, id: InstanceId) {
    let (title, dir) = {
        let state = ctx.state.borrow();
        let dir = state.desk.icons.dir().map(ToOwned::to_owned);
        (state.desk.strings.pick_image, dir)
    };
    let Some(dir) = dir else {
        return;
    };
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(title));
    IMAGE_TYPES.iter().for_each(|t| filter.add_mime_type(t));
    let dialog = gtk::FileDialog::builder()
        .title(title)
        .modal(true)
        .default_filter(&filter)
        .build();
    let weak = Rc::downgrade(ctx);
    dialog.open(Some(&ctx.window), gio::Cancellable::NONE, move |picked| {
        if let Some(path) = picked.ok().and_then(|f| f.path()) {
            glib::spawn_future_local(import(weak, id, path, dir));
        }
    });
}

async fn import(weak: std::rc::Weak<WindowCtx>, id: InstanceId, path: PathBuf, dir: PathBuf) {
    let made = gio::spawn_blocking(move || import_icon(&path, &dir)).await;
    match made {
        Ok(Ok(image)) => {
            if let Some(c) = weak.upgrade() {
                commit(&c, |s| s.icon_picked(id, image));
            }
        }
        Ok(Err(e)) => log_error!("the image could not become an icon: {e}"),
        Err(_) => log_error!("the icon import stopped"),
    }
}
