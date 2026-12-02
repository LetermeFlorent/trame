use gtk::pango;
use gtk::prelude::*;
use trame::display::TERMINAL_FONT_SIZE;

use crate::gnome::view::TermView;

const SAMPLE: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
const MIN_PIXELS: f32 = 6.0;
const POINT_PIXELS: f32 = 96.0 / 72.0;

pub(super) fn installed(view: &TermView, font: &pango::FontDescription) -> bool {
    let Some(family) = font.family() else {
        return false;
    };
    let families = view.pango_context().list_families();
    family.split(',').map(str::trim).any(|wanted| {
        families
            .iter()
            .any(|known| known.name().eq_ignore_ascii_case(wanted))
    })
}

pub(super) fn glyph_box(view: &TermView, font: &pango::FontDescription) -> (f32, f32, f32) {
    let layout = view.create_pango_layout(Some(SAMPLE));
    layout.set_font_description(Some(font));
    let unit = pango::SCALE as f32;
    let advance = layout.size().0 as f32 / unit / SAMPLE.len() as f32;
    let own = view.pango_context().metrics(Some(font), None);
    let ascent = (own.ascent() as f32 / unit).ceil();
    let glyphs = ascent + (own.descent() as f32 / unit).ceil();
    let line = (own.height() as f32 / unit).round();
    (advance, ascent, glyphs.max(line))
}

pub(super) fn font_pixels(font: &pango::FontDescription, size: f32, text_scale: f32) -> f32 {
    if font.size() <= 0 {
        return size.max(MIN_PIXELS);
    }
    let own = font.size() as f32 / pango::SCALE as f32;
    let own = if font.is_size_absolute() {
        own
    } else {
        own * POINT_PIXELS * text_scale
    };
    (own * size / TERMINAL_FONT_SIZE).max(MIN_PIXELS)
}
