use std::f32::consts::FRAC_1_SQRT_2;

use gtk::pango;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use trame::display::TERMINAL_FONT_SIZE;

use super::TermView;
use super::ptyxis::Look;
use crate::gnome::shell::zoom_of;

const SAMPLE: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
const MIN_PIXELS: f32 = 6.0;
const FALLBACK_FAMILY: &str = "Monospace";
const POINT_PIXELS: f32 = 96.0 / 72.0;
const LINE_SHARE: f32 = 14.0;
const STRIKE_SHARE: f32 = 4.0;
const DOUBLE_LINES: f32 = 3.0;
const SIZE_TOLERANCE: f32 = 0.05;

#[derive(Clone)]
pub struct Metrics {
    pub width: f32,
    pub height: f32,
    pub font: pango::FontDescription,
    pub spacing: f32,
    pub inset: (f32, f32),
    pub ascent: f32,
    pub line: f32,
    pub underline: f32,
    pub double_underline: f32,
    pub curl: f32,
    pub strike: f32,
    pub zoom: f32,
}

pub fn current(view: &TermView) -> Metrics {
    device(view).logical()
}

pub fn device(view: &TermView) -> Metrics {
    let imp = view.imp();
    let zoom = zoom_of(view);
    if let Some(metrics) = imp.metrics.borrow().as_ref()
        && (metrics.zoom - zoom).abs() < f32::EPSILON
    {
        return metrics.clone();
    }
    let mut metrics = measure(view, imp.font_size.get(), &imp.look.borrow());
    metrics.zoom = zoom;
    imp.metrics.replace(Some(metrics.clone()));
    metrics
}

impl Metrics {
    fn logical(mut self) -> Self {
        let zoom = self.zoom;
        for value in [
            &mut self.width,
            &mut self.height,
            &mut self.spacing,
            &mut self.inset.0,
            &mut self.inset.1,
            &mut self.ascent,
            &mut self.line,
            &mut self.underline,
            &mut self.double_underline,
            &mut self.curl,
            &mut self.strike,
        ] {
            *value /= zoom;
        }
        self
    }
}

pub fn set_font_size(view: &TermView, size: f32) {
    let imp = view.imp();
    if (imp.font_size.get() - size).abs() > SIZE_TOLERANCE {
        imp.font_size.set(size);
        imp.metrics.replace(None);
        view.queue_draw();
    }
}

fn measure(view: &TermView, size: f32, look: &Look) -> Metrics {
    let mut font = pango::FontDescription::from_string(&look.font);
    if !installed(view, &font) {
        font.set_family(FALLBACK_FAMILY);
    }
    let pixels = font_pixels(&font, size, look.text_scale);
    font.set_absolute_size(f64::from(pixels * pango::SCALE as f32));
    let (advance, ascent, height) = glyph_box(view, &font);
    let natural = (advance.round().max(1.0), height.max(2.0));
    let cell = (
        (natural.0 * look.cell_scale.0).floor(),
        (natural.1 * look.cell_scale.1).floor(),
    );
    let inset = (
        ((cell.0 - natural.0) / 2.0).floor(),
        ((cell.1 - natural.1 + 1.0) / 2.0).floor(),
    );
    let descent = (natural.1 - ascent).max(1.0);
    let line = (descent / 2.0)
        .floor()
        .min((natural.1 / LINE_SHARE).floor())
        .max(1.0);
    let below = inset.1 + ascent + line;
    Metrics {
        width: cell.0,
        height: cell.1,
        font,
        spacing: cell.0 - advance,
        inset,
        ascent,
        line,
        underline: below.min(cell.1 - line),
        double_underline: below.min(cell.1 - DOUBLE_LINES * line),
        curl: below.min(cell.1 - 2.0 * curl_rise(cell.0) - line),
        strike: inset.1 + ascent - (natural.1 / STRIKE_SHARE).floor(),
        zoom: 1.0,
    }
}

pub fn curl_rise(width: f32) -> f32 {
    width / 2.0 * FRAC_1_SQRT_2 * (1.0 - FRAC_1_SQRT_2)
}

fn installed(view: &TermView, font: &pango::FontDescription) -> bool {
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

fn glyph_box(view: &TermView, font: &pango::FontDescription) -> (f32, f32, f32) {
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

pub fn font_pixels(font: &pango::FontDescription, size: f32, text_scale: f32) -> f32 {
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
