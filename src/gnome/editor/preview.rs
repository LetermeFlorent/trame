use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib, pango};
use trame::files::open_link;
use trame::locale::Strings;
use trame::log_error;

use super::markup::{Look, Piece, styled};
use super::{MARGIN, scrolled, text_view};

const PREVIEW_ICON: &str = "view-reveal-symbolic";
const PIECE_BYTES: usize = 16 * 1024;
const EDIT: &str = "edit";
const PREVIEW: &str = "preview";
const LINK: &str = "link";
const BOLD: i32 = 700;
const SMALL: f64 = 0.8;
const RISE: i32 = 5 * pango::SCALE;

struct Link {
    start: i32,
    end: i32,
    url: String,
}

pub(super) struct Preview {
    view: gtk::TextView,
    links: RefCell<Vec<Link>>,
    turn: Cell<u64>,
    stale: Cell<bool>,
}

pub fn markdown_views(
    overlay: &gtk::Overlay,
    source: &impl IsA<gtk::Widget>,
    text: &gtk::TextView,
    strings: &Strings,
) -> gtk::ToggleButton {
    let preview = Preview::new();
    let stack = gtk::Stack::new();
    stack.add_named(source, Some(EDIT));
    stack.add_named(&scrolled(&preview.view), Some(PREVIEW));
    stack.set_visible_child_name(EDIT);
    overlay.set_child(Some(&stack));
    let toggle = edit_toggle(strings);
    let text = text.clone();
    let changed = Rc::downgrade(&preview);
    text.buffer().connect_changed(move |_| {
        if let Some(preview) = changed.upgrade() {
            preview.stale.set(true);
        }
    });
    toggle.connect_toggled(move |toggle| {
        let editing = !toggle.is_active();
        if !editing {
            preview.render(&text.buffer());
        }
        stack.set_visible_child_name(if editing { EDIT } else { PREVIEW });
        if editing {
            text.grab_focus();
        }
    });
    overlay.add_overlay(&toggle);
    toggle
}

fn edit_toggle(strings: &Strings) -> gtk::ToggleButton {
    gtk::ToggleButton::builder()
        .icon_name(PREVIEW_ICON)
        .tooltip_text(strings.edit_preview)
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(MARGIN)
        .margin_end(MARGIN)
        .css_classes(["osd", "circular"])
        .build()
}

impl Preview {
    pub(super) fn new() -> Rc<Self> {
        let buffer = gtk::TextBuffer::builder().enable_undo(false).build();
        add_tags(&buffer);
        let view = text_view(&buffer);
        view.set_monospace(false);
        view.set_cursor_visible(false);
        let preview = Rc::new(Self {
            view,
            links: RefCell::default(),
            turn: Cell::new(0),
            stale: Cell::new(true),
        });
        preview.wire_links();
        preview
    }

    pub(super) fn render(self: &Rc<Self>, source: &gtk::TextBuffer) {
        if !self.stale.replace(false) {
            return;
        }
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        self.links.borrow_mut().clear();
        self.view.buffer().set_text("");
        let (start, end) = source.bounds();
        let text = source.text(&start, &end, true);
        let preview = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Ok(pieces) = gio::spawn_blocking(move || styled(&text, PIECE_BYTES)).await else {
                return log_error!("a preview stopped");
            };
            for piece in pieces {
                let Some(preview) = preview
                    .upgrade()
                    .filter(|preview| preview.turn.get() == turn)
                else {
                    return;
                };
                preview.append(piece);
                drop(preview);
                glib::timeout_future_with_priority(glib::Priority::DEFAULT_IDLE, Duration::ZERO)
                    .await;
            }
        });
    }

    fn append(&self, piece: Piece) {
        let buffer = self.view.buffer();
        let base = buffer.char_count();
        buffer.insert(&mut buffer.end_iter(), &piece.text);
        let mut links = self.links.borrow_mut();
        for span in piece.spans {
            let place = |at: usize| base + i32::try_from(at).unwrap_or(i32::MAX - base);
            let (start, end) = (place(span.start), place(span.end));
            buffer.apply_tag_by_name(
                &tag_name(&span.look),
                &buffer.iter_at_offset(start),
                &buffer.iter_at_offset(end),
            );
            if let Look::Link(url) = span.look {
                links.push(Link { start, end, url });
            }
        }
    }

    fn wire_links(self: &Rc<Self>) {
        let click = gtk::GestureClick::new();
        let preview = Rc::downgrade(self);
        click.connect_released(move |_, _, x, y| {
            if let Some(preview) = preview.upgrade()
                && !preview.view.buffer().has_selection()
                && let Some(url) = preview.link_at(x, y)
            {
                open_link(url);
            }
        });
        self.view.add_controller(click);
        let motion = gtk::EventControllerMotion::new();
        let preview = Rc::downgrade(self);
        motion.connect_motion(move |_, x, y| {
            if let Some(preview) = preview.upgrade() {
                let url = preview.link_at(x, y);
                let cursor = if url.is_some() { "pointer" } else { "text" };
                preview.view.set_cursor_from_name(Some(cursor));
                preview.view.set_tooltip_text(url.as_deref());
            }
        });
        self.view.add_controller(motion);
    }

    fn link_at(&self, x: f64, y: f64) -> Option<String> {
        let (x, y) =
            (self.view).window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        let offset = self.view.iter_at_location(x, y)?.offset();
        self.link_over(offset)
    }

    fn link_over(&self, offset: i32) -> Option<String> {
        let links = self.links.borrow();
        let next = links.partition_point(|link| link.end <= offset);
        links
            .get(next)
            .filter(|link| link.start <= offset)
            .map(|link| link.url.clone())
    }
}

fn add_tags(buffer: &gtk::TextBuffer) {
    let table = buffer.tag_table();
    let named = |look: Look| gtk::TextTag::builder().name(tag_name(&look));
    for rank in 1..=4 {
        let scale = [1.728, 1.44, 1.2, 1.0][usize::from(rank) - 1];
        table.add(&named(Look::Heading(rank)).weight(BOLD).scale(scale).build());
    }
    let accent = adw::StyleManager::default().accent_color_rgba();
    let link = named(Look::Link(String::new()))
        .underline(pango::Underline::Single)
        .foreground_rgba(&accent);
    for tag in [
        named(Look::Bold).weight(BOLD),
        named(Look::Italic).style(pango::Style::Italic),
        named(Look::Strike).strikethrough(true),
        named(Look::Code).family("monospace"),
        named(Look::Raised).rise(RISE).scale(SMALL),
        named(Look::Lowered).rise(-RISE).scale(SMALL),
        link,
    ] {
        table.add(&tag.build());
    }
}

fn tag_name(look: &Look) -> String {
    match look {
        Look::Heading(rank) => format!("heading{rank}"),
        Look::Link(_) => LINK.to_owned(),
        look => format!("{look:?}"),
    }
}

#[cfg(test)]
mod tests;
