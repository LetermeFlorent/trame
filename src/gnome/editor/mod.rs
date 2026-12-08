mod file;
mod markup;
mod preview;
mod saver;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use trame::desk::Desk;
use trame::locale::Strings;
use trame::log_error;
use trame::session::SessionId;

use file::Loaded;
pub use markup::{is_image, is_markdown, pango_markup};
use saver::Saver;

const MARGIN: i32 = 12;

type SaverSlot = Rc<RefCell<Option<Rc<Saver>>>>;

pub struct Editor {
    pub widget: gtk::Overlay,
    text: gtk::TextView,
    _saver: SaverSlot,
}

impl Editor {
    pub fn open(path: &Path, strings: &Strings) -> Self {
        let buffer = gtk::TextBuffer::new(None);
        let text = text_view(&buffer);
        let banner = adw::Banner::new(strings.file_partial);
        let source = scrolled(&text);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&banner);
        body.append(&source);
        let widget = gtk::Overlay::new();
        if is_image(path) {
            let picture = gtk::Picture::for_filename(path);
            picture.set_content_fit(gtk::ContentFit::ScaleDown);
            picture.set_can_shrink(true);
            widget.set_child(Some(&picture));
            return Self {
                widget,
                text,
                _saver: SaverSlot::default(),
            };
        }
        match is_markdown(path) {
            true => preview::markdown_views(&widget, &body, &text, strings),
            false => widget.set_child(Some(&body)),
        }
        let saver = SaverSlot::default();
        load_later(path, &text, &banner, &saver);
        let weak = Rc::downgrade(&saver);
        widget.connect_unmap(move |_| {
            if let Some(slot) = weak.upgrade()
                && let Some(saver) = slot.borrow().as_ref()
            {
                saver.flush();
            }
        });
        Self {
            widget,
            text,
            _saver: saver,
        }
    }

    pub fn focus(&self) -> bool {
        self.text.is_mapped() && self.text.grab_focus()
    }

    #[cfg(test)]
    fn loaded(&self) -> bool {
        self._saver.borrow().is_some()
    }
}

fn load_later(path: &Path, text: &gtk::TextView, banner: &adw::Banner, saver: &SaverSlot) {
    let (path, text, banner, saver) = (
        path.to_path_buf(),
        text.clone(),
        banner.clone(),
        saver.clone(),
    );
    glib::spawn_future_local(async move {
        let read = path.clone();
        let loaded = match gio::spawn_blocking(move || file::load(&read)).await {
            Ok(Ok(loaded)) => loaded,
            Ok(Err(error)) => {
                log_error!("a file could not open: {error}");
                Loaded::default()
            }
            Err(_) => Loaded::default(),
        };
        let buffer = text.buffer();
        buffer.set_text(&loaded.text);
        buffer.place_cursor(&buffer.start_iter());
        text.set_editable(loaded.editable);
        text.set_cursor_visible(loaded.editable);
        banner.set_revealed(!loaded.editable && !loaded.text.is_empty());
        saver.replace(Some(Saver::watch(path, &buffer)));
    });
}

fn text_view(buffer: &gtk::TextBuffer) -> gtk::TextView {
    gtk::TextView::builder()
        .buffer(buffer)
        .monospace(true)
        .editable(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(MARGIN)
        .right_margin(MARGIN)
        .top_margin(MARGIN)
        .bottom_margin(MARGIN)
        .build()
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::Widget {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .hexpand(true)
        .child(child)
        .build()
        .upcast()
}

pub fn keep_editors(editors: &mut HashMap<SessionId, Editor>, desk: &Desk) {
    let ws = &desk.workspace;
    editors.retain(|id, _| ws.locate(*id).is_some() && ws.tab_editor(*id).is_some());
    let Some(inst) = ws.active_instance() else {
        return;
    };
    for id in inst.tabs() {
        if let Some(path) = ws.tab_editor(id) {
            editors
                .entry(id)
                .or_insert_with(|| Editor::open(path, desk.strings));
        }
    }
}
