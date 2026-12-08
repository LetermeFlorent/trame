mod file;
mod markup;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{glib, pango};
use trame::locale::Strings;
use trame::log_error;

use file::Loaded;
pub use markup::{is_markdown, pango_markup};

const PAUSE: Duration = Duration::from_millis(700);
const EDIT_ICON: &str = "document-edit-symbolic";
const EDIT: &str = "edit";
const PREVIEW: &str = "preview";
const MARGIN: i32 = 12;

pub struct Editor {
    pub widget: gtk::Overlay,
    text: gtk::TextView,
    _saver: Rc<Saver>,
}

struct Saver {
    path: PathBuf,
    buffer: gtk::TextBuffer,
    pending: RefCell<Option<glib::SourceId>>,
    dirty: Cell<bool>,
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
        let saver = Rc::new(Saver {
            path: path.to_path_buf(),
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
        let widget = gtk::Overlay::new();
        let source = scrolled(&text);
        match is_markdown(path) {
            true => markdown_views(&widget, &source, &text, strings),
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

fn markdown_views(
    overlay: &gtk::Overlay,
    source: &gtk::Widget,
    text: &gtk::TextView,
    strings: &Strings,
) {
    let preview = gtk::Label::builder()
        .use_markup(true)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .selectable(true)
        .xalign(0.0)
        .yalign(0.0)
        .valign(gtk::Align::Start)
        .margin_start(MARGIN)
        .margin_end(MARGIN)
        .margin_top(MARGIN)
        .margin_bottom(MARGIN)
        .build();
    render(&preview, &text.buffer());
    let stack = gtk::Stack::new();
    stack.add_named(source, Some(EDIT));
    stack.add_named(&scrolled(&preview), Some(PREVIEW));
    stack.set_visible_child_name(PREVIEW);
    overlay.set_child(Some(&stack));
    let toggle = gtk::ToggleButton::builder()
        .icon_name(EDIT_ICON)
        .tooltip_text(strings.edit_preview)
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(MARGIN)
        .margin_end(MARGIN)
        .css_classes(["osd", "circular"])
        .build();
    let text = text.clone();
    toggle.connect_toggled(move |toggle| {
        let editing = toggle.is_active();
        if !editing {
            render(&preview, &text.buffer());
        }
        stack.set_visible_child_name(if editing { EDIT } else { PREVIEW });
        if editing {
            text.grab_focus();
        }
    });
    overlay.add_overlay(&toggle);
}

fn render(preview: &gtk::Label, buffer: &gtk::TextBuffer) {
    let (start, end) = buffer.bounds();
    preview.set_markup(&pango_markup(&buffer.text(&start, &end, true)));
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

impl Saver {
    fn flush(&self) {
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

impl Drop for Saver {
    fn drop(&mut self) {
        self.flush();
    }
}
