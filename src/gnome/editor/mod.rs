mod markup;
mod preview;
mod saver;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::ptr;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use trame::desk::Desk;
use trame::files::{Loaded, TextFile};
use trame::locale::Strings;
use trame::log_error;
use trame::session::SessionId;

pub use markup::{is_image, is_markdown};
use saver::{Saver, fill};

const MARGIN: i32 = 12;

type SaverSlot = Rc<RefCell<Option<Rc<Saver>>>>;

pub struct Editor {
    pub widget: gtk::Overlay,
    text: gtk::TextView,
    banner: adw::Banner,
    toggle: Option<gtk::ToggleButton>,
    strings: Cell<&'static Strings>,
    saver: SaverSlot,
}

impl Editor {
    pub fn open(path: &Path, strings: &'static Strings) -> Self {
        let widget = gtk::Overlay::new();
        let text = text_view(&gtk::TextBuffer::new(None));
        let banner = adw::Banner::new(strings.file_partial);
        let mut editor = Self {
            widget,
            text,
            banner,
            toggle: None,
            strings: Cell::new(strings),
            saver: SaverSlot::default(),
        };
        match is_image(path) {
            true => editor.show_picture(path),
            false => editor.show_text(path, strings),
        }
        editor
    }

    fn show_picture(&self, path: &Path) {
        let picture = gtk::Picture::for_filename(path);
        picture.set_content_fit(gtk::ContentFit::ScaleDown);
        picture.set_can_shrink(true);
        self.widget.set_child(Some(&picture));
    }

    fn show_text(&mut self, path: &Path, strings: &Strings) {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&self.banner);
        body.append(&scrolled(&self.text));
        self.toggle = is_markdown(path)
            .then(|| preview::markdown_views(&self.widget, &body, &self.text, strings));
        if self.toggle.is_none() {
            self.widget.set_child(Some(&body));
        }
        load_later(path, &self.text, &self.banner, &self.saver);
        let weak = Rc::downgrade(&self.saver);
        self.widget.connect_unmap(move |_| {
            if let Some(slot) = weak.upgrade()
                && let Some(saver) = slot.borrow().as_ref()
            {
                saver.flush();
            }
        });
    }

    fn label(&self, strings: &'static Strings) {
        if ptr::eq(self.strings.replace(strings), strings) {
            return;
        }
        self.banner.set_title(strings.file_partial);
        if let Some(toggle) = &self.toggle {
            toggle.set_tooltip_text(Some(strings.edit_preview));
        }
    }

    pub fn focus(&self) -> bool {
        self.text.is_mapped() && self.text.grab_focus()
    }

    #[cfg(test)]
    fn loaded(&self) -> bool {
        self.saver.borrow().is_some()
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
        let read = gio::spawn_blocking(move || TextFile::load(&read)).await;
        let (file, loaded) = match read {
            Ok(Ok(loaded)) => loaded,
            failed => {
                if let Ok(Err(error)) = failed {
                    log_error!("a file could not open: {error}");
                }
                (TextFile::unread(&path), Loaded::default())
            }
        };
        let buffer = text.buffer();
        buffer.begin_irreversible_action();
        fill(&text, &banner, &loaded);
        buffer.end_irreversible_action();
        buffer.place_cursor(&buffer.start_iter());
        saver.replace(Some(Saver::watch(file, &text, &banner)));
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
                .or_insert_with(|| Editor::open(path, desk.strings))
                .label(desk.strings);
        }
    }
}
