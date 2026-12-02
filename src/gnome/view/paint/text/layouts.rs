use std::collections::HashMap;
use std::mem;
use std::path::Path;

use gtk::pango;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use trame::session::SessionId;
use trame::term::Terminal;

use super::style::{Style, attributes, font};
use crate::gnome::view::metrics::Metrics;
use crate::gnome::view::paint::Paint;
use crate::gnome::view::{TermView, live};

const SHELVES: usize = 4;

type Shelf = [HashMap<String, pango::Layout>; SHELVES];
type Key = (pango::FontDescription, u32, u32);

#[derive(Default)]
pub struct Layouts {
    key: Option<Key>,
    last: Shelf,
    next: Shelf,
}

impl Layouts {
    pub fn begin(&mut self, font: &pango::FontDescription, spacing: f32, serial: u32) {
        let key = (font.clone(), spacing.to_bits(), serial);
        if self.key.as_ref() != Some(&key) {
            self.last = Shelf::default();
            self.key = Some(key);
        }
    }

    pub fn take(
        &mut self,
        shelf: usize,
        text: &str,
        make: impl FnOnce() -> pango::Layout,
    ) -> pango::Layout {
        if let Some(layout) = self.next[shelf].get(text) {
            return layout.clone();
        }
        let (text, layout) = self.last[shelf]
            .remove_entry(text)
            .unwrap_or_else(|| (text.to_owned(), make()));
        self.next[shelf].insert(text, layout.clone());
        layout
    }

    pub fn end(&mut self) {
        mem::swap(&mut self.last, &mut self.next);
        self.next.iter_mut().for_each(HashMap::clear);
    }
}

pub fn framed<R>(
    view: &TermView,
    metrics: &Metrics,
    draw: impl FnOnce(SessionId, &mut Terminal, Option<&Path>) -> R,
) -> Option<R> {
    let imp = view.imp();
    let serial = view.pango_context().serial();
    imp.layouts
        .borrow_mut()
        .begin(&metrics.font, metrics.spacing, serial);
    let drawn = live::with_terminal(view, draw);
    imp.layouts.borrow_mut().end();
    drawn
}

pub fn of_run(paint: &Paint, text: &str, style: Style) -> pango::Layout {
    let shelf = usize::from(style.bold) | (usize::from(style.italic) << 1);
    let mut layouts = paint.view.imp().layouts.borrow_mut();
    layouts.take(shelf, text, || {
        let layout = paint.view.create_pango_layout(Some(text));
        layout.set_font_description(Some(&font(paint, style)));
        if text.is_ascii() {
            layout.set_attributes(Some(&attributes(paint)));
        }
        layout
    })
}

#[cfg(test)]
mod tests {
    use gtk::pango;

    use super::Layouts;

    #[test]
    fn layouts_live_one_frame_unless_drawn_again() {
        let context = pango::Context::new();
        let font = pango::FontDescription::from_string("Monospace 11");
        let make = || pango::Layout::new(&context);
        let mut layouts = Layouts::default();
        layouts.begin(&font, 0.0, context.serial());
        let first = layouts.take(0, "ls", make);
        assert_eq!(layouts.take(0, "ls", make), first);
        assert_ne!(layouts.take(1, "ls", make), first);
        layouts.end();
        layouts.begin(&font, 0.0, context.serial());
        assert_eq!(layouts.take(0, "ls", make), first);
        layouts.end();
        layouts.end();
        layouts.begin(&font, 0.0, context.serial());
        let second = layouts.take(0, "ls", make);
        assert_ne!(second, first);
        layouts.end();
        layouts.begin(&font, 1.0, context.serial());
        assert_ne!(layouts.take(0, "ls", make), second);
    }
}
