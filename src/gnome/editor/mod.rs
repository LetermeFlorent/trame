mod file;
mod markup;
mod preview;
mod saver;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use trame::desk::Desk;
use trame::locale::Strings;
use trame::log_error;
use trame::session::SessionId;

use file::Loaded;
pub use markup::{is_markdown, pango_markup};
use saver::Saver;

const MARGIN: i32 = 12;

pub struct Editor {
    pub widget: gtk::Overlay,
    text: gtk::TextView,
    _saver: Rc<Saver>,
}

impl Editor {
    pub fn open(path: &Path, strings: &Strings) -> Self {
        let loaded = file::load(path).unwrap_or_else(|error| {
            log_error!("a file could not open: {error}");
            Loaded {
                text: String::new(),
                editable: false,
            }
        });
        let buffer = gtk::TextBuffer::new(None);
        buffer.set_text(&loaded.text);
        let text = text_view(&buffer, loaded.editable);
        let saver = Saver::watch(path.to_path_buf(), &buffer);
        let widget = gtk::Overlay::new();
        let source = scrolled(&text);
        match is_markdown(path) {
            true => preview::markdown_views(&widget, &source, &text, strings),
            false => widget.set_child(Some(&source)),
        }
        let weak = Rc::downgrade(&saver);
        widget.connect_unmap(move |_| {
            if let Some(saver) = weak.upgrade() {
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
}

fn text_view(buffer: &gtk::TextBuffer, editable: bool) -> gtk::TextView {
    gtk::TextView::builder()
        .buffer(buffer)
        .monospace(true)
        .editable(editable)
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
